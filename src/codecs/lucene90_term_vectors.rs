//! The Lucene90 term vectors format, `Lucene90TermVectorsFormat`.
//!
//! Term vectors are a per-document, per-field summary of the terms a document
//! contains, with their frequencies and positions — the document's own inverted
//! index. Lucene's default `Lucene104Codec` stores them with
//! `Lucene90TermVectorsFormat`, i.e. `Lucene90CompressingTermVectorsFormat`
//! with `CompressionMode.FAST`, a 4 kB chunk size and 128 documents per chunk.
//! This module writes and reads that exact byte layout (version `0`):
//!
//! ```text
//! .tvd --> IndexHeader, Chunk*, Footer
//! .tvx --> IndexHeader, docs DirectMonotonic, startPointers DirectMonotonic, Footer
//! .tvm --> IndexHeader, PackedIntsVersion, chunkSize, index table, counters, Footer
//! ```
//!
//! Documents are buffered and flushed in chunks. A chunk records its first
//! document, its document count, the number of fields each document has, the
//! distinct field numbers, the per-field flags (which of positions, offsets and
//! payloads are present), the number of terms, the term prefix/suffix lengths,
//! the frequencies and the positions. The term suffixes are concatenated and
//! compressed with LZ4 (`crate::util::lz4`), exactly as
//! `Lucene90CompressingTermVectorsWriter` does.
//!
//! ruscene only stores positions, never offsets or payloads, so the writer emits
//! the `POSITIONS` flag alone and the reader rejects the two flags it cannot
//! decode.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{ByteArrayDataOutput, DataInput, DataOutput};
use crate::util::block_packed::{BlockPackedReaderIterator, BlockPackedWriter};
use crate::util::lz4::{self, HashTable};
use crate::util::monotonic::{DirectMonotonicMeta, DirectMonotonicReader, DirectMonotonicWriter};
use crate::util::packed::{
    DirectReader, DirectWriter, PackedIntsReader, PackedIntsWriter, bits_required,
};

/// Codec name written into the data (`.tvd`) header (`formatName`).
pub const TERM_VECTORS_FORMAT_NAME: &str = "Lucene90TermVectorsData";

/// Codec name written into the metadata (`.tvm`) header (`INDEX_CODEC_NAME` +
/// `"Meta"`).
pub const TERM_VECTORS_META_CODEC: &str = "Lucene90TermVectorsIndexMeta";

/// Codec name written into the index (`.tvx`) header (`INDEX_CODEC_NAME` +
/// `"Idx"`).
pub const TERM_VECTORS_INDEX_CODEC: &str = "Lucene90TermVectorsIndexIdx";

/// On-disk version of the data and metadata files (`VERSION_CURRENT`).
pub const TERM_VECTORS_VERSION: i32 = 0;

/// On-disk version of the index file (`FieldsIndexWriter.VERSION_CURRENT`).
pub const TERM_VECTORS_INDEX_VERSION: i32 = 0;

/// The packed-ints encoding version (`PackedInts.VERSION_CURRENT`).
const PACKED_INTS_VERSION: i32 = 2;

/// The fields index records one entry per `2^10` chunks (`blockShift`).
const BLOCK_SHIFT: u32 = 10;

/// The number of term bytes buffered before a chunk is flushed (`1 << 12`).
const CHUNK_SIZE: usize = 1 << 12;

/// The maximum number of documents per chunk (`maxDocsPerChunk`).
const MAX_DOCS_PER_CHUNK: usize = 128;

/// The block size of the `BlockPackedWriter` streams (`PACKED_BLOCK_SIZE`).
const PACKED_BLOCK_SIZE: usize = 64;

/// Bits per term-vector flag in the `DirectWriter` streams.
///
/// `DirectWriter.bitsRequired(POSITIONS | OFFSETS | PAYLOADS)` rounds the three
/// needed bits up to a supported width, which is four.
const FLAGS_BITS: u32 = 4;

/// Flag bit: the field stores positions (`POSITIONS`).
const POSITIONS: i32 = 0x01;
/// Flag bit: the field stores offsets (`OFFSETS`).
const OFFSETS: i32 = 0x02;
/// Flag bit: the field stores payloads (`PAYLOADS`).
const PAYLOADS: i32 = 0x04;

