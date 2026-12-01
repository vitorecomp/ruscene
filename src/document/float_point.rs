//! An indexed N-dimensional `f32` points field and the queries that find it,
//! Lucene's `FloatPoint`.
//!
//! Each dimension is stored through the order-preserving
//! [`float_to_sortable_bytes`] encoding, so a range query is a packed-range box
//! over the BKD tree and range comparisons are consistent with the total order
//! of `f32`.

use super::field::Field;
use super::field_type::FieldType;
use crate::error::{Error, Result};
use crate::search::{PointInSetQuery, PointRangeQuery, Query};
use crate::util::numeric::{
    float_to_sortable_bytes, float_to_sortable_int, sortable_bytes_to_float,
};

/// The number of bytes per dimension: 32 bits, Lucene's `Float.BYTES`.
pub const BYTES: usize = 4;

/// The least float that compares greater than `value` consistently with
/// `f32`'s total order, Lucene's `FloatPoint.nextUp`.
///
/// The only difference from [`f32::next_up`] is that this returns `+0.0` when
/// the argument is `-0.0`.
pub fn next_up(value: f32) -> f32 {
    if float_to_sortable_int(value) == float_to_sortable_int(-0.0) {
        return 0.0;
    }
    value.next_up()
}

/// The greatest float that compares less than `value` consistently with
/// `f32`'s total order, Lucene's `FloatPoint.nextDown`.
///
/// The only difference from [`f32::next_down`] is that this returns `-0.0` when
/// the argument is `+0.0`.
pub fn next_down(value: f32) -> f32 {
    if float_to_sortable_int(value) == float_to_sortable_int(0.0) {
        return -0.0;
    }
    value.next_down()
}

/// Encodes one dimension into `dest` at `offset`, Lucene's
/// `FloatPoint.encodeDimension`.
pub fn encode_dimension(value: f32, dest: &mut [u8], offset: usize) {
    dest[offset..offset + BYTES].copy_from_slice(&float_to_sortable_bytes(value));
}

/// Decodes one dimension from `value` at `offset`, Lucene's
/// `FloatPoint.decodeDimension`.
pub fn decode_dimension(value: &[u8], offset: usize) -> f32 {
    sortable_bytes_to_float(&value[offset..offset + BYTES])
}

/// Packs an N-dimensional point, Lucene's `FloatPoint.pack`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `point` is empty.
pub fn pack(point: &[f32]) -> Result<Vec<u8>> {
    if point.is_empty() {
        return Err(Error::illegal_argument("point must not be 0 dimensions"));
    }
    let mut packed = vec![0u8; point.len() * BYTES];
    for (dim, value) in point.iter().enumerate() {
        encode_dimension(*value, &mut packed, dim * BYTES);
    }
    Ok(packed)
}

/// Indexable fields for an N-dimensional float point, Lucene's
/// `FloatPoint(String, float...)`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `point` is empty.
pub fn point_indexable_fields(name: impl Into<String>, point: &[f32]) -> Result<Vec<Field>> {
    pack(point)?;
    let value = point
        .iter()
        .map(f32::to_string)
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

/// Creates a query matching an exact float value, Lucene's
/// `FloatPoint.newExactQuery`.
pub fn new_exact_query(field: impl Into<String>, value: f32) -> Box<dyn Query> {
    new_range_query(field, value, value)
}

/// Creates a query matching a range of float values, Lucene's
/// `FloatPoint.newRangeQuery(String, float, float)`.
///
/// For an exclusive range pass [`next_up`] or [`next_down`] of a bound.
pub fn new_range_query(
    field: impl Into<String>,
    lower_value: f32,
    upper_value: f32,
) -> Box<dyn Query> {
    new_range_query_dims(field, &[lower_value], &[upper_value])
        .expect("a one-dimension float range cannot be empty or mismatched")
}

/// Creates a query matching an N-dimensional float range, Lucene's
/// `FloatPoint.newRangeQuery(String, float[], float[])`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the two bounds differ in
/// length or are empty.
pub fn new_range_query_dims(
    field: impl Into<String>,
    lower_value: &[f32],
    upper_value: &[f32],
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

/// Creates a query matching any of a set of float values, Lucene's
/// `FloatPoint.newSetQuery`.
pub fn new_set_query<I>(field: impl Into<String>, values: I) -> Box<dyn Query>
where
    I: IntoIterator<Item = f32>,
{
    let mut points: Vec<Vec<u8>> = values
        .into_iter()
        .map(|value| float_to_sortable_bytes(value).to_vec())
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
        // The sortable encoding is monotonic, so a bytewise comparison of two
        // packed values agrees with a float comparison.
        let values = [f32::NEG_INFINITY, -1.0, -0.0, 0.0, 1.0, f32::INFINITY];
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
        // Stepping stays within the sortable encoding's order.
        assert!(float_to_sortable_int(next_up(2.0)) > float_to_sortable_int(2.0));
        assert!(float_to_sortable_int(next_down(2.0)) < float_to_sortable_int(2.0));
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
                float_to_sortable_bytes(1.0).to_vec(),
                float_to_sortable_bytes(2.0).to_vec()
            )
            .describe()
        );
    }
}
