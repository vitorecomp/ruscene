//! The Lucene90 doc values format, `Lucene90DocValuesFormat`.
//!
//! Doc values are a columnar, per-document store of a field's value — the
//! complement of the inverted index, and what Lucene uses for sorting, faceting
//! and aggregation. This module writes and reads the exact byte layout of
//! Lucene's `Lucene90DocValuesFormat` (version `3`):
//!
//! ```text
//! .dvd --> IndexHeader, values / term dictionary / addresses, Footer
//! .dvm --> IndexHeader, Entry*, Int32(-1), Footer
//! .dvp --> IndexHeader, presence IndexedDISI*, Footer
//! ```
//!
//! The `.dvm` metadata holds the offsets, tables and encodings; the values,
//! string dictionaries and monotonic address tables live in `.dvd`, and the
//! sparse-field presence bit sets live in `.dvp` (since version 3). Five value
//! encodings are supported, matching Lucene's `NUMERIC`, `BINARY`, `SORTED`,
//! `SORTED_SET` and `SORTED_NUMERIC` type bytes.
//!
//! Values are modelled with [`DocValuesColumn`] from [`super::doc_values`], so
//! the rest of ruscene keeps using the same in-memory representation while the
//! bytes on disk become Lucene's.

use std::collections::{BTreeMap, HashSet};

use crate::error::{Error, Result};
use crate::store::{ByteArrayDataOutput, DataInput, DataOutput, IndexOutput};
use crate::util::lz4::{self, HashTable};
use crate::util::math_util::gcd;
use crate::util::monotonic::{DirectMonotonicMeta, DirectMonotonicReader, DirectMonotonicWriter};
use crate::util::packed::{DirectReader, DirectWriter};

use super::doc_values::DocValuesColumn;
use super::indexed_disi::{self, DEFAULT_DENSE_RANK_POWER};

/// Codec name written into the data (`.dvd`) header (`DATA_CODEC`).
pub const DOC_VALUES_DATA_CODEC: &str = "Lucene90DocValuesData";

/// Codec name written into the metadata (`.dvm`) header (`META_CODEC`).
pub const DOC_VALUES_METADATA_CODEC: &str = "Lucene90DocValuesMetadata";

/// Codec name written into the presence (`.dvp`) header (`DISI_CODEC`).
pub const DOC_VALUES_DISI_CODEC: &str = "Lucene90DocValuesDISI";

/// On-disk version of every doc values file (`VERSION_CURRENT`).
pub const DOC_VALUES_VERSION: i32 = 3;

/// Doc values type byte: a single numeric value per document.
const NUMERIC: u8 = 0;
/// Doc values type byte: a single binary value per document.
const BINARY: u8 = 1;
/// Doc values type byte: a single sorted term per document.
const SORTED: u8 = 2;
/// Doc values type byte: one or more sorted terms per document.
const SORTED_SET: u8 = 3;
/// Doc values type byte: one or more numeric values per document.
const SORTED_NUMERIC: u8 = 4;

/// Shift for the monotonic address tables (`DIRECT_MONOTONIC_BLOCK_SHIFT`).
const DIRECT_MONOTONIC_BLOCK_SHIFT: u32 = 16;
/// Shift for the block-wise numeric encoding (`NUMERIC_BLOCK_SHIFT`).
const NUMERIC_BLOCK_SHIFT: u32 = 14;
/// Values per numeric block (`NUMERIC_BLOCK_SIZE`).
const NUMERIC_BLOCK_SIZE: u64 = 1 << NUMERIC_BLOCK_SHIFT;
/// Terms per compressed dictionary block (`TERMS_DICT_BLOCK_LZ4_SHIFT`).
const TERMS_DICT_BLOCK_LZ4_SHIFT: u32 = 6;
/// Mask for the compressed dictionary block position.
const TERMS_DICT_BLOCK_LZ4_MASK: u64 = (1 << TERMS_DICT_BLOCK_LZ4_SHIFT) - 1;
/// Ordinals per reverse-index entry (`TERMS_DICT_REVERSE_INDEX_SHIFT`).
const TERMS_DICT_REVERSE_INDEX_SHIFT: u32 = 10;
/// Mask for the reverse-index position.
const TERMS_DICT_REVERSE_INDEX_MASK: u64 = (1 << TERMS_DICT_REVERSE_INDEX_SHIFT) - 1;

/// The bytes of the three doc values files, framed with a codec header.
///
/// Each vector contains the index header followed by the file body; the caller
/// appends the footer through [`super::codec_util::write_footer`].
pub struct DocValuesFiles {
    /// The `.dvd` data file.
    pub dvd: Vec<u8>,
    /// The `.dvm` metadata file.
    pub dvm: Vec<u8>,
    /// The `.dvp` presence file.
    pub dvp: Vec<u8>,
}

/// The order in which Lucene flushes doc values fields, given every field in
/// the segment as `(number, name)` pairs ordered by field number.
///
/// Lucene's `IndexingChain` keeps a per-field hash table and flushes doc values
/// while walking it bucket by bucket, each bucket a most-recently-added-first
/// list. Reproducing that order is what makes the `.dvm` entries land in the
/// same sequence as Lucene's. The returned vector contains every field number,
/// in flush order.
pub fn lucene_field_order(fields: &[(i32, &str)]) -> Vec<i32> {
    // `String.hashCode`, over UTF-16 code units, as Java computes it.
    fn java_hash(name: &str) -> i32 {
        let mut hash: i32 = 0;
        for unit in name.encode_utf16() {
            hash = hash.wrapping_mul(31).wrapping_add(unit as i32);
        }
        hash
    }

    // `IndexingChain` starts at two buckets and doubles at a 50% load factor.
    let mut buckets: Vec<Vec<i32>> = vec![Vec::new(); 2];
    let mut count = 0usize;
    for &(number, name) in fields {
        let slot = (java_hash(name) as usize) & (buckets.len() - 1);
        buckets[slot].insert(0, number);
        count += 1;
        if count >= buckets.len() / 2 {
            let mut grown: Vec<Vec<i32>> = vec![Vec::new(); buckets.len() * 2];
            for bucket in &buckets {
                for &field in bucket {
                    let name = fields
                        .iter()
                        .find(|&&(n, _)| n == field)
                        .map(|&(_, name)| name)
                        .unwrap_or("");
                    let slot = (java_hash(name) as usize) & (grown.len() - 1);
                    grown[slot].insert(0, field);
                }
            }
            buckets = grown;
        }
    }

    buckets.into_iter().flatten().collect()
}