/// One term in a document's term vector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermVectorTerm {
    /// The term text.
    pub term: String,
    /// How many times the term occurs in the document.
    pub freq: i32,
    /// The term's positions, ascending.
    pub positions: Vec<i32>,
}

/// A document's term vector for one field: its terms, sorted by term text.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TermVector {
    /// The document's terms, sorted by term text.
    pub terms: Vec<TermVectorTerm>,
}

impl TermVector {
    /// Whether the document has no terms in this field.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// The number of distinct terms in the vector.
    pub fn len(&self) -> usize {
        self.terms.len()
    }
}

/// The bytes of the three term vectors files, framed with a codec header.
///
/// Each vector contains the index header followed by the file body; the caller
/// appends the footer through [`super::codec_util::write_footer`].
pub struct TermVectorsFiles {
    /// The `.tvd` data file.
    pub tvd: Vec<u8>,
    /// The `.tvx` fields index file.
    pub tvx: Vec<u8>,
    /// The `.tvm` metadata file.
    pub tvm: Vec<u8>,
}

/// One field instance buffered for the current chunk.
struct PendingField {
    number: i32,
    flags: i32,
    prefix: Vec<i32>,
    suffix: Vec<i32>,
    freqs: Vec<i32>,
    positions: Vec<i32>,
}

/// One document buffered for the current chunk.
struct PendingDoc {
    num_fields: i32,
    fields: Vec<PendingField>,
}

/// Buffers documents into chunks and writes each chunk to `.tvd`.
struct ChunkWriter {
    tvd: ByteArrayDataOutput,
    hash_table: HashTable,
    term_suffixes: Vec<u8>,
    pending: Vec<PendingDoc>,
    num_docs_written: i64,
    num_chunks: i64,
    num_dirty_chunks: i64,
    num_dirty_docs: i64,
    chunk_docs: Vec<i64>,
    chunk_pointers: Vec<i64>,
}

impl ChunkWriter {
    /// Buffers one document's term vectors and flushes when the chunk is full.
    fn add_document(&mut self, fields: Vec<PendingField>) -> Result<()> {
        let num_fields = fields.len() as i32;
        self.pending.push(PendingDoc { num_fields, fields });
        if self.term_suffixes.len() >= CHUNK_SIZE || self.pending.len() >= MAX_DOCS_PER_CHUNK {
            self.flush(false)?;
        }
        Ok(())
    }

    /// Writes the buffered documents as one chunk.
    fn flush(&mut self, force: bool) -> Result<()> {
        let chunk_docs = self.pending.len();
        self.num_chunks += 1;
        if force {
            self.num_dirty_chunks += 1;
            self.num_dirty_docs += chunk_docs as i64;
        }
        self.chunk_docs.push(chunk_docs as i64);
        self.chunk_pointers.push(self.tvd.len() as i64);

        self.tvd.write_vint(self.num_docs_written as i32)?;
        self.tvd
            .write_vint(((chunk_docs as i32) << 1) | i32::from(force))?;

        let total_fields = self.flush_num_fields(chunk_docs)?;
        if total_fields > 0 {
            let field_nums = self.flush_field_nums()?;
            self.flush_fields(total_fields, &field_nums)?;
            self.flush_flags(total_fields, &field_nums)?;
            self.flush_num_terms(total_fields)?;
            self.flush_term_lengths()?;
            self.flush_term_freqs()?;
            self.flush_positions()?;

            // Terms and payloads are compressed with LZ4. The hash table is
            // reused across chunks, exactly as Lucene's compressor is.
            let suffixes = std::mem::take(&mut self.term_suffixes);
            lz4::compress_with_dictionary(
                &suffixes,
                0,
                0,
                suffixes.len(),
                &mut self.tvd,
                &mut self.hash_table,
            )?;
        } else {
            self.term_suffixes.clear();
        }

        self.num_docs_written += chunk_docs as i64;
        self.pending.clear();
        Ok(())
    }

    /// Writes the per-document field counts, returning their total.
    fn flush_num_fields(&mut self, chunk_docs: usize) -> Result<i32> {
        if chunk_docs == 1 {
            let num_fields = self.pending[0].num_fields;
            self.tvd.write_vint(num_fields)?;
            Ok(num_fields)
        } else {
            let mut writer = BlockPackedWriter::new(PACKED_BLOCK_SIZE)?;
            let mut total = 0;
            for doc in &self.pending {
                writer.add(doc.num_fields as i64)?;
                total += doc.num_fields;
            }
            self.tvd.write_bytes(&writer.finish()?)?;
            Ok(total)
        }
    }

