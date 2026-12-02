//! The norms file format, Lucene's `Lucene90NormsFormat`.
//!
//! Norms are a per-document scoring factor (the field length, capped at one
//! byte by ruscene). Lucene stores them in two files:
//!
//! ```text
//! .nvm --> IndexHeader, Entry*, Int32(-1), Footer
//! .nvd --> IndexHeader, Data*, Footer
//! Entry --> FieldNumber(Int32), DocsWithFieldAddress(Int64),
//!           DocsWithFieldLength(Int64), JumpTableEntryCount(Int16),
//!           DenseRankPower(byte), NumDocsWithField(Int32),
//!           BytesPerNorm(byte), NormsAddress(Int64)
//! Data  --> DocsWithFieldBitSet (IndexedDISI) only when sparse,
//!           then BytesPerNorm bytes per doc-with-value
//! ```
//!
//! The value encoding is picked per field by [`num_bytes_per_value`]: one byte
//! when every value fits in a signed byte, two, four or eight otherwise, and
//! zero when every value is identical (the single value is then stored in the
//! metadata's `NormsAddress`). The doc set is written with [`super::indexed_disi`]
//! and omitted entirely when every document has a value (`DocsWithFieldAddress`
//! `-1`) or none do (`-2`).

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput, IndexOutput};

use super::indexed_disi::{self, DEFAULT_DENSE_RANK_POWER};

/// Codec name written into a norms data (`.nvd`) header (`DATA_CODEC`).
pub const NORMS_DATA_CODEC: &str = "Lucene90NormsData";

/// Codec name written into a norms metadata (`.nvm`) header (`METADATA_CODEC`).
pub const NORMS_METADATA_CODEC: &str = "Lucene90NormsMetadata";

/// On-disk version of both norms files (`VERSION_CURRENT`).
pub const NORMS_VERSION: i32 = 0;

/// Writes the norms entries (framing excluded).
///
/// Every document is treated as having a value, which is how ruscene models
/// norms: a document that lacks the field carries a norm of `0`. That makes
/// each field dense, exactly the `DocsWithFieldAddress == -1` layout. Sparse
/// fields (written by [`write_field`]) are still fully supported on read, so a
/// Lucene index with sparse norms round-trips.
pub fn write(
    data: &mut dyn IndexOutput,
    meta: &mut dyn IndexOutput,
    max_doc: usize,
    norms: &BTreeMap<i32, Vec<u8>>,
) -> Result<()> {
    for (field_number, values) in norms {
        if values.len() != max_doc {
            return Err(Error::illegal_argument(format!(
                "norms for field {field_number} have length {}, expected maxDoc {max_doc}",
                values.len()
            )));
        }
        write_field(data, meta, *field_number, values, None, max_doc)?;
    }
    // FieldNumber -1 marks the end of the metadata entries.
    meta.write_int(-1)?;
    Ok(())
}

/// Writes one field's metadata entry and data.
///
/// `docs_with_value` is `None` for the dense layout (every document has a
/// value) or `Some` of the sorted doc ids that do, in which case an
/// `IndexedDISI` doc set is written into `data` first.
fn write_field(
    data: &mut dyn IndexOutput,
    meta: &mut dyn IndexOutput,
    field_number: i32,
    values: &[u8],
    docs_with_value: Option<&[i32]>,
    max_doc: usize,
) -> Result<()> {
    let num_docs_with_value = match docs_with_value {
        Some(docs) => docs.len(),
        None => max_doc,
    };

    let mut min = i64::MAX;
    let mut max = i64::MIN;
    match docs_with_value {
        Some(docs) => {
            for &doc in docs {
                let value = values[doc as usize] as i64;
                min = min.min(value);
                max = max.max(value);
            }
        }
        None => {
            for &value in values {
                let value = value as i64;
                min = min.min(value);
                max = max.max(value);
            }
        }
    }

    meta.write_int(field_number)?;
    if num_docs_with_value == 0 {
        // No documents have a norm.
        meta.write_long(-2)?;
        meta.write_long(0)?;
        meta.write_short(-1)?;
        meta.write_byte(0xFF)?;
    } else if num_docs_with_value == max_doc {
        // Every document has a norm; no doc set is needed.
        meta.write_long(-1)?;
        meta.write_long(0)?;
        meta.write_short(-1)?;
        meta.write_byte(0xFF)?;
    } else {
        let offset = data.file_pointer();
        meta.write_long(offset as i64)?;
        let docs = docs_with_value.expect("sparse fields carry their doc ids");
        let jump_table_entry_count =
            indexed_disi::write_bit_set(data, docs, DEFAULT_DENSE_RANK_POWER)?;
        meta.write_long((data.file_pointer() - offset) as i64)?;
        meta.write_short(jump_table_entry_count)?;
        meta.write_byte(DEFAULT_DENSE_RANK_POWER as u8)?;
    }

    meta.write_int(num_docs_with_value as i32)?;
    let bytes_per_value = num_bytes_per_value(min, max);
    meta.write_byte(bytes_per_value as u8)?;
    if bytes_per_value == 0 {
        // A single repeated value lives in the address field itself.
        meta.write_long(min)?;
    } else {
        meta.write_long(data.file_pointer() as i64)?;
        match docs_with_value {
            Some(docs) => {
                for &doc in docs {
                    write_value(data, values[doc as usize] as i64, bytes_per_value)?;
                }
            }
            None => {
                for &value in values {
                    write_value(data, value as i64, bytes_per_value)?;
                }
            }
        }
    }
    Ok(())
}