/// Writes every column as Lucene's `.dvd` / `.dvm` / `.dvp` trio.
///
/// `order` lists the field numbers in the sequence Lucene would write them
/// (see [`lucene_field_order`]); it must contain every key of `columns`.
///
/// # Errors
///
/// Returns [`Error::illegal_argument`] if a column's width disagrees with the
/// maximum document count, or if `order` and `columns` disagree.
pub fn write_all(
    id: &[u8],
    max_doc: usize,
    columns: &BTreeMap<i32, DocValuesColumn>,
    order: &[i32],
) -> Result<DocValuesFiles> {
    let mut dvd = ByteArrayDataOutput::new();
    let mut dvm = ByteArrayDataOutput::new();
    let mut dvp = ByteArrayDataOutput::new();
    super::codec_util::write_index_header(
        &mut dvd,
        DOC_VALUES_DATA_CODEC,
        DOC_VALUES_VERSION,
        id,
        "",
    )?;
    super::codec_util::write_index_header(
        &mut dvm,
        DOC_VALUES_METADATA_CODEC,
        DOC_VALUES_VERSION,
        id,
        "",
    )?;
    super::codec_util::write_index_header(
        &mut dvp,
        DOC_VALUES_DISI_CODEC,
        DOC_VALUES_VERSION,
        id,
        "",
    )?;

    for field_number in order {
        let field_number = *field_number;
        let column = columns.get(&field_number).ok_or_else(|| {
            Error::illegal_argument(format!("no doc values for field {field_number}"))
        })?;
        let width = column.doc_count();
        if width != max_doc {
            return Err(Error::illegal_argument(format!(
                "doc values for field {field_number} cover {width} documents, expected maxDoc {max_doc}"
            )));
        }
        match column {
            DocValuesColumn::Numeric(values) => {
                let present: Vec<i32> = values
                    .iter()
                    .enumerate()
                    .filter(|(_, value)| value.is_some())
                    .map(|(doc, _)| doc as i32)
                    .collect();
                let stream: Vec<i64> = values.iter().filter_map(|value| *value).collect();
                dvm.write_int(field_number)?;
                dvm.write_byte(NUMERIC)?;
                write_values(
                    &mut dvd, &mut dvm, &mut dvp, max_doc, &present, &stream, false,
                )?;
            }
            DocValuesColumn::Binary(values) => {
                dvm.write_int(field_number)?;
                dvm.write_byte(BINARY)?;
                write_binary(&mut dvd, &mut dvm, &mut dvp, max_doc, values)?;
            }
            DocValuesColumn::Sorted {
                dictionary,
                ordinals,
            } => {
                let terms: Vec<Vec<u8>> =
                    dictionary.iter().map(|t| t.as_bytes().to_vec()).collect();
                dvm.write_int(field_number)?;
                dvm.write_byte(SORTED)?;
                write_sorted(&mut dvd, &mut dvm, &mut dvp, max_doc, &terms, ordinals)?;
            }
            DocValuesColumn::SortedNumeric(values) => {
                let present: Vec<i32> = values
                    .iter()
                    .enumerate()
                    .filter(|(_, list)| !list.is_empty())
                    .map(|(doc, _)| doc as i32)
                    .collect();
                let stream: Vec<i64> = values.iter().flatten().copied().collect();
                dvm.write_int(field_number)?;
                dvm.write_byte(SORTED_NUMERIC)?;
                let (num_docs, num_values) = write_values(
                    &mut dvd, &mut dvm, &mut dvp, max_doc, &present, &stream, false,
                )?;
                dvm.write_int(num_docs as i32)?;
                if num_values > num_docs {
                    let counts: Vec<i64> = present
                        .iter()
                        .map(|&doc| values[doc as usize].len() as i64)
                        .collect();
                    write_addresses(&mut dvd, &mut dvm, &counts)?;
                }
            }
            DocValuesColumn::SortedSet {
                dictionary,
                ordinals,
            } => {
                let terms: Vec<Vec<u8>> =
                    dictionary.iter().map(|t| t.as_bytes().to_vec()).collect();
                let single_valued = ordinals.iter().all(|list| list.len() <= 1);
                let present: Vec<i32> = ordinals
                    .iter()
                    .enumerate()
                    .filter(|(_, list)| !list.is_empty())
                    .map(|(doc, _)| doc as i32)
                    .collect();
                let stream: Vec<i64> = ordinals.iter().flatten().map(|&o| o as i64).collect();
                dvm.write_int(field_number)?;
                dvm.write_byte(SORTED_SET)?;
                if single_valued {
                    dvm.write_byte(0)?;
                    let flat: Vec<i32> = ordinals
                        .iter()
                        .map(|list| list.first().copied().unwrap_or(-1))
                        .collect();
                    write_sorted(&mut dvd, &mut dvm, &mut dvp, max_doc, &terms, &flat)?;
                } else {
                    dvm.write_byte(1)?;
                    let (num_docs, num_values) = write_values(
                        &mut dvd, &mut dvm, &mut dvp, max_doc, &present, &stream, true,
                    )?;
                    dvm.write_int(num_docs as i32)?;
                    if num_values > num_docs {
                        let counts: Vec<i64> = present
                            .iter()
                            .map(|&doc| ordinals[doc as usize].len() as i64)
                            .collect();
                        write_addresses(&mut dvd, &mut dvm, &counts)?;
                    }
                    write_terms_dict(&mut dvd, &mut dvm, &terms)?;
                }
            }
        }
    }

    dvm.write_int(-1)?;

    Ok(DocValuesFiles {
        dvd: dvd.into_bytes(),
        dvm: dvm.into_bytes(),
        dvp: dvp.into_bytes(),
    })
}

/// Tracks the minimum, maximum and encoded space of a run of values.
#[derive(Clone, Debug)]
struct MinMaxTracker {
    min: i64,
    max: i64,
    num_values: u64,
    space_in_bits: u128,
}

impl MinMaxTracker {
    fn new() -> Self {
        MinMaxTracker {
            min: i64::MAX,
            max: i64::MIN,
            num_values: 0,
            space_in_bits: 0,
        }
    }

    fn update(&mut self, value: i64) {
        self.min = self.min.min(value);
        self.max = self.max.max(value);
        self.num_values += 1;
    }

    fn merge(&mut self, other: &MinMaxTracker) {
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
        self.num_values += other.num_values;
    }

    fn finish(&mut self) {
        if self.max > self.min {
            self.space_in_bits += DirectWriter::bits_required(self.max.wrapping_sub(self.min) as u64)
                as u128
                * self.num_values as u128;
        }
    }

    fn next_block(&mut self) {
        self.finish();
        self.min = i64::MAX;
        self.max = i64::MIN;
        self.num_values = 0;
    }
}

/// The rounded bit width Lucene's `DirectWriter.unsignedBitsRequired` returns.
fn unsigned_bits(max_value: u64) -> u32 {
    DirectWriter::bits_required(max_value)
}

/// Appends a 7-bit variable-length integer to a byte vector.
fn write_vint_vec(out: &mut Vec<u8>, mut value: i32) {
    while (value & !0x7F) != 0 {
        out.push(((value & 0x7F) | 0x80) as u8);
        value = ((value as u32) >> 7) as i32;
    }
    out.push(value as u8);
}

/// The number of leading bytes shared by two sorted terms.
fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let count = a.len().min(b.len());
    let mut i = 0;
    while i < count && a[i] == b[i] {
        i += 1;
    }
    i
}

/// Runs a monotonic writer over `values`, returning its `(meta, data)` bytes.
fn monotonic(values: Vec<i64>) -> Result<(Vec<u8>, Vec<u8>)> {
    let mut writer = DirectMonotonicWriter::new(values.len() as u64, DIRECT_MONOTONIC_BLOCK_SHIFT)?;
    for value in values {
        writer.add(value)?;
    }
    writer.finish()
}