    /// Writes the sorted distinct field numbers, returning them.
    fn flush_field_nums(&mut self) -> Result<Vec<i32>> {
        let mut field_nums: Vec<i32> = Vec::new();
        for doc in &self.pending {
            for field in &doc.fields {
                if !field_nums.contains(&field.number) {
                    field_nums.push(field.number);
                }
            }
        }
        field_nums.sort_unstable();

        let distinct = field_nums.len();
        let last = *field_nums.last().expect("a field number") as u64;
        let bits_per_field_num = bits_required(last).max(1) as i32;
        let token = ((distinct as i32 - 1).min(0x07) << 5) as u8 | bits_per_field_num as u8;
        self.tvd.write_byte(token)?;
        if distinct > 0x07 {
            self.tvd.write_vint(distinct as i32 - 1 - 0x07)?;
        }
        let mut writer = PackedIntsWriter::new(bits_per_field_num as u32);
        for &number in &field_nums {
            writer.add(number as u64);
        }
        self.tvd.write_bytes(&writer.into_bytes())?;
        Ok(field_nums)
    }

    /// Writes each field instance's index into the distinct field numbers.
    fn flush_fields(&mut self, total_fields: i32, field_nums: &[i32]) -> Result<()> {
        let bits = DirectWriter::bits_required((field_nums.len() - 1) as u64);
        let mut writer = DirectWriter::new(total_fields as u64, bits)?;
        for doc in &self.pending {
            for field in &doc.fields {
                let index = field_nums
                    .binary_search(&field.number)
                    .expect("field number is in the distinct list");
                writer.add(index as u64)?;
            }
        }
        let bytes = writer.finish()?;
        self.tvd.write_vlong(bytes.len() as i64)?;
        self.tvd.write_bytes(&bytes)?;
        Ok(())
    }

    /// Writes the per-field or per-field-instance flags.
    fn flush_flags(&mut self, total_fields: i32, field_nums: &[i32]) -> Result<()> {
        let mut field_flags = vec![-1i32; field_nums.len()];
        let mut non_changing = true;
        'outer: for doc in &self.pending {
            for field in &doc.fields {
                let index = field_nums
                    .binary_search(&field.number)
                    .expect("field number is in the distinct list");
                if field_flags[index] == -1 {
                    field_flags[index] = field.flags;
                } else if field_flags[index] != field.flags {
                    non_changing = false;
                    break 'outer;
                }
            }
        }

        if non_changing {
            self.tvd.write_vint(0)?;
            let mut writer = DirectWriter::new(field_flags.len() as u64, FLAGS_BITS)?;
            for &flags in &field_flags {
                writer.add(flags as u64)?;
            }
            let bytes = writer.finish()?;
            self.tvd.write_vint(bytes.len() as i32)?;
            self.tvd.write_bytes(&bytes)?;
        } else {
            self.tvd.write_vint(1)?;
            let mut writer = DirectWriter::new(total_fields as u64, FLAGS_BITS)?;
            for doc in &self.pending {
                for field in &doc.fields {
                    writer.add(field.flags as u64)?;
                }
            }
            let bytes = writer.finish()?;
            self.tvd.write_vint(bytes.len() as i32)?;
            self.tvd.write_bytes(&bytes)?;
        }
        Ok(())
    }

    /// Writes the number of terms per field instance.
    fn flush_num_terms(&mut self, total_fields: i32) -> Result<()> {
        let mut max = 0;
        for doc in &self.pending {
            for field in &doc.fields {
                max |= field.prefix.len() as i32;
            }
        }
        let bits = DirectWriter::bits_required(max as u64);
        self.tvd.write_vint(bits as i32)?;
        let mut writer = DirectWriter::new(total_fields as u64, bits)?;
        for doc in &self.pending {
            for field in &doc.fields {
                writer.add(field.prefix.len() as u64)?;
            }
        }
        let bytes = writer.finish()?;
        self.tvd.write_vint(bytes.len() as i32)?;
        self.tvd.write_bytes(&bytes)?;
        Ok(())
    }

    /// Writes the term prefix and suffix lengths.
    fn flush_term_lengths(&mut self) -> Result<()> {
        let mut writer = BlockPackedWriter::new(PACKED_BLOCK_SIZE)?;
        for doc in &self.pending {
            for field in &doc.fields {
                for &prefix in &field.prefix {
                    writer.add(prefix as i64)?;
                }
            }
        }
        self.tvd.write_bytes(&writer.finish()?)?;

        let mut writer = BlockPackedWriter::new(PACKED_BLOCK_SIZE)?;
        for doc in &self.pending {
            for field in &doc.fields {
                for &suffix in &field.suffix {
                    writer.add(suffix as i64)?;
                }
            }
        }
        self.tvd.write_bytes(&writer.finish()?)?;
        Ok(())
    }

    /// Writes each term's frequency minus one.
    fn flush_term_freqs(&mut self) -> Result<()> {
        let mut writer = BlockPackedWriter::new(PACKED_BLOCK_SIZE)?;
        for doc in &self.pending {
            for field in &doc.fields {
                for &freq in &field.freqs {
                    writer.add(freq as i64 - 1)?;
                }
            }
        }
        self.tvd.write_bytes(&writer.finish()?)?;
        Ok(())
    }

    /// Writes the position deltas of every term that has positions.
    fn flush_positions(&mut self) -> Result<()> {
        let mut writer = BlockPackedWriter::new(PACKED_BLOCK_SIZE)?;
        for doc in &self.pending {
            for field in &doc.fields {
                if field.flags & POSITIONS != 0 {
                    for &delta in &field.positions {
                        writer.add(delta as i64)?;
                    }
                }
            }
        }
        self.tvd.write_bytes(&writer.finish()?)?;
        Ok(())
    }
}

