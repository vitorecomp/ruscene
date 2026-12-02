//! The points format, Lucene's `Lucene90PointsFormat`.
//!
//! A points field indexes multi-dimensional values (numeric, date, or geo) so
//! that range queries can be answered from an index instead of a linear scan.
//! Each field is stored as one [`BKDReader`] tree.
//!
//! The pairing mirrors Lucene: a `.kdd` **data** file holds the leaf blocks, a
//! `.kdi` **index** file holds each field's packed inner-node index, and a
//! `.kdm` **metadata** file records each field's tree shape and file pointers.
//! The layout is Lucene's byte-compatible BKD framing.

use std::collections::BTreeMap;

use crate::codecs::codec_util::{footer_length, index_header_length};
use crate::error::{Error, Result};
use crate::util::bkd::{BKDConfig, BKDReader, BKDWriter};

/// Codec name recorded in the `.kdd` data header.
pub const POINTS_DATA_CODEC: &str = "Lucene90PointsFormatData";
/// Codec name recorded in the `.kdi` index header.
pub const POINTS_INDEX_CODEC: &str = "Lucene90PointsFormatIndex";
/// Codec name recorded in the `.kdm` metadata header.
pub const POINTS_META_CODEC: &str = "Lucene90PointsFormatMeta";
/// Format version recorded in every points header.
pub const POINTS_VERSION: i32 = 1;

/// The `.kdd` file extension.
pub const DATA_EXTENSION: &str = "kdd";
/// The `.kdi` file extension.
pub const INDEX_EXTENSION: &str = "kdi";
/// The `.kdm` file extension.
pub const META_EXTENSION: &str = "kdm";

/// The length of the `.kdd` data file header.
pub fn data_header_len() -> u64 {
    index_header_length(POINTS_DATA_CODEC, "")
}

/// The length of the `.kdi` index file header.
pub fn index_header_len() -> u64 {
    index_header_length(POINTS_INDEX_CODEC, "")
}

/// The length of the `.kdm` metadata file header.
pub fn meta_header_len() -> u64 {
    index_header_length(POINTS_META_CODEC, "")
}

/// One field's points, ready to be written.
#[derive(Clone, Debug)]
pub struct FieldPoints {
    /// The field's number.
    pub field_number: i32,
    /// The shape of the field's BKD tree.
    pub config: BKDConfig,
    /// Packed points paired with their document, in ascending doc order.
    pub points: Vec<(Vec<u8>, i32)>,
}

/// The three payloads a points write produces, framing excluded.
#[derive(Clone, Debug)]
pub struct PointsFiles {
    /// The `.kdd` data payload (leaf blocks).
    pub kdd: Vec<u8>,
    /// The `.kdi` index payload (packed inner-node index).
    pub kdi: Vec<u8>,
    /// The `.kdm` metadata payload (per-field `BKD` blocks and the trailer).
    pub kdm: Vec<u8>,
}

/// Encodes `fields` into the points data, index and metadata payloads.
pub fn write_all(fields: &[FieldPoints]) -> Result<PointsFiles> {
    let data_header = data_header_len();
    let index_header = index_header_len();
    let mut kdd = Vec::new();
    let mut kdi = Vec::new();
    let mut kdm = Vec::new();
    for field in fields {
        let data_start_fp = data_header + kdd.len() as u64;
        let index_start_fp = index_header + kdi.len() as u64;
        let mut writer = BKDWriter::new(field.config)?;
        for (value, doc) in &field.points {
            writer.add(value, *doc)?;
        }
        if field.points.is_empty() {
            continue;
        }
        let tree = writer.build_tree(data_start_fp, index_start_fp)?;
        kdd.extend_from_slice(&tree.data);
        kdi.extend_from_slice(&tree.index);
        kdm.extend_from_slice(&field.field_number.to_le_bytes());
        kdm.extend_from_slice(&tree.meta);
    }
    let index_length = index_header + kdi.len() as u64 + footer_length();
    let data_length = data_header + kdd.len() as u64 + footer_length();
    kdm.extend_from_slice(&(-1i32).to_le_bytes());
    kdm.extend_from_slice(&(index_length as i64).to_le_bytes());
    kdm.extend_from_slice(&(data_length as i64).to_le_bytes());
    Ok(PointsFiles { kdd, kdi, kdm })
}

/// Reads the points index built by [`write_all`].
pub struct PointsReader {
    readers: BTreeMap<i32, BKDReader>,
}

impl PointsReader {
    /// Opens a reader over the `.kdi`/`.kdd` files and the `.kdm` payload.
    ///
    /// The metadata's file pointers are absolute, so `kdi`/`kdd` must be the
    /// whole files including their headers. `kdm_payload` is the metadata body
    /// with its own index header and footer stripped.
    pub fn open(kdi: &[u8], kdd: &[u8], kdm_payload: &[u8]) -> Result<PointsReader> {
        let mut readers = BTreeMap::new();
        let mut pos = 0usize;
        loop {
            if pos + 4 > kdm_payload.len() {
                return Err(Error::corrupt("truncated points metadata"));
            }
            let field_number = i32::from_le_bytes(kdm_payload[pos..pos + 4].try_into().unwrap());
            pos += 4;
            if field_number == -1 {
                break;
            }
            if field_number < 0 {
                return Err(Error::corrupt(format!(
                    "illegal points field number: {field_number}"
                )));
            }
            let (reader, consumed) =
                BKDReader::open_with_len(&kdm_payload[pos..], kdi.to_vec(), kdd.to_vec())?;
            pos += consumed;
            readers.insert(field_number, reader);
        }
        Ok(PointsReader { readers })
    }