/// Writes the shared numeric metadata and payload for a value stream.
///
/// `present` lists the documents that have a value, ascending, and `stream`
/// holds every value in document order (one per present document for the
/// single-valued encodings, more for the list encodings). `ords` selects the
/// ordinal discipline, which disables table and GCD compression exactly as
/// Lucene does. Returns `(numDocsWithValue, numValues)`.
fn write_values(
    dvd: &mut ByteArrayDataOutput,
    dvm: &mut ByteArrayDataOutput,
    dvp: &mut ByteArrayDataOutput,
    max_doc: usize,
    present: &[i32],
    stream: &[i64],
    ords: bool,
) -> Result<(u64, u64)> {
    let num_docs_with_value = present.len() as u64;
    let num_values = stream.len() as u64;
    let first_value = stream.first().copied().unwrap_or(0);

    let mut g = 0i64;
    let mut unique: Option<HashSet<i64>> = if ords { None } else { Some(HashSet::new()) };
    let mut block_tracker = MinMaxTracker::new();
    let mut global_tracker = MinMaxTracker::new();
    for &value in stream {
        if g != 1 {
            if !(i64::MIN / 2..=i64::MAX / 2).contains(&value) {
                g = 1;
            } else {
                g = gcd(g, value - first_value);
            }
        }
        block_tracker.update(value);
        if block_tracker.num_values == NUMERIC_BLOCK_SIZE {
            global_tracker.merge(&block_tracker);
            block_tracker.next_block();
        }
        if unique
            .as_mut()
            .is_some_and(|set| set.insert(value) && set.len() > 256)
        {
            unique = None;
        }
    }
    global_tracker.merge(&block_tracker);
    global_tracker.finish();
    block_tracker.finish();

    if num_docs_with_value == 0 {
        dvm.write_long(-2)?;
        dvm.write_long(0)?;
        dvm.write_short(-1)?;
        dvm.write_byte(0xFF)?;
    } else if num_docs_with_value == max_doc as u64 {
        dvm.write_long(-1)?;
        dvm.write_long(0)?;
        dvm.write_short(-1)?;
        dvm.write_byte(0xFF)?;
    } else {
        write_disi(dvp, dvm, present)?;
    }

    dvm.write_long(num_values as i64)?;

    let mut min = global_tracker.min;
    let max = global_tracker.max;
    let num_bits;
    let mut do_blocks = false;
    let mut table: Option<Vec<i64>> = None;
    if min >= max {
        num_bits = 0;
        dvm.write_int(-1)?;
    } else {
        let use_table = unique.as_ref().is_some_and(|set| {
            set.len() > 1
                && unsigned_bits(set.len() as u64 - 1)
                    < unsigned_bits((max.wrapping_sub(min) / g) as u64)
        });
        if use_table {
            let set = unique.as_ref().expect("checked above");
            num_bits = unsigned_bits(set.len() as u64 - 1);
            let mut sorted: Vec<i64> = set.iter().copied().collect();
            sorted.sort_unstable();
            dvm.write_int(sorted.len() as i32)?;
            for value in &sorted {
                dvm.write_long(*value)?;
            }
            table = Some(sorted);
            min = 0;
            g = 1;
        } else {
            do_blocks = global_tracker.space_in_bits > 0
                && (block_tracker.space_in_bits as f64 / global_tracker.space_in_bits as f64)
                    <= 0.9;
            if do_blocks {
                num_bits = 0xFF;
                dvm.write_int(-2 - NUMERIC_BLOCK_SHIFT as i32)?;
            } else {
                num_bits = unsigned_bits((max.wrapping_sub(min) / g) as u64);
                if g == 1
                    && min > 0
                    && unsigned_bits(max as u64) == unsigned_bits(max.wrapping_sub(min) as u64)
                {
                    min = 0;
                }
                dvm.write_int(-1)?;
            }
        }
    }

    dvm.write_byte(num_bits as u8)?;
    dvm.write_long(min)?;
    dvm.write_long(g)?;
    let values_offset = dvd.file_pointer();
    dvm.write_long(values_offset as i64)?;
    let jump_table_offset = if do_blocks {
        write_values_multiple_blocks(dvd, stream, g)?
    } else {
        if num_bits != 0 {
            write_values_single_block(dvd, stream, num_bits, min, g, table.as_deref())?;
        }
        -1
    };
    dvm.write_long((dvd.file_pointer() - values_offset) as i64)?;
    dvm.write_long(jump_table_offset)?;
    Ok((num_docs_with_value, num_values))
}

/// Writes a sparse document set's `IndexedDISI` into `.dvp` and its metadata.
fn write_disi(
    dvp: &mut ByteArrayDataOutput,
    dvm: &mut ByteArrayDataOutput,
    present: &[i32],
) -> Result<()> {
    let offset = dvp.file_pointer();
    dvm.write_long(offset as i64)?;
    let jump_table_entry_count =
        indexed_disi::write_bit_set(dvp, present, DEFAULT_DENSE_RANK_POWER)?;
    dvm.write_long((dvp.file_pointer() - offset) as i64)?;
    dvm.write_short(jump_table_entry_count)?;
    dvm.write_byte(DEFAULT_DENSE_RANK_POWER as u8)?;
    Ok(())
}

/// Writes the whole stream with one `DirectWriter`, applying table/GCD/min.
fn write_values_single_block(
    dvd: &mut ByteArrayDataOutput,
    stream: &[i64],
    num_bits: u32,
    min: i64,
    g: i64,
    table: Option<&[i64]>,
) -> Result<()> {
    let mut writer = DirectWriter::new(stream.len() as u64, num_bits)?;
    for &value in stream {
        let encoded = match table {
            Some(table) => table
                .binary_search(&value)
                .map_err(|_| Error::corrupt("numeric value missing from its table"))?
                as u64,
            None => (value.wrapping_sub(min) / g) as u64,
        };
        writer.add(encoded)?;
    }
    writer.finish_into(dvd)
}

/// Writes the stream as blocks of varying bit width plus a jump table.
///
/// Returns the absolute `.dvd` offset of the jump table.
fn write_values_multiple_blocks(
    dvd: &mut ByteArrayDataOutput,
    stream: &[i64],
    g: i64,
) -> Result<i64> {
    let mut offsets: Vec<i64> = Vec::new();
    let mut start = 0usize;
    while start < stream.len() {
        let end = (start + NUMERIC_BLOCK_SIZE as usize).min(stream.len());
        offsets.push(dvd.file_pointer() as i64);
        write_block(dvd, &stream[start..end], g)?;
        start = end;
    }
    let offsets_origo = dvd.file_pointer() as i64;
    for offset in &offsets {
        dvd.write_long(*offset)?;
    }
    dvd.write_long(offsets_origo)?;
    Ok(offsets_origo)
}

/// Writes one numeric block: a constant, or a bit width, delta and payload.
fn write_block(dvd: &mut ByteArrayDataOutput, values: &[i64], g: i64) -> Result<()> {
    let mut min = values[0];
    let mut max = values[0];
    for &value in &values[1..] {
        min = min.min(value);
        max = max.max(value);
    }
    if min == max {
        dvd.write_byte(0)?;
        dvd.write_long(min)?;
    } else {
        let bits_per_value = unsigned_bits((max.wrapping_sub(min) / g) as u64);
        let mut writer = DirectWriter::new(values.len() as u64, bits_per_value)?;
        for &value in values {
            writer.add((value.wrapping_sub(min) / g) as u64)?;
        }
        let bytes = writer.finish()?;
        dvd.write_byte(bits_per_value as u8)?;
        dvd.write_long(min)?;
        dvd.write_int(bytes.len() as i32)?;
        dvd.write_bytes(&bytes)?;
    }
    Ok(())
}