/// The length of the common prefix of two byte slices (`bytesDifference`).
fn common_prefix(left: &[u8], right: &[u8]) -> usize {
    let len = left.len().min(right.len());
    let mut i = 0;
    while i < len && left[i] == right[i] {
        i += 1;
    }
    i
}

/// Writes `vectors` as Lucene's `.tvd` / `.tvx` / `.tvm` trio.
///
/// `vectors` maps a field number to one [`TermVector`] per document (padded to
/// the segment's document count). Whether a field carries positions is inferred
/// from its vectors; ruscene stores no offsets or payloads.
///
/// # Errors
///
/// Propagates IO failures from the in-memory writers.
pub fn write_all(id: &[u8], vectors: &BTreeMap<i32, Vec<TermVector>>) -> Result<TermVectorsFiles> {
    let positions_enabled: BTreeMap<i32, bool> = vectors
        .iter()
        .map(|(&number, docs)| {
            let enabled = docs
                .iter()
                .any(|vector| vector.terms.iter().any(|term| !term.positions.is_empty()));
            (number, enabled)
        })
        .collect();
    let num_docs = vectors.values().map(Vec::len).max().unwrap_or(0) as i64;

    let mut tvd = ByteArrayDataOutput::new();
    let mut tvx = ByteArrayDataOutput::new();
    let mut tvm = ByteArrayDataOutput::new();
    super::codec_util::write_index_header(
        &mut tvd,
        TERM_VECTORS_FORMAT_NAME,
        TERM_VECTORS_VERSION,
        id,
        "",
    )?;
    super::codec_util::write_index_header(
        &mut tvx,
        TERM_VECTORS_INDEX_CODEC,
        TERM_VECTORS_INDEX_VERSION,
        id,
        "",
    )?;
    super::codec_util::write_index_header(
        &mut tvm,
        TERM_VECTORS_META_CODEC,
        TERM_VECTORS_VERSION,
        id,
        "",
    )?;
    tvm.write_vint(PACKED_INTS_VERSION)?;
    tvm.write_vint(CHUNK_SIZE as i32)?;

    let mut writer = ChunkWriter {
        tvd,
        hash_table: HashTable::new(),
        term_suffixes: Vec::new(),
        pending: Vec::new(),
        num_docs_written: 0,
        num_chunks: 0,
        num_dirty_chunks: 0,
        num_dirty_docs: 0,
        chunk_docs: Vec::new(),
        chunk_pointers: Vec::new(),
    };

    for doc in 0..num_docs as usize {
        let mut fields = Vec::new();
        for (&number, docs) in vectors {
            let Some(vector) = docs.get(doc) else {
                continue;
            };
            if vector.terms.is_empty() {
                continue;
            }
            let flags = if positions_enabled[&number] {
                POSITIONS
            } else {
                0
            };
            let mut prefix = Vec::with_capacity(vector.terms.len());
            let mut suffix = Vec::with_capacity(vector.terms.len());
            let mut freqs = Vec::with_capacity(vector.terms.len());
            let mut positions = Vec::new();
            let mut previous: &[u8] = &[];
            for term in &vector.terms {
                let bytes = term.term.as_bytes();
                let common = common_prefix(previous, bytes);
                prefix.push(common as i32);
                suffix.push((bytes.len() - common) as i32);
                writer.term_suffixes.extend_from_slice(&bytes[common..]);
                freqs.push(term.freq);
                if flags & POSITIONS != 0 {
                    let mut previous_position = 0;
                    for &position in &term.positions {
                        positions.push(position - previous_position);
                        previous_position = position;
                    }
                }
                previous = bytes;
            }
            fields.push(PendingField {
                number,
                flags,
                prefix,
                suffix,
                freqs,
                positions,
            });
        }
        writer.add_document(fields)?;
    }
    if !writer.pending.is_empty() {
        writer.flush(true)?;
    }

    // The fields index: two monotonic sequences over the `chunks + 1` markers.
    let chunk_count = writer.num_chunks + 1;
    let max_pointer = writer.tvd.len() as i64;
    let mut docs = DirectMonotonicWriter::new(chunk_count as u64, BLOCK_SHIFT)?;
    let mut doc = 0i64;
    docs.add(0)?;
    for &count in &writer.chunk_docs {
        doc += count;
        docs.add(doc)?;
    }
    let mut file_pointers = DirectMonotonicWriter::new(chunk_count as u64, BLOCK_SHIFT)?;
    for &pointer in &writer.chunk_pointers {
        file_pointers.add(pointer)?;
    }
    file_pointers.add(max_pointer)?;

    tvm.write_int(num_docs as i32)?;
    tvm.write_int(BLOCK_SHIFT as i32)?;
    tvm.write_int(chunk_count as i32)?;
    tvm.write_long(tvx.len() as i64)?;
    let (docs_meta, docs_data) = docs.finish()?;
    tvm.write_bytes(&docs_meta)?;
    tvx.write_bytes(&docs_data)?;
    tvm.write_long(tvx.len() as i64)?;
    let (pointers_meta, pointers_data) = file_pointers.finish()?;
    tvm.write_bytes(&pointers_meta)?;
    tvx.write_bytes(&pointers_data)?;
    tvm.write_long(tvx.len() as i64)?;
    tvm.write_long(max_pointer)?;
    tvm.write_vlong(writer.num_chunks)?;
    tvm.write_vlong(writer.num_dirty_chunks)?;
    tvm.write_vlong(writer.num_dirty_docs)?;

    Ok(TermVectorsFiles {
        tvd: writer.tvd.into_bytes(),
        tvx: tvx.into_bytes(),
        tvm: tvm.into_bytes(),
    })
}

