//! The doc values file format.
//!
//! Doc values are a columnar, per-document store of a field's value — the
//! complement of the inverted index, and what Lucene uses for sorting,
//! faceting and aggregation. This ruscene-native layout stores one column per
//! field that has doc values, in one of five encodings:
//!
//! * numeric — a presence bitset plus the one `i64` per document that has one
//! * binary — one byte string per document
//! * sorted — a term dictionary plus one ordinal per document (`-1` = missing)
//! * sorted numeric — one ascending `i64` list per document
//! * sorted set — a term dictionary plus one ordinal list per document
//!
//! Both numeric encodings block-pack their values; the string encodings store a
//! dictionary and ordinals. The single numeric encoding travels with a presence
//! bitset because a document may simply have no value for the field, which a
//! bare `i64` per document cannot represent.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::util::block_packed::{BlockPackedReader, BlockPackedWriter};

/// Codec name written into a doc values file header.
pub const DOC_VALUES_CODEC: &str = "RusceneDocValues";

/// On-disk version of the doc values layout.
///
/// Version 2 replaced the fixed-width numeric payload with a block-packed one;
/// version 3 added the presence bitset to the single numeric encoding so a
/// document with no value is distinguishable from one whose value is `0`.
pub const DOC_VALUES_VERSION: i32 = 3;

/// Values per block in the packed numeric payload.
const NUMERIC_BLOCK_SIZE: usize = 128;

/// One field's doc values, one value per document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocValuesColumn {
    /// A single numeric value per document, or `None` when the document has no
    /// value for the field.
    Numeric(Vec<Option<i64>>),
    /// A single binary value per document.
    Binary(Vec<Vec<u8>>),
    /// A single sorted term per document, stored as a dictionary and ordinals.
    ///
    /// An ordinal of `-1` means the document has no value for the field.
    Sorted {
        /// Every distinct value, sorted ascending.
        dictionary: Vec<String>,
        /// One ordinal per document, or `-1` for a missing value.
        ordinals: Vec<i32>,
    },
    /// One or more numeric values per document, ascending.
    SortedNumeric(Vec<Vec<i64>>),
    /// One or more sorted terms per document, stored as a dictionary and
    /// per-document ordinal lists.
    SortedSet {
        /// Every distinct value, sorted ascending.
        dictionary: Vec<String>,
        /// One sorted list of ordinals per document.
        ordinals: Vec<Vec<i32>>,
    },
}

impl DocValuesColumn {
    /// The on-disk type id, matching Lucene's `DocValuesType` ordinals.
    pub fn type_id(&self) -> u8 {
        match self {
            DocValuesColumn::Numeric(_) => 1,
            DocValuesColumn::Binary(_) => 2,
            DocValuesColumn::Sorted { .. } => 3,
            DocValuesColumn::SortedNumeric(_) => 4,
            DocValuesColumn::SortedSet { .. } => 5,
        }
    }

    /// The number of documents covered by this column.
    pub fn doc_count(&self) -> usize {
        match self {
            DocValuesColumn::Numeric(values) => values.len(),
            DocValuesColumn::Binary(values) => values.len(),
            DocValuesColumn::Sorted { ordinals, .. } => ordinals.len(),
            DocValuesColumn::SortedNumeric(values) => values.len(),
            DocValuesColumn::SortedSet { ordinals, .. } => ordinals.len(),
        }
    }