/// Writes a binary column: the concatenated bytes, a presence set and, when
/// the lengths vary, a monotonic address table.
fn write_binary(
    dvd: &mut ByteArrayDataOutput,
    dvm: &mut ByteArrayDataOutput,
    dvp: &mut ByteArrayDataOutput,
    max_doc: usize,
    values: &[Vec<u8>],
) -> Result<()> {
    let present: Vec<i32> = values
        .iter()
        .enumerate()
        .filter(|(_, value)| !value.is_empty())
        .map(|(doc, _)| doc as i32)
        .collect();

    let start = dvd.file_pointer();
    dvm.write_long(start as i64)?;
    let mut min_length = i32::MAX;
    let mut max_length = 0i32;
    for &doc in &present {
        let value = &values[doc as usize];
        dvd.write_bytes(value)?;
        min_length = min_length.min(value.len() as i32);
        max_length = max_length.max(value.len() as i32);
    }
    dvm.write_long((dvd.file_pointer() - start) as i64)?;

    if present.is_empty() {
        dvm.write_long(-2)?;
        dvm.write_long(0)?;
        dvm.write_short(-1)?;
        dvm.write_byte(0xFF)?;
    } else if present.len() == max_doc {
        dvm.write_long(-1)?;
        dvm.write_long(0)?;
        dvm.write_short(-1)?;
        dvm.write_byte(0xFF)?;
    } else {
        write_disi(dvp, dvm, &present)?;
    }

    dvm.write_int(present.len() as i32)?;
    dvm.write_int(min_length)?;
    dvm.write_int(max_length)?;
    if max_length > min_length {
        let addresses_start = dvd.file_pointer();
        dvm.write_long(addresses_start as i64)?;
        dvm.write_vint(DIRECT_MONOTONIC_BLOCK_SHIFT as i32)?;
        let mut addresses = Vec::with_capacity(present.len() + 1);
        let mut address = 0i64;
        addresses.push(0);
        for &doc in &present {
            address += values[doc as usize].len() as i64;
            addresses.push(address);
        }
        let (meta, data) = monotonic(addresses)?;
        dvm.write_bytes(&meta)?;
        dvd.write_bytes(&data)?;
        dvm.write_long((dvd.file_pointer() - addresses_start) as i64)?;
    }
    Ok(())
}

/// Writes a monotonic address table over per-document counts.
fn write_addresses(
    dvd: &mut ByteArrayDataOutput,
    dvm: &mut ByteArrayDataOutput,
    counts: &[i64],
) -> Result<()> {
    let start = dvd.file_pointer();
    dvm.write_long(start as i64)?;
    dvm.write_vint(DIRECT_MONOTONIC_BLOCK_SHIFT as i32)?;
    let mut addresses = Vec::with_capacity(counts.len() + 1);
    let mut address = 0i64;
    addresses.push(0);
    for &count in counts {
        address += count;
        addresses.push(address);
    }
    let (meta, data) = monotonic(addresses)?;
    dvm.write_bytes(&meta)?;
    dvd.write_bytes(&data)?;
    dvm.write_long((dvd.file_pointer() - start) as i64)?;
    Ok(())
}

/// Writes a sorted column's ordinals and term dictionary.
fn write_sorted(
    dvd: &mut ByteArrayDataOutput,
    dvm: &mut ByteArrayDataOutput,
    dvp: &mut ByteArrayDataOutput,
    max_doc: usize,
    terms: &[Vec<u8>],
    ordinals: &[i32],
) -> Result<()> {
    let present: Vec<i32> = ordinals
        .iter()
        .enumerate()
        .filter(|(_, ordinal)| **ordinal >= 0)
        .map(|(doc, _)| doc as i32)
        .collect();
    let stream: Vec<i64> = ordinals
        .iter()
        .filter(|ordinal| **ordinal >= 0)
        .map(|ordinal| *ordinal as i64)
        .collect();
    write_values(dvd, dvm, dvp, max_doc, &present, &stream, true)?;
    write_terms_dict(dvd, dvm, terms)
}

/// Writes the prefix-compressed, LZ4-blocked term dictionary.
fn write_terms_dict(
    dvd: &mut ByteArrayDataOutput,
    dvm: &mut ByteArrayDataOutput,
    terms: &[Vec<u8>],
) -> Result<()> {
    let size = terms.len();
    dvm.write_vlong(size as i64)?;
    dvm.write_int(DIRECT_MONOTONIC_BLOCK_SHIFT as i32)?;

    let start = dvd.file_pointer();
    let mut buffer: Vec<u8> = Vec::with_capacity(1 << 14);
    let mut ht = HashTable::new();
    let mut block_offsets: Vec<i64> = Vec::new();
    let mut max_length = 0i32;
    let mut max_block_length = 0i32;
    let mut previous: Vec<u8> = Vec::new();
    let mut dict_length = 0usize;

    for (ord, term) in terms.iter().enumerate() {
        if ord as u64 & TERMS_DICT_BLOCK_LZ4_MASK == 0 {
            if ord != 0 {
                let uncompressed = buffer.len() - dict_length;
                compress_block(dvd, &buffer, dict_length, uncompressed, &mut ht)?;
                max_block_length = max_block_length.max(uncompressed as i32);
                buffer.clear();
            }
            block_offsets.push((dvd.file_pointer() - start) as i64);
            dvd.write_vint(term.len() as i32)?;
            dvd.write_bytes(term)?;
            buffer.extend_from_slice(term);
            dict_length = term.len();
        } else {
            let prefix = common_prefix(&previous, term);
            let suffix = term.len() - prefix;
            let token = (prefix.min(15) as u8) | ((suffix.saturating_sub(1).min(15)) as u8) << 4;
            buffer.push(token);
            if prefix >= 15 {
                write_vint_vec(&mut buffer, (prefix - 15) as i32);
            }
            if suffix >= 16 {
                write_vint_vec(&mut buffer, (suffix - 16) as i32);
            }
            buffer.extend_from_slice(&term[prefix..]);
        }
        max_length = max_length.max(term.len() as i32);
        previous.clear();
        previous.extend_from_slice(term);
    }
    if buffer.len() > dict_length {
        let uncompressed = buffer.len() - dict_length;
        compress_block(dvd, &buffer, dict_length, uncompressed, &mut ht)?;
        max_block_length = max_block_length.max(uncompressed as i32);
    }

    let (addresses_meta, addresses_data) = monotonic(block_offsets)?;
    dvm.write_bytes(&addresses_meta)?;
    dvm.write_int(max_length)?;
    dvm.write_int(max_block_length)?;
    dvm.write_long(start as i64)?;
    dvm.write_long((dvd.file_pointer() - start) as i64)?;
    let addresses_start = dvd.file_pointer();
    dvd.write_bytes(&addresses_data)?;
    dvm.write_long(addresses_start as i64)?;
    dvm.write_long(addresses_data.len() as i64)?;

    write_terms_index(dvd, dvm, terms)
}

/// Compresses one dictionary block, prepending its uncompressed length.
fn compress_block(
    dvd: &mut ByteArrayDataOutput,
    buffer: &[u8],
    dict_length: usize,
    uncompressed: usize,
    ht: &mut HashTable,
) -> Result<()> {
    dvd.write_vint(uncompressed as i32)?;
    lz4::compress_with_dictionary(buffer, 0, dict_length, uncompressed, dvd, ht)
}

/// Writes the reverse term index used to seek into the dictionary.
fn write_terms_index(
    dvd: &mut ByteArrayDataOutput,
    dvm: &mut ByteArrayDataOutput,
    terms: &[Vec<u8>],
) -> Result<()> {
    dvm.write_int(TERMS_DICT_REVERSE_INDEX_SHIFT as i32)?;
    let start = dvd.file_pointer();
    let mut offsets: Vec<i64> = Vec::new();
    let mut previous: Vec<u8> = Vec::new();
    let mut offset = 0i64;
    for (ord, term) in terms.iter().enumerate() {
        if ord as u64 & TERMS_DICT_REVERSE_INDEX_MASK == 0 {
            offsets.push(offset);
            let sort_key_length = if ord == 0 {
                0
            } else {
                common_prefix(&previous, term) + 1
            };
            offset += sort_key_length as i64;
            dvd.write_bytes(&term[..sort_key_length])?;
        } else if ord as u64 & TERMS_DICT_REVERSE_INDEX_MASK == TERMS_DICT_REVERSE_INDEX_MASK {
            previous.clear();
            previous.extend_from_slice(term);
        }
    }
    offsets.push(offset);

    let (index_meta, index_data) = monotonic(offsets)?;
    dvm.write_bytes(&index_meta)?;
    dvm.write_long(start as i64)?;
    dvm.write_long((dvd.file_pointer() - start) as i64)?;
    let addresses_start = dvd.file_pointer();
    dvd.write_bytes(&index_data)?;
    dvm.write_long(addresses_start as i64)?;
    dvm.write_long(index_data.len() as i64)?;
    Ok(())
}

