//! An indexed N-dimensional `i64` points field and the queries that find it,
//! Lucene's `LongPoint`.
//!
//! Each dimension is stored through the order-preserving
//! [`long_to_sortable_bytes`] encoding, so a range query is a packed-range box
//! over the BKD tree.

use super::field::Field;
use super::field_type::FieldType;
use crate::error::{Error, Result};
use crate::search::{PointInSetQuery, PointRangeQuery, Query};
use crate::util::numeric::{long_to_sortable_bytes, sortable_bytes_to_long};

/// The number of bytes per dimension: 64 bits, Lucene's `Long.BYTES`.
pub const BYTES: usize = 8;

/// Encodes one dimension into `dest` at `offset`, Lucene's
/// `LongPoint.encodeDimension`.
pub fn encode_dimension(value: i64, dest: &mut [u8], offset: usize) {
    dest[offset..offset + BYTES].copy_from_slice(&long_to_sortable_bytes(value));
}

/// Decodes one dimension from `value` at `offset`, Lucene's
/// `LongPoint.decodeDimension`.
pub fn decode_dimension(value: &[u8], offset: usize) -> i64 {
    sortable_bytes_to_long(&value[offset..offset + BYTES])
}

/// Packs an N-dimensional point, Lucene's `LongPoint.pack`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `point` is empty.
pub fn pack(point: &[i64]) -> Result<Vec<u8>> {
    if point.is_empty() {
        return Err(Error::illegal_argument("point must not be 0 dimensions"));
    }
    let mut packed = vec![0u8; point.len() * BYTES];
    for (dim, value) in point.iter().enumerate() {
        encode_dimension(*value, &mut packed, dim * BYTES);
    }
    Ok(packed)
}

/// Decodes a packed point into `buf`, Lucene's `LongPoint.unpack`.
///
/// # Panics
///
/// Panics when `buf` is longer than the packed value holds.
pub fn unpack(value: &[u8], start: usize, buf: &mut [i64]) {
    for (dim, slot) in buf.iter_mut().enumerate() {
        *slot = decode_dimension(value, start + dim * BYTES);
    }
}

/// Indexable fields for an N-dimensional long point, Lucene's
/// `LongPoint(String, long...)`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `point` is empty.
pub fn point_indexable_fields(name: impl Into<String>, point: &[i64]) -> Result<Vec<Field>> {
    pack(point)?;
    let value = point
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    Ok(vec![Field::with_type(
        name,
        value,
        FieldType::new().set_point_dimensions(point.len(), BYTES),
    )])
}

/// Creates a query matching an exact long value, Lucene's
/// `LongPoint.newExactQuery`.
pub fn new_exact_query(field: impl Into<String>, value: i64) -> Box<dyn Query> {
    new_range_query(field, value, value)
}

/// Creates a query matching a range of long values, Lucene's
/// `LongPoint.newRangeQuery(String, long, long)`.
pub fn new_range_query(
    field: impl Into<String>,
    lower_value: i64,
    upper_value: i64,
) -> Box<dyn Query> {
    new_range_query_dims(field, &[lower_value], &[upper_value])
        .expect("a one-dimension long range cannot be empty or mismatched")
}

/// Creates a query matching an N-dimensional long range, Lucene's
/// `LongPoint.newRangeQuery(String, long[], long[])`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the two bounds differ in
/// length or are empty.
pub fn new_range_query_dims(
    field: impl Into<String>,
    lower_value: &[i64],
    upper_value: &[i64],
) -> Result<Box<dyn Query>> {
    if lower_value.len() != upper_value.len() {
        return Err(Error::illegal_argument(format!(
            "lowerValue and upperValue must have the same length, got {} and {}",
            lower_value.len(),
            upper_value.len()
        )));
    }
    Ok(Box::new(PointRangeQuery::new(
        field,
        lower_value.len(),
        pack(lower_value)?,
        pack(upper_value)?,
    )))
}

/// Creates a query matching any of a set of long values, Lucene's
/// `LongPoint.newSetQuery`.
pub fn new_set_query<I>(field: impl Into<String>, values: I) -> Box<dyn Query>
where
    I: IntoIterator<Item = i64>,
{
    let mut points: Vec<Vec<u8>> = values
        .into_iter()
        .map(|value| long_to_sortable_bytes(value).to_vec())
        .collect();
    points.sort_unstable();
    points.dedup();
    Box::new(PointInSetQuery::new(field, points))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_round_trips_for_every_dimension() {
        let mut expected = Vec::new();
        for value in [1, -1, i64::MIN, i64::MAX] {
            expected.extend_from_slice(&long_to_sortable_bytes(value));
        }
        assert_eq!(pack(&[1, -1, i64::MIN, i64::MAX]).unwrap(), expected);

        let packed = pack(&[7, -7]).unwrap();
        let mut buf = [0i64; 2];
        unpack(&packed, 0, &mut buf);
        assert_eq!(buf, [7, -7]);
    }

    #[test]
    fn an_empty_point_is_rejected() {
        assert!(pack(&[]).is_err());
        assert!(point_indexable_fields("p", &[]).is_err());
    }

    #[test]
    fn a_mismatched_pair_of_bounds_is_rejected() {
        assert!(new_range_query_dims("p", &[1], &[1, 2]).is_err());
        assert!(new_range_query_dims("p", &[], &[]).is_err());
        assert!(new_range_query_dims("p", &[1, 2], &[3, 4]).is_ok());
    }

    #[test]
    fn the_factories_build_the_expected_box() {
        assert_eq!(
            new_exact_query("p", 5).describe(),
            new_range_query("p", 5, 5).describe()
        );
        assert_eq!(
            new_range_query("p", 1, 2).describe(),
            PointRangeQuery::new(
                "p",
                1,
                long_to_sortable_bytes(1).to_vec(),
                long_to_sortable_bytes(2).to_vec()
            )
            .describe()
        );
    }

    #[test]
    fn a_set_query_dedupes_and_sorts() {
        let mut points = vec![
            long_to_sortable_bytes(1).to_vec(),
            long_to_sortable_bytes(2).to_vec(),
            long_to_sortable_bytes(3).to_vec(),
        ];
        points.sort_unstable();
        assert_eq!(
            new_set_query("p", [3, 1, 3, 2]).describe(),
            PointInSetQuery::new("p", points).describe()
        );
    }
}