    /// Writes the values for this column, after the field number and type id.
    fn write(&self, out: &mut dyn DataOutput) -> Result<()> {
        match self {
            DocValuesColumn::Numeric(values) => {
                out.write_vint(values.len() as i32)?;
                // A presence bitset, then only the present values, block-packed.
                let byte_len = values.len().div_ceil(8);
                let mut bits = vec![0u8; byte_len];
                for (doc, value) in values.iter().enumerate() {
                    if value.is_some() {
                        bits[doc / 8] |= 1 << (doc % 8);
                    }
                }
                out.write_vint(byte_len as i32)?;
                out.write_bytes(&bits)?;
                let present: Vec<i64> = values.iter().filter_map(|value| *value).collect();
                out.write_vint(present.len() as i32)?;
                let mut writer = BlockPackedWriter::new(NUMERIC_BLOCK_SIZE)?;
                for value in &present {
                    writer.add(*value)?;
                }
                let packed = writer.finish()?;
                out.write_vint(packed.len() as i32)?;
                out.write_bytes(&packed)?;
            }
            DocValuesColumn::Binary(values) => {
                out.write_vint(values.len() as i32)?;
                for value in values {
                    out.write_vint(value.len() as i32)?;
                    out.write_bytes(value)?;
                }
            }
            DocValuesColumn::Sorted {
                dictionary,
                ordinals,
            } => {
                out.write_vint(dictionary.len() as i32)?;
                for term in dictionary {
                    out.write_string(term)?;
                }
                out.write_vint(ordinals.len() as i32)?;
                for ordinal in ordinals {
                    out.write_zint(*ordinal)?;
                }
            }
            DocValuesColumn::SortedNumeric(values) => {
                out.write_vint(values.len() as i32)?;
                for doc in values {
                    out.write_vint(doc.len() as i32)?;
                }
                let total: usize = values.iter().map(Vec::len).sum();
                out.write_vint(total as i32)?;
                let mut writer = BlockPackedWriter::new(NUMERIC_BLOCK_SIZE)?;
                for doc in values {
                    for value in doc {
                        writer.add(*value)?;
                    }
                }
                let packed = writer.finish()?;
                out.write_vint(packed.len() as i32)?;
                out.write_bytes(&packed)?;
            }
            DocValuesColumn::SortedSet {
                dictionary,
                ordinals,
            } => {
                out.write_vint(dictionary.len() as i32)?;
                for term in dictionary {
                    out.write_string(term)?;
                }
                out.write_vint(ordinals.len() as i32)?;
                for doc in ordinals {
                    out.write_vint(doc.len() as i32)?;
                    for ordinal in doc {
                        out.write_zint(*ordinal)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Reads the values for a column of the given `type_id`.
    fn read(type_id: u8, input: &mut dyn DataInput) -> Result<DocValuesColumn> {
        match type_id {
            1 => {
                let count = read_count(input, "numeric doc values")?;
                let byte_len = read_count(input, "numeric doc values presence bitset length")?;
                let mut bits = vec![0u8; byte_len as usize];
                input.read_bytes(&mut bits)?;
                let present_count = read_count(input, "numeric doc values present count")?;
                let length = read_count(input, "numeric doc values payload length")?;
                let mut bytes = vec![0u8; length as usize];
                input.read_bytes(&mut bytes)?;
                let reader =
                    BlockPackedReader::new(&bytes, NUMERIC_BLOCK_SIZE, present_count as u64)?;
                let mut values = Vec::with_capacity(count as usize);
                let mut next = 0u64;
                for doc in 0..count as usize {
                    let present = bits
                        .get(doc / 8)
                        .is_some_and(|byte| byte & (1 << (doc % 8)) != 0);
                    if present {
                        values.push(Some(reader.get(next)?));
                        next += 1;
                    } else {
                        values.push(None);
                    }
                }
                if next != present_count as u64 {
                    return Err(Error::corrupt(
                        "numeric doc values presence bitset does not match the value count",
                    ));
                }
                Ok(DocValuesColumn::Numeric(values))
            }
            2 => {
                let count = read_count(input, "binary doc values")?;
                let mut values = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    let length = read_count(input, "binary doc value length")?;
                    let mut bytes = vec![0u8; length as usize];
                    input.read_bytes(&mut bytes)?;
                    values.push(bytes);
                }
                Ok(DocValuesColumn::Binary(values))
            }
            3 => {
                let dict_size = read_count(input, "sorted doc values dictionary")?;
                let mut dictionary = Vec::with_capacity(dict_size as usize);
                for _ in 0..dict_size {
                    dictionary.push(input.read_string()?);
                }
                let count = read_count(input, "sorted doc values ordinals")?;
                let mut ordinals = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    ordinals.push(input.read_zint()?);
                }
                Ok(DocValuesColumn::Sorted {
                    dictionary,
                    ordinals,
                })
            }
            4 => {
                let count = read_count(input, "sorted numeric doc values")?;
                let mut lengths = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    lengths.push(read_count(input, "sorted numeric doc values per doc")?);
                }
                let total = read_count(input, "sorted numeric doc values total")?;
                let length = read_count(input, "sorted numeric doc values payload length")?;
                let mut bytes = vec![0u8; length as usize];
                input.read_bytes(&mut bytes)?;
                let reader = BlockPackedReader::new(&bytes, NUMERIC_BLOCK_SIZE, total as u64)?;
                let mut values = Vec::with_capacity(count as usize);
                let mut index = 0u64;
                for length in lengths {
                    let mut doc = Vec::with_capacity(length as usize);
                    for _ in 0..length {
                        doc.push(reader.get(index)?);
                        index += 1;
                    }
                    values.push(doc);
                }
                Ok(DocValuesColumn::SortedNumeric(values))
            }
            5 => {
                let dict_size = read_count(input, "sorted set doc values dictionary")?;
                let mut dictionary = Vec::with_capacity(dict_size as usize);
                for _ in 0..dict_size {
                    dictionary.push(input.read_string()?);
                }
                let count = read_count(input, "sorted set doc values ordinals")?;
                let mut ordinals = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    let inner = read_count(input, "sorted set doc values per doc")?;
                    let mut doc = Vec::with_capacity(inner as usize);
                    for _ in 0..inner {
                        doc.push(input.read_zint()?);
                    }
                    ordinals.push(doc);
                }
                Ok(DocValuesColumn::SortedSet {
                    dictionary,
                    ordinals,
                })
            }
            other => Err(Error::corrupt(format!(
                "invalid doc values type id: {other}"
            ))),
        }
    }
}

/// Writes the doc values payload (framing excluded).
pub fn write(out: &mut dyn DataOutput, columns: &BTreeMap<i32, DocValuesColumn>) -> Result<()> {
    out.write_vint(columns.len() as i32)?;
    for (field_number, column) in columns {
        out.write_vint(*field_number)?;
        out.write_byte(column.type_id())?;
        column.write(out)?;
    }
    Ok(())
}

/// Reads a doc values payload written by [`write()`].
pub fn read(input: &mut dyn DataInput) -> Result<BTreeMap<i32, DocValuesColumn>> {
    let field_count = input.read_vint()?;
    if field_count < 0 {
        return Err(Error::corrupt(format!(
            "negative doc values field count: {field_count}"
        )));
    }

    let mut columns = BTreeMap::new();
    for _ in 0..field_count {
        let field_number = input.read_vint()?;
        let type_id = input.read_byte()?;
        columns.insert(field_number, DocValuesColumn::read(type_id, input)?);
    }
    Ok(columns)
}

/// Reads a non-negative count, rejecting corrupt input.
fn read_count(input: &mut dyn DataInput, what: &str) -> Result<i32> {
    let count = input.read_vint()?;
    if count < 0 {
        return Err(Error::corrupt(format!("negative {what} count: {count}")));
    }
    Ok(count)
}

/// Builds a sorted-set column from one value list per document.
///
/// Values within each document are de-duplicated and sorted by ordinal.
pub fn sorted_set_column(values: Vec<Vec<String>>) -> DocValuesColumn {
    let dictionary: BTreeSet<String> = values.iter().flatten().cloned().collect();
    let dictionary: Vec<String> = dictionary.into_iter().collect();
    let ordinals = values
        .into_iter()
        .map(|doc| {
            let mut ordinals: Vec<i32> = doc
                .into_iter()
                .filter_map(|value| {
                    dictionary
                        .binary_search(&value)
                        .ok()
                        .map(|ordinal| ordinal as i32)
                })
                .collect();
            ordinals.sort_unstable();
            ordinals.dedup();
            ordinals
        })
        .collect();
    DocValuesColumn::SortedSet {
        dictionary,
        ordinals,
    }
}

/// Builds a sorted column from one optional value per document.
pub fn sorted_column(values: Vec<Option<String>>) -> DocValuesColumn {
    let dictionary: BTreeSet<String> = values.iter().flatten().cloned().collect();
    let dictionary: Vec<String> = dictionary.into_iter().collect();
    let ordinals = values
        .into_iter()
        .map(|value| match value {
            Some(value) => dictionary
                .binary_search(&value)
                .map(|ordinal| ordinal as i32)
                .unwrap_or(-1),
            None => -1,
        })
        .collect();
    DocValuesColumn::Sorted {
        dictionary,
        ordinals,
    }
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    fn roundtrip(columns: &BTreeMap<i32, DocValuesColumn>) {
        let mut out = ByteArrayDataOutput::new();
        write(&mut out, columns).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(&read(&mut input).unwrap(), columns);
    }

    #[test]
    fn roundtrips_every_column_type() {
        let mut columns = BTreeMap::new();
        columns.insert(
            0,
            DocValuesColumn::Numeric(vec![
                Some(0),
                None,
                Some(-5),
                Some(i64::MAX),
                Some(i64::MIN),
            ]),
        );
        columns.insert(
            1,
            DocValuesColumn::Binary(vec![vec![], vec![1, 2, 3], vec![255]]),
        );
        columns.insert(
            2,
            sorted_column(vec![
                Some("b".to_string()),
                None,
                Some("a".to_string()),
                Some("b".to_string()),
            ]),
        );
        columns.insert(
            3,
            DocValuesColumn::SortedNumeric(vec![vec![1, 2, 3], vec![], vec![-1]]),
        );
        columns.insert(
            4,
            sorted_set_column(vec![
                vec!["a".to_string(), "b".to_string()],
                vec![],
                vec!["b".to_string(), "b".to_string()],
            ]),
        );
        roundtrip(&columns);
    }

    #[test]
    fn numeric_column_is_block_packed() {
        let values: Vec<Option<i64>> = (0..1000).map(|i| Some(i % 3)).collect();
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::Numeric(values.clone()));
        let mut out = ByteArrayDataOutput::new();
        write(&mut out, &columns).unwrap();
        // Eight bytes per value would be 8000 bytes; the presence bitset and the
        // block packing fit this small-range column into well under one byte per
        // value.
        assert!(
            out.as_slice().len() < values.len(),
            "packed size was {}",
            out.as_slice().len()
        );
        roundtrip(&columns);
    }