/// A [`DataInput`] over a borrowed byte slice.
struct SliceInput<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> SliceInput<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        SliceInput { bytes, position: 0 }
    }
}

impl DataInput for SliceInput<'_> {
    fn read_byte(&mut self) -> Result<u8> {
        let byte = *self
            .bytes
            .get(self.position)
            .ok_or_else(|| Error::corrupt("read past the end of a slice"))?;
        self.position += 1;
        Ok(byte)
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()> {
        let end = self.position + buf.len();
        let slice = self
            .bytes
            .get(self.position..end)
            .ok_or_else(|| Error::corrupt("read past the end of a slice"))?;
        buf.copy_from_slice(slice);
        self.position = end;
        Ok(())
    }
}

/// Reads a little-endian `i32` from `bytes[offset..]`.
fn read_i32(bytes: &[u8], offset: usize) -> Result<i32> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| Error::corrupt("numeric block lies outside the data file"))?;
    Ok(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Reads a little-endian `i64` from `bytes[offset..]`.
fn read_i64(bytes: &[u8], offset: usize) -> Result<i64> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or_else(|| Error::corrupt("numeric block lies outside the data file"))?;
    Ok(i64::from_le_bytes(slice.try_into().unwrap()))
}

/// One numeric (or ordinal) entry in the metadata.
#[derive(Clone, Debug)]
struct NumericEntry {
    docs_with_field_offset: i64,
    docs_with_field_length: i64,
    jump_table_entry_count: i16,
    dense_rank_power: i8,
    num_values: i64,
    table: Option<Vec<i64>>,
    block_shift: i32,
    bits_per_value: u8,
    min_value: i64,
    gcd: i64,
    values_offset: i64,
    values_length: i64,
    value_jump_table_offset: i64,
}

/// Loads a `DirectMonotonicReader.Meta` from the metadata stream.
fn load_monotonic_meta(
    meta: &mut dyn DataInput,
    num_values: u64,
    block_shift: u32,
) -> Result<DirectMonotonicMeta> {
    let num_blocks = if num_values == 0 {
        0
    } else {
        (((num_values - 1) >> block_shift) + 1) as usize
    };
    let mut records = vec![0u8; num_blocks * 21];
    meta.read_bytes(&mut records)?;
    DirectMonotonicMeta::load(&records, num_values, block_shift)
}

/// Reads a numeric entry's metadata.
fn read_numeric_entry(meta: &mut dyn DataInput) -> Result<NumericEntry> {
    let docs_with_field_offset = meta.read_long()?;
    let docs_with_field_length = meta.read_long()?;
    let jump_table_entry_count = meta.read_short()?;
    let dense_rank_power = meta.read_byte()? as i8;
    let num_values = meta.read_long()?;
    let table_size = meta.read_int()?;
    let table = if table_size >= 0 {
        let mut table = Vec::with_capacity(table_size as usize);
        for _ in 0..table_size {
            table.push(meta.read_long()?);
        }
        Some(table)
    } else {
        None
    };
    let block_shift = if table_size < -1 { -2 - table_size } else { -1 };
    let bits_per_value = meta.read_byte()?;
    let min_value = meta.read_long()?;
    let gcd = meta.read_long()?;
    let values_offset = meta.read_long()?;
    let values_length = meta.read_long()?;
    let value_jump_table_offset = meta.read_long()?;
    Ok(NumericEntry {
        docs_with_field_offset,
        docs_with_field_length,
        jump_table_entry_count,
        dense_rank_power,
        num_values,
        table,
        block_shift,
        bits_per_value,
        min_value,
        gcd,
        values_offset,
        values_length,
        value_jump_table_offset,
    })
}

/// A binary entry in the metadata.
struct BinaryEntry {
    data_offset: i64,
    docs_with_field_offset: i64,
    docs_with_field_length: i64,
    jump_table_entry_count: i16,
    dense_rank_power: i8,
    min_length: i32,
    max_length: i32,
    addresses_offset: i64,
    addresses_length: i64,
    addresses_meta: Option<DirectMonotonicMeta>,
}

/// Reads a binary entry's metadata.
fn read_binary_entry(meta: &mut dyn DataInput) -> Result<BinaryEntry> {
    let data_offset = meta.read_long()?;
    let _data_length = meta.read_long()?;
    let docs_with_field_offset = meta.read_long()?;
    let docs_with_field_length = meta.read_long()?;
    let jump_table_entry_count = meta.read_short()?;
    let dense_rank_power = meta.read_byte()? as i8;
    let num_docs_with_field = meta.read_int()?;
    let min_length = meta.read_int()?;
    let max_length = meta.read_int()?;
    let mut addresses_offset = 0;
    let mut addresses_length = 0;
    let mut addresses_meta = None;
    if min_length < max_length {
        addresses_offset = meta.read_long()?;
        let block_shift = meta.read_vint()? as u32;
        addresses_meta = Some(load_monotonic_meta(
            meta,
            num_docs_with_field as u64 + 1,
            block_shift,
        )?);
        addresses_length = meta.read_long()?;
    }
    Ok(BinaryEntry {
        data_offset,
        docs_with_field_offset,
        docs_with_field_length,
        jump_table_entry_count,
        dense_rank_power,
        min_length,
        max_length,
        addresses_offset,
        addresses_length,
        addresses_meta,
    })
}

/// The term dictionary metadata.
///
/// Only the fields the reader needs to reconstruct the terms are kept; the
/// remaining ones (lengths, reverse index) are read to advance the stream.
struct TermsDictEntry {
    terms_dict_size: i64,
    terms_addresses_meta: DirectMonotonicMeta,
    terms_data_offset: i64,
    terms_addresses_offset: i64,
    terms_addresses_length: i64,
}

/// Reads the term dictionary metadata.
fn read_term_dict(meta: &mut dyn DataInput) -> Result<TermsDictEntry> {
    let terms_dict_size = meta.read_vlong()?;
    let block_shift = meta.read_int()? as u32;
    let addresses_size = (terms_dict_size as u64 + (1 << TERMS_DICT_BLOCK_LZ4_SHIFT) - 1)
        >> TERMS_DICT_BLOCK_LZ4_SHIFT;
    let terms_addresses_meta = load_monotonic_meta(meta, addresses_size, block_shift)?;
    let _max_term_length = meta.read_int()?;
    let _max_block_length = meta.read_int()?;
    let terms_data_offset = meta.read_long()?;
    let _terms_data_length = meta.read_long()?;
    let terms_addresses_offset = meta.read_long()?;
    let terms_addresses_length = meta.read_long()?;
    let _index_shift = meta.read_int()?;
    let index_size = (terms_dict_size as u64 + (1 << TERMS_DICT_REVERSE_INDEX_SHIFT) - 1)
        >> TERMS_DICT_REVERSE_INDEX_SHIFT;
    let _index_meta = load_monotonic_meta(meta, 1 + index_size, block_shift)?;
    let _terms_index_offset = meta.read_long()?;
    let _terms_index_length = meta.read_long()?;
    let _terms_index_addresses_offset = meta.read_long()?;
    let _terms_index_addresses_length = meta.read_long()?;
    Ok(TermsDictEntry {
        terms_dict_size,
        terms_addresses_meta,
        terms_data_offset,
        terms_addresses_offset,
        terms_addresses_length,
    })
}

/// A sorted-numeric entry: a numeric entry plus per-document addresses.
struct SortedNumericEntry {
    numeric: NumericEntry,
    addresses_offset: i64,
    addresses_length: i64,
    addresses_meta: Option<DirectMonotonicMeta>,
}