/// A cursor over a byte slice, implementing [`DataInput`].
struct SliceReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SliceReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        SliceReader { data, pos: 0 }
    }

    /// Borrows `count` bytes, advancing the cursor.
    fn read_slice(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self.pos + count;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| Error::corrupt("term vectors ended early"))?;
        self.pos = end;
        Ok(slice)
    }
}

impl DataInput for SliceReader<'_> {
    fn read_byte(&mut self) -> Result<u8> {
        let byte = *self
            .data
            .get(self.pos)
            .ok_or_else(|| Error::corrupt("term vectors ended early"))?;
        self.pos += 1;
        Ok(byte)
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()> {
        buf.copy_from_slice(self.read_slice(buf.len())?);
        Ok(())
    }
}

/// The number of monotonic metadata blocks for `num_values` values.
fn num_blocks(num_values: u64, block_shift: u32) -> usize {
    if num_values == 0 {
        0
    } else {
        (((num_values - 1) >> block_shift) + 1) as usize
    }
}

/// Reads one `BlockPackedWriter` stream of `count` values, advancing `cursor`.
fn read_block_packed(cursor: &mut SliceReader, count: usize) -> Result<Vec<i64>> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut reader = BlockPackedReaderIterator::new(
        &cursor.data[cursor.pos..],
        PACKED_BLOCK_SIZE,
        count as u64,
    )?;
    let mut values = Vec::with_capacity(count);
    while let Some(value) = reader.next_value()? {
        values.push(value);
    }
    cursor.pos += reader.position();
    Ok(values)
}

