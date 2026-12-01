//! An indexed N-dimensional `f64` points field and the queries that find it,
//! Lucene's `DoublePoint`.
//!
//! Each dimension is stored through the order-preserving
//! [`double_to_sortable_bytes`] encoding, so a range query is a packed-range
//! box over the BKD tree and range comparisons are consistent with the total
//! order of `f64`.

use super::field::Field;
use super::field_type::FieldType;
use crate::error::{Error, Result};
use crate::search::{PointInSetQuery, PointRangeQuery, Query};
use crate::util::numeric::{
    double_to_sortable_bytes, double_to_sortable_long, sortable_bytes_to_double,
};

/// The number of bytes per dimension: 64 bits, Lucene's `Double.BYTES`.
pub const BYTES: usize = 8;

/// The least double that compares greater than `value` consistently with
/// `f64`'s total order, Lucene's `DoublePoint.nextUp`.
///
/// The only difference from [`f64::next_up`] is that this returns `+0.0` when
/// the argument is `-0.0`.
pub fn next_up(value: f64) -> f64 {
    if double_to_sortable_long(value) == double_to_sortable_long(-0.0) {
        return 0.0;
    }
    value.next_up()
}

/// The greatest double that compares less than `value` consistently with
/// `f64`'s total order, Lucene's `DoublePoint.nextDown`.
///
/// The only difference from [`f64::next_down`] is that this returns `-0.0` when
/// the argument is `+0.0`.
pub fn next_down(value: f64) -> f64 {
    if double_to_sortable_long(value) == double_to_sortable_long(0.0) {
        return -0.0;
    }
    value.next_down()
}

/// Encodes one dimension into `dest` at `offset`, Lucene's
/// `DoublePoint.encodeDimension`.
pub fn encode_dimension(value: f64, dest: &mut [u8], offset: usize) {
    dest[offset..offset + BYTES].copy_from_slice(&double_to_sortable_bytes(value));
}

/// Decodes one dimension from `value` at `offset`, Lucene's
/// `DoublePoint.decodeDimension`.
pub fn decode_dimension(value: &[u8], offset: usize) -> f64 {
    sortable_bytes_to_double(&value[offset..offset + BYTES])
}

/// Packs an N-dimensional point, Lucene's `DoublePoint.pack`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `point` is empty.
pub fn pack(point: &[f64]) -> Result<Vec<u8>> {
    if point.is_empty() {
        return Err(Error::illegal_argument("point must not be 0 dimensions"));
    }
    let mut packed = vec![0u8; point.len() * BYTES];
    for (dim, value) in point.iter().enumerate() {
        encode_dimension(*value, &mut packed, dim * BYTES);
    }
    Ok(packed)
}

/// Indexable fields for an N-dimensional double point, Lucene's
/// `DoublePoint(String, double...)`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `point` is empty.
pub fn point_indexable_fields(name: impl Into<String>, point: &[f64]) -> Result<Vec<Field>> {
    pack(point)?;
    let value = point
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    Ok(vec![Field::with_type(
        name,
        value,
        FieldType::new()
            .set_point_dimensions(point.len(), BYTES)
            .set_point_float(true),
    )])
}

/// Creates a query matching an exact double value, Lucene's
/// `DoublePoint.newExactQuery`.
pub fn new_exact_query(field: impl Into<String>, value: f64) -> Box<dyn Query> {
    new_range_query(field, value, value)
}

/// Creates a query matching a range of double values, Lucene's
/// `DoublePoint.newRangeQuery(String, double, double)`.
///
/// For an exclusive range pass [`next_up`] or [`next_down`] of a bound.
pub fn new_range_query(
    field: impl Into<String>,
    lower_value: f64,
    upper_value: f64,
) -> Box<dyn Query> {
    new_range_query_dims(field, &[lower_value], &[upper_value])
        .expect("a one-dimension double range cannot be empty or mismatched")
}

/// Creates a query matching an N-dimensional double range, Lucene's
/// `DoublePoint.newRangeQuery(String, double[], double[])`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the two bounds differ in
/// length or are empty.
pub fn new_range_query_dims(
    field: impl Into<String>,
    lower_value: &[f64],
    upper_value: &[f64],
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

/// Creates a query matching any of a set of double values, Lucene's
/// `DoublePoint.newSetQuery`.
pub fn new_set_query<I>(field: impl Into<String>, values: I) -> Box<dyn Query>
where
    I: IntoIterator<Item = f64>,
{
    let mut points: Vec<Vec<u8>> = values
        .into_iter()
        .map(|value| double_to_sortable_bytes(value).to_vec())
        .collect();
    points.sort_unstable();
    points.dedup();
    Box::new(PointInSetQuery::new(field, points))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_round_trips_in_sort_order() {
        let values = [f64::NEG_INFINITY, -1.0, -0.0, 0.0, 1.0, f64::INFINITY];
        for pair in values.windows(2) {
            assert!(pack(&[pair[0]]).unwrap() < pack(&[pair[1]]).unwrap());
        }
        let packed = pack(&[1.5, -2.5]).unwrap();
        assert_eq!(decode_dimension(&packed, 0), 1.5);
        assert_eq!(decode_dimension(&packed, BYTES), -2.5);
    }

    #[test]
    fn next_up_and_next_down_step_one_ulp() {
        assert_eq!(next_up(-0.0), 0.0);
        assert_eq!(next_down(0.0), -0.0);
        assert!(next_up(1.0) > 1.0);
        assert!(next_down(1.0) < 1.0);
        assert!(double_to_sortable_long(next_up(2.0)) > double_to_sortable_long(2.0));
        assert!(double_to_sortable_long(next_down(2.0)) < double_to_sortable_long(2.0));
    }

    #[test]
    fn an_empty_point_is_rejected() {
        assert!(pack(&[]).is_err());
        assert!(point_indexable_fields("p", &[]).is_err());
    }

    #[test]
    fn a_mismatched_pair_of_bounds_is_rejected() {
        assert!(new_range_query_dims("p", &[1.0], &[1.0, 2.0]).is_err());
        assert!(new_range_query_dims("p", &[], &[]).is_err());
        assert!(new_range_query_dims("p", &[1.0, 2.0], &[3.0, 4.0]).is_ok());
    }

    #[test]
    fn the_factories_build_the_expected_box() {
        assert_eq!(
            new_exact_query("p", 5.0).describe(),
            new_range_query("p", 5.0, 5.0).describe()
        );
        assert_eq!(
            new_range_query("p", 1.0, 2.0).describe(),
            PointRangeQuery::new(
                "p",
                1,
                double_to_sortable_bytes(1.0).to_vec(),
                double_to_sortable_bytes(2.0).to_vec()
            )
            .describe()
        );
    }
}