/// Reads a sorted-numeric entry's metadata.
fn read_sorted_numeric_entry(meta: &mut dyn DataInput) -> Result<SortedNumericEntry> {
    let numeric = read_numeric_entry(meta)?;
    let num_docs_with_field = meta.read_int()?;
    let mut addresses_offset = 0;
    let mut addresses_length = 0;
    let mut addresses_meta = None;
    if num_docs_with_field as i64 != numeric.num_values {
        addresses_offset = meta.read_long()?;
        let block_shift = meta.read_vint()? as u32;
        addresses_meta = Some(load_monotonic_meta(
            meta,
            num_docs_with_field as u64 + 1,
            block_shift,
        )?);
        addresses_length = meta.read_long()?;
    }
    Ok(SortedNumericEntry {
        numeric,
        addresses_offset,
        addresses_length,
        addresses_meta,
    })
}

/// Reads every column written by [`write_all`].
///
/// `dvd` and `dvp` are the whole `.dvd` / `.dvp` files (metadata addresses are
/// absolute file pointers), and `meta` is positioned just past the `.dvm` index
/// header.
///
/// # Errors
///
/// Returns [`Error::Corrupt`] for an invalid type byte or truncated payload.
pub fn read(
    dvd: &[u8],
    dvp: &[u8],
    meta: &mut dyn DataInput,
    max_doc: usize,
) -> Result<BTreeMap<i32, DocValuesColumn>> {
    let mut columns = BTreeMap::new();
    loop {
        let field_number = meta.read_int()?;
        if field_number == -1 {
            break;
        }
        let type_id = meta.read_byte()?;
        let column = match type_id {
            NUMERIC => {
                let entry = read_numeric_entry(meta)?;
                numeric_column(dvd, dvp, max_doc, &entry)?
            }
            BINARY => {
                let entry = read_binary_entry(meta)?;
                binary_column(dvd, dvp, max_doc, &entry)?
            }
            SORTED => {
                let ords = read_numeric_entry(meta)?;
                let terms = read_term_dict(meta)?;
                sorted_column(dvd, dvp, max_doc, &ords, &terms)?
            }
            SORTED_SET => {
                let multi_valued = meta.read_byte()?;
                match multi_valued {
                    0 => {
                        let ords = read_numeric_entry(meta)?;
                        let terms = read_term_dict(meta)?;
                        sorted_set_single(dvd, dvp, max_doc, &ords, &terms)?
                    }
                    1 => {
                        let entry = read_sorted_numeric_entry(meta)?;
                        let terms = read_term_dict(meta)?;
                        sorted_set_multi(dvd, dvp, max_doc, &entry, &terms)?
                    }
                    other => {
                        return Err(Error::corrupt(format!("invalid multiValued flag: {other}")));
                    }
                }
            }
            SORTED_NUMERIC => {
                let entry = read_sorted_numeric_entry(meta)?;
                sorted_numeric_column(dvd, dvp, max_doc, &entry)?
            }
            other => {
                return Err(Error::corrupt(format!("invalid doc values type: {other}")));
            }
        };
        columns.insert(field_number, column);
    }
    Ok(columns)
}

/// The documents that have a value, from a `-2`/`-1`/`IndexedDISI` doc set.
fn docs_with_field(
    dvp: &[u8],
    offset: i64,
    length: i64,
    jump_table_entry_count: i16,
    dense_rank_power: i8,
    max_doc: usize,
) -> Result<Vec<i32>> {
    if offset == -2 {
        return Ok(Vec::new());
    }
    if offset == -1 {
        return Ok((0..max_doc as i32).collect());
    }
    let jump_bytes = if jump_table_entry_count < 0 {
        0
    } else {
        jump_table_entry_count as usize * 8
    };
    let total = length as usize;
    if total < jump_bytes {
        return Err(Error::corrupt(
            "docsWithFieldLength is smaller than its jump table",
        ));
    }
    let start = offset as usize;
    let block = dvp
        .get(start..start + total - jump_bytes)
        .ok_or_else(|| Error::corrupt("doc set lies outside the presence file"))?;
    indexed_disi::decode_docs(block, dense_rank_power)
}

/// The `index`-th value of a numeric entry's dense value stream.
fn numeric_value(dvd: &[u8], entry: &NumericEntry, index: u64) -> Result<i64> {
    if entry.bits_per_value == 0 {
        return Ok(entry.min_value);
    }
    if entry.block_shift >= 0 {
        let shift = entry.block_shift as u32;
        let block = index >> shift;
        let jump = entry.value_jump_table_offset as usize + (block as usize) * 8;
        let block_start = read_i64(dvd, jump)? as usize;
        let bits_per_value = *dvd
            .get(block_start)
            .ok_or_else(|| Error::corrupt("numeric block lies outside the data file"))?
            as u32;
        let delta = read_i64(dvd, block_start + 1)?;
        if bits_per_value == 0 {
            return Ok(delta);
        }
        let length = read_i32(dvd, block_start + 9)? as usize;
        let values_start = block_start + 13;
        let slice = dvd
            .get(values_start..values_start + length)
            .ok_or_else(|| Error::corrupt("numeric block lies outside the data file"))?;
        let reader = DirectReader::new(slice, bits_per_value)?;
        let encoded = reader.get(index & ((1u64 << shift) - 1));
        Ok(entry.gcd.wrapping_mul(encoded as i64).wrapping_add(delta))
    } else {
        let start = entry.values_offset as usize;
        let slice = dvd
            .get(start..start + entry.values_length as usize)
            .ok_or_else(|| Error::corrupt("numeric values lie outside the data file"))?;
        let reader = DirectReader::new(slice, entry.bits_per_value as u32)?;
        let encoded = reader.get(index);
        Ok(match &entry.table {
            Some(table) => *table
                .get(encoded as usize)
                .ok_or_else(|| Error::corrupt("numeric table ordinal out of range"))?,
            None => entry
                .gcd
                .wrapping_mul(encoded as i64)
                .wrapping_add(entry.min_value),
        })
    }
}

/// Reads a little-endian `i32` variable-length integer from `dvd`, advancing `pos`.
fn read_vint_at(dvd: &[u8], pos: &mut usize) -> Result<i32> {
    let mut value = 0i32;
    let mut shift = 0;
    loop {
        let byte = *dvd
            .get(*pos)
            .ok_or_else(|| Error::corrupt("truncated vInt"))?;
        *pos += 1;
        let mask = if shift == 28 { 0x0F } else { 0x7F };
        value |= ((byte & mask) as i32) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
        if shift >= 28 {
            return Err(Error::corrupt("invalid vInt encoding"));
        }
        shift += 7;
    }
}

