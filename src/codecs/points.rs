//! The points format, Lucene's `Lucene90PointsFormat`.
//!
//! A points field indexes multi-dimensional values (numeric, date, or geo) so
//! that range queries can be answered from an index instead of a linear scan.
//! Each field is stored as one [`BKDReader`] tree.
//!
//! The pairing mirrors Lucene: a `.dii` **index** file lists each field's tree
//! location and shape, and a `.dim` **data** file holds the concatenated trees.
//! The layout is this port's own-native serialization, not Lucene's byte
//! compatible framing.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{ByteArrayDataInput, ByteArrayDataOutput, DataInput, DataOutput};
use crate::util::bkd::{BKDConfig, BKDReader, BKDWriter, IntersectVisitor};

/// Codec name recorded in the `.dim` header.
pub const POINTS_CODEC: &str = "RuscenePoints";

/// Format version recorded in the `.dim` header.
pub const POINTS_VERSION: i32 = 1;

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

/// The two payloads a points write produces.
#[derive(Clone, Debug)]
pub struct PointsFiles {
    /// The `.dii` index payload (framing excluded).
    pub dii: Vec<u8>,
    /// The `.dim` data payload (framing excluded).
    pub dim: Vec<u8>,
}

/// Encodes `fields` into a points index and data payload.
pub fn write_all(fields: &[FieldPoints]) -> Result<PointsFiles> {
    let mut dim = Vec::new();
    let mut dii = ByteArrayDataOutput::new();
    dii.write_vint(fields.len() as i32)?;
    for field in fields {
        let mut writer = BKDWriter::new(field.config)?;
        for (value, doc) in &field.points {
            writer.add(value, *doc)?;
        }
        let reader = writer.build()?;
        let bytes = reader.bytes();
        let offset = dim.len() as u64;
        dim.extend_from_slice(bytes);

        dii.write_vint(field.field_number)?;
        dii.write_vint(field.config.num_dims as i32)?;
        dii.write_vint(field.config.bytes_per_dim as i32)?;
        dii.write_vlong(offset as i64)?;
        dii.write_vlong(bytes.len() as i64)?;
        dii.write_vlong(reader.point_count() as i64)?;
        dii.write_vlong(reader.doc_count() as i64)?;
    }
    Ok(PointsFiles {
        dii: dii.into_bytes(),
        dim,
    })
}

/// Reads the points index built by [`write_all`].
pub struct PointsReader {
    readers: BTreeMap<i32, BKDReader>,
}

impl PointsReader {
    /// Opens a reader over a `.dii` index payload and `.dim` data payload.
    pub fn open(dii: &[u8], dim: &[u8]) -> Result<PointsReader> {
        let mut input = ByteArrayDataInput::new(dii.to_vec());
        let field_count = input.read_vint()?;
        if field_count < 0 {
            return Err(Error::corrupt(format!(
                "negative points field count: {field_count}"
            )));
        }
        let mut readers = BTreeMap::new();
        for _ in 0..field_count {
            let field_number = input.read_vint()?;
            let num_dims = input.read_vint()?;
            let bytes_per_dim = input.read_vint()?;
            let offset = input.read_vlong()?;
            let length = input.read_vlong()?;
            let point_count = input.read_vlong()?;
            let doc_count = input.read_vlong()?;
            if num_dims <= 0 || bytes_per_dim <= 0 {
                return Err(Error::corrupt(format!(
                    "invalid points config for field {field_number}: {num_dims} dims x {bytes_per_dim} bytes"
                )));
            }
            let config = BKDConfig::new(num_dims as usize, bytes_per_dim as usize);
            config.validate()?;
            let offset = offset.max(0) as usize;
            let length = length.max(0) as usize;
            let end = offset
                .checked_add(length)
                .ok_or_else(|| Error::corrupt("points tree offset overflows"))?;
            if end > dim.len() {
                return Err(Error::corrupt("points tree extends past the data file"));
            }
            readers.insert(
                field_number,
                BKDReader::from_bytes(
                    dim[offset..end].to_vec(),
                    config,
                    point_count.max(0) as usize,
                    doc_count.max(0) as usize,
                ),
            );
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
    /// Unlike [`intersect`](PointsReader::intersect), which only answers a box,
    /// this lets the visitor decide how each cell relates to an arbitrary query.
    pub fn intersect_visitor(
        &self,
        field_number: i32,
        visitor: &mut impl IntersectVisitor,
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

    fn field(field_number: i32, values: &[i32]) -> FieldPoints {
        FieldPoints {
            field_number,
            config: BKDConfig::new(1, 4).with_max_points_in_leaf(4),
            points: values
                .iter()
                .enumerate()
                .map(|(doc, &value)| (int_to_sortable_bytes(value).to_vec(), doc as i32))
                .collect(),
        }
    }

    #[test]
    fn round_trips_and_answers_range_queries() {
        let values: Vec<i32> = (0..300).map(|i| (i * 37) % 101 - 50).collect();
        let files = write_all(&[field(0, &values), field(3, &values)]).unwrap();
        let reader = PointsReader::open(&files.dii, &files.dim).unwrap();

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

        // A field with no index is reported as absent.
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
        let reader = PointsReader::open(&files.dii, &files.dim).unwrap();
        assert_eq!(reader.field_count(), 0);
        assert_eq!(reader.field_numbers().count(), 0);
    }

    #[test]
    fn corrupt_index_is_rejected() {
        // A tree that runs past the data payload.
        let values: Vec<i32> = (0..10).collect();
        let files = write_all(&[field(0, &values)]).unwrap();
        assert!(PointsReader::open(&files.dii, &[]).is_err());

        // A negative field count.
        let mut bad = ByteArrayDataOutput::new();
        bad.write_vint(-1).unwrap();
        assert!(PointsReader::open(&bad.into_bytes(), &files.dim).is_err());
    }
}