    #[test]
    fn a_numeric_column_keeps_the_missing_documents() {
        let values: Vec<Option<i64>> = vec![None, Some(0), Some(7), None, Some(-1)];
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::Numeric(values));
        roundtrip(&columns);

        // The presence bitset travels with the column, so an all-missing column
        // needs no payload at all.
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::Numeric(vec![None; 3]));
        roundtrip(&columns);
    }

    #[test]
    fn sorted_numeric_column_is_block_packed() {
        let values: Vec<Vec<i64>> = (0..1000).map(|i| vec![i % 5]).collect();
        let mut columns = BTreeMap::new();
        columns.insert(0, DocValuesColumn::SortedNumeric(values.clone()));
        let mut out = ByteArrayDataOutput::new();
        write(&mut out, &columns).unwrap();
        // Eight bytes per value would be 8000 bytes; packed also has to hold one
        // length per document, so allow a byte of overhead per document.
        assert!(
            out.as_slice().len() < values.len() * 2,
            "packed size was {}",
            out.as_slice().len()
        );
        roundtrip(&columns);
    }

    #[test]
    fn sorted_column_builds_ordinals() {
        let column = sorted_column(vec![Some("z".to_string()), Some("a".to_string()), None]);
        match column {
            DocValuesColumn::Sorted {
                dictionary,
                ordinals,
            } => {
                assert_eq!(dictionary, ["a", "z"]);
                assert_eq!(ordinals, [1, 0, -1]);
            }
            _ => panic!("expected sorted column"),
        }
    }
}