/// Reconstructs the term dictionary from a term-dictionary entry.
fn read_terms_dict(dvd: &[u8], entry: &TermsDictEntry) -> Result<Vec<Vec<u8>>> {
    let size = entry.terms_dict_size as u64;
    let mut terms: Vec<Vec<u8>> = Vec::with_capacity(size as usize);
    if size == 0 {
        return Ok(terms);
    }
    let addresses = DirectMonotonicReader::new(
        entry.terms_addresses_meta.clone(),
        dvd.get(
            entry.terms_addresses_offset as usize
                ..(entry.terms_addresses_offset + entry.terms_addresses_length) as usize,
        )
        .ok_or_else(|| Error::corrupt("term addresses lie outside the data file"))?,
    )?;

    let mut ord = 0u64;
    while ord < size {
        let block = ord >> TERMS_DICT_BLOCK_LZ4_SHIFT;
        let mut pos = (entry.terms_data_offset + addresses.get(block)) as usize;
        let first_length = read_vint_at(dvd, &mut pos)? as usize;
        let first = dvd
            .get(pos..pos + first_length)
            .ok_or_else(|| Error::corrupt("term lies outside the data file"))?
            .to_vec();
        pos += first_length;
        terms.push(first.clone());
        ord += 1;

        let remaining =
            (size - (block << TERMS_DICT_BLOCK_LZ4_SHIFT)).min(1 << TERMS_DICT_BLOCK_LZ4_SHIFT);
        if remaining > 1 {
            let uncompressed = read_vint_at(dvd, &mut pos)? as usize;
            let mut buffer = vec![0u8; first.len() + uncompressed];
            buffer[..first.len()].copy_from_slice(&first);
            let mut compressed = SliceInput::new(
                dvd.get(pos..)
                    .ok_or_else(|| Error::corrupt("term block lies outside the data file"))?,
            );
            lz4::decompress(&mut compressed, uncompressed, &mut buffer, first.len())?;

            let mut cursor = SliceInput::new(&buffer);
            cursor.position = first.len();
            let mut previous = first;
            for _ in 1..remaining {
                let token = cursor.read_byte()?;
                let mut prefix = (token & 0x0F) as usize;
                let mut suffix = 1 + (token >> 4) as usize;
                if prefix == 15 {
                    prefix += cursor.read_vint()? as usize;
                }
                if suffix == 16 {
                    suffix += cursor.read_vint()? as usize;
                }
                let mut term = vec![0u8; prefix + suffix];
                if prefix > previous.len() {
                    return Err(Error::corrupt("term prefix exceeds the previous term"));
                }
                term[..prefix].copy_from_slice(&previous[..prefix]);
                cursor.read_bytes(&mut term[prefix..])?;
                terms.push(term.clone());
                previous = term;
                ord += 1;
            }
        }
    }
    Ok(terms)
}

/// Converts a byte dictionary to UTF-8 strings.
fn to_strings(terms: Vec<Vec<u8>>) -> Result<Vec<String>> {
    terms
        .into_iter()
        .map(|bytes| {
            String::from_utf8(bytes).map_err(|e| Error::corrupt(format!("non-UTF-8 term: {e}")))
        })
        .collect()
}

/// Builds a monotonic reader over an `.dvd` region.
fn address_reader<'a>(
    meta: &DirectMonotonicMeta,
    dvd: &'a [u8],
    offset: i64,
    length: i64,
) -> Result<DirectMonotonicReader<'a>> {
    let slice = dvd
        .get(offset as usize..(offset + length) as usize)
        .ok_or_else(|| Error::corrupt("addresses lie outside the data file"))?;
    DirectMonotonicReader::new(meta.clone(), slice)
}

/// Reconstructs a numeric column.
fn numeric_column(
    dvd: &[u8],
    dvp: &[u8],
    max_doc: usize,
    entry: &NumericEntry,
) -> Result<DocValuesColumn> {
    let docs = docs_with_field(
        dvp,
        entry.docs_with_field_offset,
        entry.docs_with_field_length,
        entry.jump_table_entry_count,
        entry.dense_rank_power,
        max_doc,
    )?;
    let mut values = vec![None; max_doc];
    for (index, &doc) in docs.iter().enumerate() {
        values[doc as usize] = Some(numeric_value(dvd, entry, index as u64)?);
    }
    Ok(DocValuesColumn::Numeric(values))
}

/// Reconstructs a binary column.
fn binary_column(
    dvd: &[u8],
    dvp: &[u8],
    max_doc: usize,
    entry: &BinaryEntry,
) -> Result<DocValuesColumn> {
    let docs = docs_with_field(
        dvp,
        entry.docs_with_field_offset,
        entry.docs_with_field_length,
        entry.jump_table_entry_count,
        entry.dense_rank_power,
        max_doc,
    )?;
    let mut values = vec![Vec::new(); max_doc];
    if docs.is_empty() {
        return Ok(DocValuesColumn::Binary(values));
    }
    if entry.min_length == entry.max_length {
        let length = entry.max_length as usize;
        for (index, &doc) in docs.iter().enumerate() {
            let start = entry.data_offset as usize + index * length;
            values[doc as usize] = dvd
                .get(start..start + length)
                .ok_or_else(|| Error::corrupt("binary value lies outside the data file"))?
                .to_vec();
        }
    } else {
        let meta = entry
            .addresses_meta
            .as_ref()
            .ok_or_else(|| Error::corrupt("variable-length binary has no address table"))?;
        let addresses = address_reader(meta, dvd, entry.addresses_offset, entry.addresses_length)?;
        for (index, &doc) in docs.iter().enumerate() {
            let start = addresses.get(index as u64);
            let end = addresses.get(index as u64 + 1);
            let from = (entry.data_offset + start) as usize;
            let to = (entry.data_offset + end) as usize;
            values[doc as usize] = dvd
                .get(from..to)
                .ok_or_else(|| Error::corrupt("binary value lies outside the data file"))?
                .to_vec();
        }
    }
    Ok(DocValuesColumn::Binary(values))
}

/// Reconstructs a sorted column from ordinals and a term dictionary.
fn sorted_column(
    dvd: &[u8],
    dvp: &[u8],
    max_doc: usize,
    ords: &NumericEntry,
    terms: &TermsDictEntry,
) -> Result<DocValuesColumn> {
    let dictionary = to_strings(read_terms_dict(dvd, terms)?)?;
    let docs = docs_with_field(
        dvp,
        ords.docs_with_field_offset,
        ords.docs_with_field_length,
        ords.jump_table_entry_count,
        ords.dense_rank_power,
        max_doc,
    )?;
    let mut ordinals = vec![-1i32; max_doc];
    for (index, &doc) in docs.iter().enumerate() {
        ordinals[doc as usize] = numeric_value(dvd, ords, index as u64)? as i32;
    }
    Ok(DocValuesColumn::Sorted {
        dictionary,
        ordinals,
    })
}

/// Reads the flattened ordinal/value stream of a list entry per document.
fn list_stream(
    dvd: &[u8],
    dvp: &[u8],
    max_doc: usize,
    entry: &SortedNumericEntry,
) -> Result<(Vec<i32>, Vec<Vec<u64>>)> {
    let numeric = &entry.numeric;
    let docs = docs_with_field(
        dvp,
        numeric.docs_with_field_offset,
        numeric.docs_with_field_length,
        numeric.jump_table_entry_count,
        numeric.dense_rank_power,
        max_doc,
    )?;
    let mut ranges = vec![Vec::new(); max_doc];
    if entry.addresses_meta.is_none() {
        for (index, &doc) in docs.iter().enumerate() {
            ranges[doc as usize] = vec![index as u64];
        }
        return Ok((docs, ranges));
    }
    let meta = entry.addresses_meta.as_ref().unwrap();
    let addresses = address_reader(meta, dvd, entry.addresses_offset, entry.addresses_length)?;
    for (index, &doc) in docs.iter().enumerate() {
        let start = addresses.get(index as u64) as u64;
        let end = addresses.get(index as u64 + 1) as u64;
        ranges[doc as usize] = (start..end).collect();
    }
    Ok((docs, ranges))
}

/// Reconstructs a sorted-numeric column.
fn sorted_numeric_column(
    dvd: &[u8],
    dvp: &[u8],
    max_doc: usize,
    entry: &SortedNumericEntry,
) -> Result<DocValuesColumn> {
    let (_, ranges) = list_stream(dvd, dvp, max_doc, entry)?;
    let mut values: Vec<Vec<i64>> = vec![Vec::new(); max_doc];
    for (doc, indices) in ranges.iter().enumerate() {
        let mut list = Vec::with_capacity(indices.len());
        for &index in indices {
            list.push(numeric_value(dvd, &entry.numeric, index)?);
        }
        values[doc] = list;
    }
    Ok(DocValuesColumn::SortedNumeric(values))
}