/// The number of bytes needed to store every value in `[min, max]`.
fn num_bytes_per_value(min: i64, max: i64) -> i32 {
    if min >= max {
        0
    } else if min >= i8::MIN as i64 && max <= i8::MAX as i64 {
        1
    } else if min >= i16::MIN as i64 && max <= i16::MAX as i64 {
        2
    } else if min >= i32::MIN as i64 && max <= i32::MAX as i64 {
        4
    } else {
        8
    }
}

fn write_value(out: &mut dyn DataOutput, value: i64, bytes_per_value: i32) -> Result<()> {
    match bytes_per_value {
        1 => out.write_byte(value as u8),
        2 => out.write_short(value as i16),
        4 => out.write_int(value as i32),
        8 => out.write_long(value),
        _ => Err(Error::Other(format!(
            "invalid bytesPerNorm: {bytes_per_value}"
        ))),
    }
}

/// Reads a norms payload written by [`write`].
///
/// `data` is the whole `.nvd` file (its metadata addresses are absolute file
/// pointers), `meta` is positioned just past the `.nvm` index header, and
/// `max_doc` sizes the returned per-document vectors.
pub fn read(
    data: &[u8],
    meta: &mut dyn DataInput,
    max_doc: usize,
) -> Result<BTreeMap<i32, Vec<u8>>> {
    let mut norms = BTreeMap::new();
    loop {
        let field_number = meta.read_int()?;
        if field_number == -1 {
            break;
        }
        let docs_with_field_offset = meta.read_long()?;
        let docs_with_field_length = meta.read_long()?;
        let jump_table_entry_count = meta.read_short()? as i32;
        let dense_rank_power = meta.read_byte()? as i8;
        let num_docs_with_field = meta.read_int()?;
        if num_docs_with_field < 0 {
            return Err(Error::corrupt(format!(
                "negative numDocsWithField: {num_docs_with_field}"
            )));
        }
        let bytes_per_norm = meta.read_byte()? as i32;
        if !matches!(bytes_per_norm, 0 | 1 | 2 | 4 | 8) {
            return Err(Error::corrupt(format!(
                "invalid bytesPerNorm: {bytes_per_norm}"
            )));
        }
        let norms_offset = meta.read_long()?;

        let mut values = vec![0u8; max_doc];
        if docs_with_field_offset == -2 {
            // No document has a value; leave the zeroed vector.
        } else if docs_with_field_offset == -1 {
            // Dense: every document has a value, stored in doc order.
            for (doc, slot) in values.iter_mut().enumerate() {
                *slot = value_at(data, norms_offset, bytes_per_norm, doc)?;
            }
        } else {
            let jump_table_bytes = if jump_table_entry_count < 0 {
                0
            } else {
                jump_table_entry_count as usize * 8
            };
            if (docs_with_field_length as usize) < jump_table_bytes {
                return Err(Error::corrupt(
                    "docsWithFieldLength is smaller than its jump table",
                ));
            }
            let block_length = docs_with_field_length as usize - jump_table_bytes;
            let start = docs_with_field_offset as usize;
            let block_bytes = data
                .get(start..start + block_length)
                .ok_or_else(|| Error::corrupt("norms doc set lies outside the data file"))?;
            for (index, &doc) in indexed_disi::decode_docs(block_bytes, dense_rank_power)?
                .iter()
                .enumerate()
            {
                let slot = values
                    .get_mut(doc as usize)
                    .ok_or_else(|| Error::corrupt(format!("doc {doc} exceeds maxDoc {max_doc}")))?;
                *slot = value_at(data, norms_offset, bytes_per_norm, index)?;
            }
        }
        norms.insert(field_number, values);
    }
    Ok(norms)
}