/// Reads a length-prefixed `DirectWriter` array of `count` values.
fn read_direct(cursor: &mut SliceReader, bits: u32, count: usize) -> Result<Vec<u64>> {
    let length = cursor.read_vint()? as usize;
    let data = cursor.read_slice(length)?;
    let reader = DirectReader::new(data, bits)?;
    Ok((0..count).map(|i| reader.get(i as u64)).collect())
}

/// Reads the term vectors written by [`write_all`].
///
/// The `.tvd` chunk pointers and `.tvx` offsets are absolute file pointers, so
/// the arguments are the whole files (headers included); only the `.tvm` index
/// header is skipped. The result maps a field number to one vector per
/// document, padded to the segment's document count.
///
/// # Errors
///
/// Returns [`Error::corrupt`] if the metadata or a chunk is malformed, and
/// [`Error::illegal_argument`] if a field stores offsets or payloads, which this
/// port does not decode.
pub fn read(tvd: &[u8], tvx: &[u8], tvm: &[u8]) -> Result<BTreeMap<i32, Vec<TermVector>>> {
    let header = super::codec_util::index_header_length(TERM_VECTORS_META_CODEC, "") as usize;
    let mut meta = SliceReader::new(tvm.get(header..).unwrap_or(&[]));
    let _packed_ints_version = meta.read_vint()?;
    let _chunk_size = meta.read_vint()?;
    let num_docs = meta.read_int()?;
    let block_shift = meta.read_int()? as u32;
    let chunk_count = meta.read_int()? as u64;
    if num_docs < 0 || chunk_count == 0 {
        return Err(Error::corrupt("invalid term vectors metadata"));
    }

    let _off1 = meta.read_long()?;
    let meta_len = num_blocks(chunk_count, block_shift) * 21;
    if header + meta.pos + meta_len > tvm.len() {
        return Err(Error::corrupt("truncated term vectors metadata"));
    }
    meta.pos += meta_len;
    let off2 = meta.read_long()? as usize;
    let pointers_meta = tvm
        .get(header + meta.pos..header + meta.pos + meta_len)
        .ok_or_else(|| Error::corrupt("truncated term vectors metadata"))?;
    meta.pos += meta_len;
    let off3 = meta.read_long()? as usize;
    let _max_pointer = meta.read_long()?;
    let num_chunks = meta.read_vlong()?;

    let pointers_meta = DirectMonotonicMeta::load(pointers_meta, chunk_count, block_shift)?;
    let pointers = DirectMonotonicReader::new(
        pointers_meta,
        tvx.get(off2..off3)
            .ok_or_else(|| Error::corrupt("term vectors index out of range"))?,
    )?;

    let mut vectors: BTreeMap<i32, Vec<TermVector>> = BTreeMap::new();
    for chunk in 0..num_chunks as u64 {
        let start = pointers.get(chunk) as usize;
        let end = pointers.get(chunk + 1) as usize;
        let bytes = tvd
            .get(start..end)
            .ok_or_else(|| Error::corrupt("term vectors chunk out of range"))?;
        decode_chunk(bytes, num_docs as usize, &mut vectors)?;
    }

    Ok(vectors)
}