/// Reconstructs a single-valued sorted-set column.
fn sorted_set_single(
    dvd: &[u8],
    dvp: &[u8],
    max_doc: usize,
    ords: &NumericEntry,
    terms: &TermsDictEntry,
) -> Result<DocValuesColumn> {
    let dictionary = to_strings(read_terms_dict(dvd, terms)?)?;
    let docs = docs_with_field(
        dvp,
        ords.docs_with_field_offset,
        ords.docs_with_field_length,
        ords.jump_table_entry_count,
        ords.dense_rank_power,
        max_doc,
    )?;
    let mut ordinals: Vec<Vec<i32>> = vec![Vec::new(); max_doc];
    for (index, &doc) in docs.iter().enumerate() {
        ordinals[doc as usize] = vec![numeric_value(dvd, ords, index as u64)? as i32];
    }
    Ok(DocValuesColumn::SortedSet {
        dictionary,
        ordinals,
    })
}

/// Reconstructs a multi-valued sorted-set column.
fn sorted_set_multi(
    dvd: &[u8],
    dvp: &[u8],
    max_doc: usize,
    entry: &SortedNumericEntry,
    terms: &TermsDictEntry,
) -> Result<DocValuesColumn> {
    let dictionary = to_strings(read_terms_dict(dvd, terms)?)?;
    let (_, ranges) = list_stream(dvd, dvp, max_doc, entry)?;
    let mut ordinals: Vec<Vec<i32>> = vec![Vec::new(); max_doc];
    for (doc, indices) in ranges.iter().enumerate() {
        let mut list = Vec::with_capacity(indices.len());
        for &index in indices {
            list.push(numeric_value(dvd, &entry.numeric, index)? as i32);
        }
        ordinals[doc] = list;
    }
    Ok(DocValuesColumn::SortedSet {
        dictionary,
        ordinals,
    })
}

#[cfg(test)]
mod tests {
    use crate::store::ByteArrayDataInput;
    use crate::util::constants::ID_LENGTH;

    use super::*;

    /// Writes `columns`, then reads them back through [`read`] and compares.
    fn roundtrip(columns: &BTreeMap<i32, DocValuesColumn>, max_doc: usize) {
        let id = [7u8; ID_LENGTH];
        let order: Vec<i32> = columns.keys().copied().collect();
        let files = write_all(&id, max_doc, columns, &order).unwrap();
        let skip =
            crate::codecs::codec_util::index_header_length(DOC_VALUES_METADATA_CODEC, "") as usize;
        let mut meta = ByteArrayDataInput::new(files.dvm[skip..].to_vec());
        let read_back = read(&files.dvd, &files.dvp, &mut meta, max_doc).unwrap();
        assert_eq!(&read_back, columns);
    }

    #[test]
    fn field_order_follows_lucenes_field_hash() {
        // The names from Lucene's own `IndexingChain` ordering: with these four
        // fields, Lucene flushes "color", then "price", then "blob".
        let fields = [(0, "body"), (1, "price"), (2, "color"), (3, "blob")];
        assert_eq!(lucene_field_order(&fields), vec![0, 2, 1, 3]);
    }

    #[test]
    fn roundtrips_a_dense_numeric_column() {
        let values: Vec<Option<i64>> = (0..500).map(|i| Some(i * 3 - 40)).collect();
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::Numeric(values));
        roundtrip(&columns, 500);
    }

    #[test]
    fn roundtrips_a_sparse_numeric_column() {
        let values: Vec<Option<i64>> = (0..500)
            .map(|i| if i % 7 == 0 { Some(i as i64 * 5) } else { None })
            .collect();
        let mut columns = BTreeMap::new();
        columns.insert(3, DocValuesColumn::Numeric(values));
        roundtrip(&columns, 500);
    }

    #[test]
    fn roundtrips_an_empty_numeric_column() {
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::Numeric(vec![None; 10]));
        roundtrip(&columns, 10);
    }

    #[test]
    fn roundtrips_a_numeric_column_that_spans_blocks() {
        // More than one NUMERIC_BLOCK_SIZE, with a range wide enough to make the
        // block-wise encoding the cheaper one.
        let values: Vec<Option<i64>> = (0..40_000)
            .map(|i| Some((i as i64 * 2_654_435_761) % 10_000_007))
            .collect();
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::Numeric(values));
        roundtrip(&columns, 40_000);
    }

    #[test]
    fn roundtrips_binary_columns() {
        for values in [
            vec![Vec::new(), b"abc".to_vec(), Vec::new(), b"de".to_vec()],
            vec![b"abc".to_vec(), b"abc".to_vec(), b"abc".to_vec()],
            vec![Vec::new(), Vec::new(), Vec::new()],
        ] {
            let max_doc = values.len();
            let mut columns = BTreeMap::new();
            columns.insert(1, DocValuesColumn::Binary(values));
            roundtrip(&columns, max_doc);
        }
    }

    #[test]
    fn roundtrips_sorted_columns() {
        let values = vec![
            Some("delta".to_string()),
            None,
            Some("alpha".to_string()),
            Some("charlie".to_string()),
            Some("bravo".to_string()),
        ];
        let mut columns = BTreeMap::new();
        columns.insert(2, super::super::doc_values::sorted_column(values));
        roundtrip(&columns, 5);
    }

    #[test]
    fn roundtrips_a_sorted_column_with_a_large_dictionary() {
        // Enough terms to fill several LZ4 blocks (> 64) and reverse-index
        // blocks (> 1024) of the term dictionary.
        let values: Vec<Option<String>> = (0..3000)
            .map(|i| {
                if i % 11 == 0 {
                    None
                } else {
                    Some(format!("term-{:08}", i * 7 % 5000))
                }
            })
            .collect();
        let mut columns = BTreeMap::new();
        columns.insert(2, super::super::doc_values::sorted_column(values));
        roundtrip(&columns, 3000);
    }

    #[test]
    fn roundtrips_sorted_numeric_columns() {
        let values = vec![vec![1, 2, 3], vec![], vec![-5], vec![7, 7]];
        let mut columns = BTreeMap::new();
        columns.insert(4, DocValuesColumn::SortedNumeric(values));
        roundtrip(&columns, 4);
    }

    #[test]
    fn roundtrips_single_valued_sorted_set_columns() {
        let values = vec![
            vec!["a".to_string()],
            vec![],
            vec!["c".to_string()],
            vec!["b".to_string()],
        ];
        let mut columns = BTreeMap::new();
        columns.insert(5, super::super::doc_values::sorted_set_column(values));
        roundtrip(&columns, 4);
    }

    #[test]
    fn roundtrips_multi_valued_sorted_set_columns() {
        let values = vec![
            vec!["a".to_string(), "b".to_string()],
            vec![],
            vec!["c".to_string(), "a".to_string()],
            vec!["b".to_string()],
        ];
        let mut columns = BTreeMap::new();
        columns.insert(5, super::super::doc_values::sorted_set_column(values));
        roundtrip(&columns, 4);
    }

    #[test]
    fn roundtrips_every_column_type_at_once() {
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::Numeric(vec![Some(1), None, Some(9)]));
        columns.insert(
            1,
            DocValuesColumn::Binary(vec![b"x".to_vec(), Vec::new(), b"yz".to_vec()]),
        );
        columns.insert(
            2,
            super::super::doc_values::sorted_column(vec![
                Some("b".to_string()),
                None,
                Some("a".to_string()),
            ]),
        );
        columns.insert(
            3,
            DocValuesColumn::SortedNumeric(vec![vec![3, 1], vec![], vec![2]]),
        );
        columns.insert(
            4,
            super::super::doc_values::sorted_set_column(vec![
                vec!["z".to_string(), "y".to_string()],
                vec![],
                vec!["x".to_string()],
            ]),
        );
        roundtrip(&columns, 3);
    }
}