    /// How many fields have a points index.
    pub fn field_count(&self) -> usize {
        self.readers.len()
    }

    /// The field numbers that have a points index.
    pub fn field_numbers(&self) -> impl Iterator<Item = i32> + '_ {
        self.readers.keys().copied()
    }

    /// The tree for `field_number`, if any.
    pub fn reader(&self, field_number: i32) -> Option<&BKDReader> {
        self.readers.get(&field_number)
    }

    /// Visits every point of `field_number` inside `[min, max]`.
    ///
    /// Returns `false` when the field has no points index (nothing is visited).
    pub fn intersect(
        &self,
        field_number: i32,
        min: &[u8],
        max: &[u8],
        visitor: &mut impl FnMut(i32, &[u8]) -> bool,
    ) -> bool {
        match self.readers.get(&field_number) {
            Some(reader) => {
                reader.intersect(min, max, visitor);
                true
            }
            None => false,
        }
    }

    /// Walks the tree of `field_number` with a cell-aware visitor.
    ///
    /// Returns `false` when the field has no points index (nothing is visited).
    pub fn intersect_visitor(
        &self,
        field_number: i32,
        visitor: &mut impl crate::util::bkd::IntersectVisitor,
    ) -> bool {
        match self.readers.get(&field_number) {
            Some(reader) => {
                reader.intersect_visitor(visitor);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::numeric::{int_to_sortable_bytes, sortable_bytes_to_int};

    fn decode(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    fn field(field_number: i32, values: &[i32], max_leaf: usize) -> FieldPoints {
        FieldPoints {
            field_number,
            config: BKDConfig::new(1, 4).with_max_points_in_leaf(max_leaf),
            points: values
                .iter()
                .enumerate()
                .map(|(doc, &value)| (int_to_sortable_bytes(value).to_vec(), doc as i32))
                .collect(),
        }
    }

    #[test]
    fn three_points_match_lucene_byte_for_byte() {
        let files = write_all(&[field(0, &[10, 20, 30], 512)]).unwrap();
        assert_eq!(
            files.kdd,
            decode("03fe0003800000000a0114011e01"),
            "kdd body"
        );
        assert_eq!(files.kdi, decode("32"), "kdi body");
        assert_eq!(
            files.kdm,
            decode(concat!(
                "000000003fd76c1703424b440000000a0101800404018000000a8000001e",
                "03030132000000000000003300000000000000ffffffff4400000000000000",
                "5000000000000000"
            )),
            "kdm body"
        );
    }

    #[test]
    fn round_trips_and_answers_range_queries() {
        let values: Vec<i32> = (0..300).map(|i| (i * 37) % 101 - 50).collect();
        let files = write_all(&[field(0, &values, 512), field(3, &values, 16)]).unwrap();
        // The metadata records absolute file pointers, so pad the payloads with
        // the index headers a real `.kdi`/`.kdd` file would carry.
        let mut kdi = vec![0u8; index_header_len() as usize];
        kdi.extend_from_slice(&files.kdi);
        let mut kdd = vec![0u8; data_header_len() as usize];
        kdd.extend_from_slice(&files.kdd);
        let reader = PointsReader::open(&kdi, &kdd, &files.kdm).unwrap();

        assert_eq!(reader.field_count(), 2);
        assert_eq!(reader.field_numbers().collect::<Vec<_>>(), vec![0, 3]);
        assert_eq!(reader.reader(0).unwrap().point_count(), 300);
        assert_eq!(reader.reader(0).unwrap().doc_count(), 300);
        assert!(reader.reader(1).is_none());

        for lo in [-50, -20, 0, 10, 49] {
            for hi in [lo, lo + 5, 50] {
                let min = int_to_sortable_bytes(lo);
                let max = int_to_sortable_bytes(hi);
                let mut got = Vec::new();
                let found = reader.intersect(0, &min, &max, &mut |doc, value| {
                    assert_eq!(sortable_bytes_to_int(value), values[doc as usize]);
                    got.push(doc);
                    true
                });
                assert!(found);
                got.sort_unstable();
                let expected: Vec<i32> = values
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| **v >= lo && **v <= hi)
                    .map(|(doc, _)| doc as i32)
                    .collect();
                assert_eq!(got, expected, "[{lo},{hi}]");
            }
        }

        let mut seen = 0;
        assert!(!reader.intersect(
            99,
            &int_to_sortable_bytes(0),
            &int_to_sortable_bytes(1),
            &mut |_, _| {
                seen += 1;
                true
            }
        ));
        assert_eq!(seen, 0);
    }

    #[test]
    fn empty_points_produce_an_empty_reader() {
        let files = write_all(&[]).unwrap();
        let reader = PointsReader::open(&files.kdi, &files.kdd, &files.kdm).unwrap();
        assert_eq!(reader.field_count(), 0);
        assert_eq!(reader.field_numbers().count(), 0);
    }
}