/// Decodes one chunk, appending each field instance's terms to `vectors`.
fn decode_chunk(
    chunk: &[u8],
    num_docs: usize,
    vectors: &mut BTreeMap<i32, Vec<TermVector>>,
) -> Result<()> {
    let mut cursor = SliceReader::new(chunk);
    let doc_base = cursor.read_vint()? as usize;
    let chunk_docs = (cursor.read_vint()? >> 1) as usize;

    let num_fields: Vec<i32> = if chunk_docs == 1 {
        vec![cursor.read_vint()?]
    } else {
        read_block_packed(&mut cursor, chunk_docs)?
            .into_iter()
            .map(|value| value as i32)
            .collect()
    };
    let total_fields: usize = num_fields.iter().map(|&count| count as usize).sum();
    if total_fields == 0 {
        return Ok(());
    }

    // The distinct field numbers.
    let token = cursor.read_byte()? as i32;
    let bits_per_field_num = (token & 0x1F) as u32;
    let mut total_distinct = token >> 5;
    if total_distinct == 0x07 {
        total_distinct += cursor.read_vint()?;
    }
    total_distinct += 1;
    let field_nums: Vec<i32> = {
        let byte_count = (total_distinct as usize * bits_per_field_num as usize).div_ceil(8);
        let data = cursor.read_slice(byte_count)?;
        (0..total_distinct as usize)
            .map(|i| {
                PackedIntsReader::new(data, bits_per_field_num, total_distinct as usize).get(i)
                    as i32
            })
            .collect()
    };

    // Field number offsets and flags, one entry per field instance.
    let bits_per_off = DirectWriter::bits_required((field_nums.len() - 1) as u64);
    let offsets = read_direct(&mut cursor, bits_per_off, total_fields)?;
    let flags: Vec<i32> = match cursor.read_vint()? {
        0 => {
            let field_flags = read_direct(&mut cursor, FLAGS_BITS, field_nums.len())?;
            offsets
                .iter()
                .map(|&offset| field_flags[offset as usize] as i32)
                .collect()
        }
        1 => read_direct(&mut cursor, FLAGS_BITS, total_fields)?
            .into_iter()
            .map(|value| value as i32)
            .collect(),
        _ => return Err(Error::corrupt("invalid term vectors flags encoding")),
    };
    if flags.iter().any(|flag| flag & (OFFSETS | PAYLOADS) != 0) {
        return Err(Error::illegal_argument(
            "term vectors with offsets or payloads are not supported",
        ));
    }

    // Term counts, lengths and frequencies.
    let bits_per_term_count = cursor.read_vint()? as u32;
    let num_terms: Vec<i32> = read_direct(&mut cursor, bits_per_term_count, total_fields)?
        .into_iter()
        .map(|value| value as i32)
        .collect();
    let total_terms: usize = num_terms.iter().map(|&count| count as usize).sum();
    let prefix = read_block_packed(&mut cursor, total_terms)?;
    let suffix = read_block_packed(&mut cursor, total_terms)?;
    let freqs: Vec<i32> = read_block_packed(&mut cursor, total_terms)?
        .into_iter()
        .map(|value| value as i32 + 1)
        .collect();

    // Positions of every term that has them.
    let total_positions: usize = flags
        .iter()
        .zip(&num_terms)
        .enumerate()
        .map(|(field, (&flag, &count))| {
            if flag & POSITIONS == 0 {
                0
            } else {
                let start: usize = num_terms[..field].iter().map(|&c| c as usize).sum();
                (start..start + count as usize)
                    .map(|term| freqs[term] as usize)
                    .sum()
            }
        })
        .sum();
    let positions = read_block_packed(&mut cursor, total_positions)?;

    // The compressed term suffixes.
    let total_len: usize = suffix.iter().map(|&len| len as usize).sum();
    let mut term_bytes = vec![0u8; total_len];
    lz4::decompress(&mut cursor, total_len, &mut term_bytes, 0)?;

    // Which chunk document each field instance belongs to.
    let mut field_docs = Vec::with_capacity(total_fields);
    for (doc, &count) in num_fields.iter().enumerate() {
        for _ in 0..count {
            field_docs.push(doc);
        }
    }

    let mut term_index = 0;
    let mut position_index = 0;
    let mut byte_index = 0;
    for field in 0..total_fields {
        let number = field_nums[offsets[field] as usize];
        let count = num_terms[field] as usize;
        let mut previous: Vec<u8> = Vec::new();
        let mut terms = Vec::with_capacity(count);
        for _ in 0..count {
            let common = prefix[term_index] as usize;
            let suffix_len = suffix[term_index] as usize;
            let freq = freqs[term_index];
            let mut term = previous
                .get(..common)
                .ok_or_else(|| Error::corrupt("term prefix out of range"))?
                .to_vec();
            term.extend_from_slice(
                term_bytes
                    .get(byte_index..byte_index + suffix_len)
                    .ok_or_else(|| Error::corrupt("term suffix out of range"))?,
            );
            byte_index += suffix_len;

            let mut term_positions = Vec::new();
            if flags[field] & POSITIONS != 0 {
                let mut previous_position = 0;
                for _ in 0..freq {
                    previous_position += positions[position_index] as i32;
                    position_index += 1;
                    term_positions.push(previous_position);
                }
            }
            terms.push(TermVectorTerm {
                term: String::from_utf8_lossy(&term).into_owned(),
                freq,
                positions: term_positions,
            });
            previous = term;
            term_index += 1;
        }

        let entry = vectors
            .entry(number)
            .or_insert_with(|| vec![TermVector::default(); num_docs]);
        entry[doc_base + field_docs[field]] = TermVector { terms };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::store::ByteArrayDataInput;
    use crate::util::constants::ID_LENGTH;

    use super::*;

    fn roundtrip(vectors: &BTreeMap<i32, Vec<TermVector>>) {
        let id = [7u8; ID_LENGTH];
        let files = write_all(&id, vectors).unwrap();
        let read_back = read(&files.tvd, &files.tvx, &files.tvm).unwrap();
        assert_eq!(&read_back, vectors);
    }

    #[test]
    fn single_document_round_trips() {
        let mut vectors = BTreeMap::new();
        vectors.insert(
            0,
            vec![TermVector {
                terms: vec![
                    TermVectorTerm {
                        term: "fox".to_string(),
                        freq: 2,
                        positions: vec![2, 3],
                    },
                    TermVectorTerm {
                        term: "quick".to_string(),
                        freq: 1,
                        positions: vec![1],
                    },
                ],
            }],
        );
        roundtrip(&vectors);
    }

    #[test]
    fn empty_vectors_round_trip() {
        roundtrip(&BTreeMap::new());

        // A field whose vectors are all empty is never written (Lucene writes no
        // term vector for a document with no terms), so it reads back empty too.
        let mut vectors = BTreeMap::new();
        vectors.insert(0, vec![TermVector::default(), TermVector::default()]);
        let id = [7u8; ID_LENGTH];
        let files = write_all(&id, &vectors).unwrap();
        assert!(read(&files.tvd, &files.tvx, &files.tvm).unwrap().is_empty());
    }

    #[test]
    fn documents_without_terms_are_padded() {
        let vector = TermVector {
            terms: vec![TermVectorTerm {
                term: "hello".to_string(),
                freq: 1,
                positions: vec![0],
            }],
        };
        let mut vectors = BTreeMap::new();
        vectors.insert(
            0,
            vec![TermVector::default(), vector, TermVector::default()],
        );
        roundtrip(&vectors);
    }

    #[test]
    fn many_documents_span_multiple_chunks() {
        // `maxDocsPerChunk` is 128, so 300 documents form three chunks.
        let docs: Vec<TermVector> = (0..300)
            .map(|i| TermVector {
                terms: vec![
                    TermVectorTerm {
                        term: format!("doc{i}"),
                        freq: 1,
                        positions: vec![0],
                    },
                    TermVectorTerm {
                        term: "shared".to_string(),
                        freq: 3,
                        positions: vec![1, 4, 9],
                    },
                ],
            })
            .collect();
        let mut vectors = BTreeMap::new();
        vectors.insert(0, docs);
        roundtrip(&vectors);
    }

    #[test]
    fn many_terms_span_the_chunk_size() {
        // Enough distinct term bytes to trip the 4 kB flush threshold.
        let terms: Vec<TermVectorTerm> = (0..2000)
            .map(|i| TermVectorTerm {
                term: format!("term{i:08}"),
                freq: 1,
                positions: vec![i],
            })
            .collect();
        let mut vectors = BTreeMap::new();
        vectors.insert(0, vec![TermVector { terms }]);
        roundtrip(&vectors);
    }

    #[test]
    fn several_fields_round_trip() {
        let body = TermVector {
            terms: vec![TermVectorTerm {
                term: "alpha".to_string(),
                freq: 1,
                positions: vec![0],
            }],
        };
        let title = TermVector {
            terms: vec![TermVectorTerm {
                term: "beta".to_string(),
                freq: 2,
                positions: vec![0, 2],
            }],
        };
        let mut vectors = BTreeMap::new();
        vectors.insert(0, vec![body.clone(), title.clone()]);
        vectors.insert(3, vec![TermVector::default(), title]);
        roundtrip(&vectors);
    }

    #[test]
    fn the_header_is_written_first() {
        let files = write_all(&[1u8; ID_LENGTH], &BTreeMap::new()).unwrap();
        let mut tvd = ByteArrayDataInput::new(files.tvd);
        let header = crate::codecs::read_index_header(&mut tvd).unwrap();
        let end = 5 + TERM_VECTORS_FORMAT_NAME.len();
        assert_eq!(&header[5..end], TERM_VECTORS_FORMAT_NAME.as_bytes());
    }
}

// MODULE_END