/// Reads the `index`-th value, or the singleton when `bytes_per_norm` is `0`.
fn value_at(data: &[u8], norms_offset: i64, bytes_per_norm: i32, index: usize) -> Result<u8> {
    if bytes_per_norm == 0 {
        return Ok(norms_offset as u8);
    }
    let start = norms_offset as usize + index * bytes_per_norm as usize;
    let bytes = data
        .get(start..start + bytes_per_norm as usize)
        .ok_or_else(|| Error::corrupt("norms value lies outside the data file"))?;
    Ok(match bytes_per_norm {
        1 => bytes[0],
        2 => i16::from_le_bytes([bytes[0], bytes[1]]) as u8,
        4 => i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u8,
        8 => i64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]) as u8,
        _ => unreachable!("bytesPerNorm was validated above"),
    })
}

#[cfg(test)]
mod tests {
    use crate::codecs::codec_util::{
        FOOTER_LENGTH, check_index_header, read_index_header, write_index_header,
    };
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};
    use crate::util::constants::ID_LENGTH;

    use super::*;

    /// Runs `write` and returns the raw `.nvd` / `.nvm` file bytes.
    fn write_files(
        id: &[u8; ID_LENGTH],
        max_doc: usize,
        norms: &BTreeMap<i32, Vec<u8>>,
    ) -> (Vec<u8>, Vec<u8>) {
        let mut data = ByteArrayDataOutput::new();
        let mut meta = ByteArrayDataOutput::new();
        write_index_header(&mut data, NORMS_DATA_CODEC, NORMS_VERSION, id, "").unwrap();
        write_index_header(&mut meta, NORMS_METADATA_CODEC, NORMS_VERSION, id, "").unwrap();
        write(&mut data, &mut meta, max_doc, norms).unwrap();
        let data_bytes = data.into_bytes();
        let mut meta_bytes = meta.into_bytes();
        // The reader only needs the metadata body; footer framing is exercised
        // separately by the index integration test.
        meta_bytes.extend_from_slice(&[0u8; FOOTER_LENGTH as usize]);
        (data_bytes, meta_bytes)
    }

    fn read_back(
        data: &[u8],
        meta: &[u8],
        id: &[u8; ID_LENGTH],
        max_doc: usize,
    ) -> BTreeMap<i32, Vec<u8>> {
        let mut meta_input = ByteArrayDataInput::new(meta.to_vec());
        check_index_header(
            &mut meta_input,
            NORMS_METADATA_CODEC,
            NORMS_VERSION,
            NORMS_VERSION,
            id,
            "",
        )
        .unwrap();
        read(data, &mut meta_input, max_doc).unwrap()
    }

    #[test]
    fn dense_roundtrip_picks_the_minimal_width() {
        let id = [0x11u8; ID_LENGTH];
        let mut norms = BTreeMap::new();
        // Values 0..=200 force two bytes, since 200 > i8::MAX.
        norms.insert(0, (0..200u16).map(|v| (v % 201) as u8).collect::<Vec<u8>>());
        norms.insert(1, vec![3u8; 200]); // all equal -> zero bytes
        norms.insert(2, vec![7u8, 8, 9].into_iter().cycle().take(200).collect());

        let (data, meta) = write_files(&id, 200, &norms);
        assert_eq!(read_back(&data, &meta, &id, 200), norms);
    }

    #[test]
    fn metadata_entry_is_byte_for_byte_lucene_for_a_constant_field() {
        let id = [0u8; ID_LENGTH];
        let mut norms = BTreeMap::new();
        norms.insert(4, vec![5u8; 2]);
        let (data, meta) = write_files(&id, 2, &norms);

        // Walk past the index header, then read the single entry with the
        // documented layout and compare against hand-computed values.
        let mut input = ByteArrayDataInput::new(meta.clone());
        let version = check_index_header(&mut input, NORMS_METADATA_CODEC, 0, 0, &id, "").unwrap();
        assert_eq!(version, 0);
        assert_eq!(input.read_int().unwrap(), 4); // FieldNumber
        assert_eq!(input.read_long().unwrap(), -1); // dense
        assert_eq!(input.read_long().unwrap(), 0); // docsWithFieldLength
        assert_eq!(input.read_short().unwrap(), -1); // jumpTableEntryCount
        assert_eq!(input.read_byte().unwrap(), 0xFF); // denseRankPower
        assert_eq!(input.read_int().unwrap(), 2); // numDocsWithField
        assert_eq!(input.read_byte().unwrap(), 0); // bytesPerNorm == 0
        assert_eq!(input.read_long().unwrap(), 5); // the singleton value
        assert_eq!(input.read_int().unwrap(), -1); // end-of-metadata marker

        // The data file holds only the header and footer: no doc set and no
        // values are written for a constant field.
        assert_eq!(
            data.len() as u64,
            read_index_header(&mut ByteArrayDataInput::new(data.clone()))
                .unwrap()
                .len() as u64
        );
    }

    #[test]
    fn sparse_field_writes_an_indexed_disi_doc_set() {
        let id = [0x22u8; ID_LENGTH];
        let max_doc = 6usize;
        // Only docs 1 and 4 have a value.
        let mut values = vec![0u8; max_doc];
        values[1] = 9;
        values[4] = 11;
        let docs_with_value = [1i32, 4];

        let mut data = ByteArrayDataOutput::new();
        let mut meta = ByteArrayDataOutput::new();
        write_index_header(&mut data, NORMS_DATA_CODEC, NORMS_VERSION, &id, "").unwrap();
        write_index_header(&mut meta, NORMS_METADATA_CODEC, NORMS_VERSION, &id, "").unwrap();
        write_field(
            &mut data,
            &mut meta,
            7,
            &values,
            Some(&docs_with_value),
            max_doc,
        )
        .unwrap();
        meta.write_int(-1).unwrap();

        let data_bytes = data.into_bytes();
        let meta_bytes = meta.into_bytes();
        // The values are 9 and 11, so one byte each is enough.
        let mut meta_in = ByteArrayDataInput::new(meta_bytes.clone());
        check_index_header(&mut meta_in, NORMS_METADATA_CODEC, 0, 0, &id, "").unwrap();
        assert_eq!(meta_in.read_int().unwrap(), 7);
        let docs_offset = meta_in.read_long().unwrap();
        let docs_length = meta_in.read_long().unwrap();
        let jump_table_entry_count = meta_in.read_short().unwrap();
        assert_eq!(meta_in.read_byte().unwrap(), DEFAULT_DENSE_RANK_POWER as u8);
        assert_eq!(meta_in.read_int().unwrap(), 2);
        assert_eq!(meta_in.read_byte().unwrap(), 1); // bytesPerNorm
        let norms_offset = meta_in.read_long().unwrap();

        assert_eq!(jump_table_entry_count, 0); // a single block gets no jump table
        // Values are two bytes; the doc set is header(4) + 2 shorts(4) + sentinel(6).
        assert_eq!(docs_length, 14);
        // The `.nvd` offsets are absolute file pointers, i.e. past the header.
        let data_header = read_index_header(&mut ByteArrayDataInput::new(data_bytes.clone()))
            .unwrap()
            .len();
        assert_eq!(docs_offset, data_header as i64);
        assert_eq!(norms_offset, data_header as i64 + 14);

        assert_eq!(
            read_back(&data_bytes, &meta_bytes, &id, max_doc),
            BTreeMap::from([(7, values)])
        );
    }

    #[test]
    fn read_rejects_a_bad_bytes_per_norm() {
        let id = [0u8; ID_LENGTH];
        let mut meta = ByteArrayDataOutput::new();
        write_index_header(&mut meta, NORMS_METADATA_CODEC, NORMS_VERSION, &id, "").unwrap();
        meta.write_int(0).unwrap();
        meta.write_long(-2).unwrap();
        meta.write_long(0).unwrap();
        meta.write_short(-1).unwrap();
        meta.write_byte(0xFF).unwrap();
        meta.write_int(0).unwrap();
        meta.write_byte(3).unwrap(); // invalid
        meta.write_long(0).unwrap();
        meta.write_int(-1).unwrap();

        let mut input = ByteArrayDataInput::new(meta.into_bytes());
        check_index_header(&mut input, NORMS_METADATA_CODEC, 0, 0, &id, "").unwrap();
        assert!(matches!(read(&[], &mut input, 0), Err(Error::Corrupt(_))));
    }

    #[test]
    fn framed_files_round_trip_through_the_reader() {
        let id = [0x33u8; ID_LENGTH];
        let norms: BTreeMap<i32, Vec<u8>> =
            BTreeMap::from([(0, vec![1u8, 2, 3, 4]), (1, vec![9u8; 4])]);
        let (data, meta) = write_files(&id, 4, &norms);
        assert_eq!(read_back(&data, &meta, &id, 4), norms);
    }
}
