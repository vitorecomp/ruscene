//! An indexed float range field and the queries that find it, Lucene's
//! `FloatRange`.
//!
//! A range may be open-ended with [`f32::NEG_INFINITY`] and [`f32::INFINITY`],
//! but not `NaN`.

use super::field::Field;
use super::field_type::FieldType;
use super::range_field_query::{QueryType, RangeFieldQuery, RangeKind};
use crate::error::{Error, Result};
use crate::search::Query;
use crate::util::numeric::{float_to_sortable_bytes, sortable_bytes_to_float};

/// The number of bytes per dimension: 32 bits, Lucene's `Float.BYTES`.
pub const BYTES: usize = 4;

/// The most dimensions a `FloatRange` supports.
pub const MAX_DIMS: usize = 4;

/// Validates a min/max pair, Lucene's `checkArgs` and `verifyAndEncode`.
fn validate(min: &[f32], max: &[f32]) -> Result<()> {
    if min.is_empty() || max.is_empty() {
        return Err(Error::illegal_argument(
            "min/max range values cannot be null or empty",
        ));
    }
    if min.len() != max.len() {
        return Err(Error::illegal_argument("min/max ranges must agree"));
    }
    if min.len() > MAX_DIMS {
        return Err(Error::illegal_argument(
            "FloatRange does not support greater than 4 dimensions",
        ));
    }
    for dim in 0..min.len() {
        if min[dim].is_nan() {
            return Err(Error::illegal_argument(
                "invalid min value (NaN) in FloatRange",
            ));
        }
        if max[dim].is_nan() {
            return Err(Error::illegal_argument(
                "invalid max value (NaN) in FloatRange",
            ));
        }
        if min[dim] > max[dim] {
            return Err(Error::illegal_argument(format!(
                "min value ({}) is greater than max value ({})",
                min[dim], max[dim]
            )));
        }
    }
    Ok(())
}

/// Encodes a range, Lucene's `FloatRange.encode`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid,
/// including any `NaN` bound.
pub fn encode(min: &[f32], max: &[f32]) -> Result<Vec<u8>> {
    validate(min, max)?;
    let mut bytes = vec![0u8; BYTES * 2 * min.len()];
    for dim in 0..min.len() {
        bytes[dim * BYTES..(dim + 1) * BYTES].copy_from_slice(&float_to_sortable_bytes(min[dim]));
        let offset = min.len() * BYTES + dim * BYTES;
        bytes[offset..offset + BYTES].copy_from_slice(&float_to_sortable_bytes(max[dim]));
    }
    Ok(bytes)
}

/// Decodes the minimum of a dimension, Lucene's `FloatRange.decodeMin`.
pub fn decode_min(ranges: &[u8], dimension: usize) -> f32 {
    sortable_bytes_to_float(&ranges[dimension * BYTES..dimension * BYTES + BYTES])
}

/// Decodes the maximum of a dimension, Lucene's `FloatRange.decodeMax`.
pub fn decode_max(ranges: &[u8], dimension: usize) -> f32 {
    let offset = ranges.len() / 2 + dimension * BYTES;
    sortable_bytes_to_float(&ranges[offset..offset + BYTES])
}

/// Indexable fields for a float range, Lucene's
/// `FloatRange(String, float[], float[])`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn point_indexable_fields(
    name: impl Into<String>,
    min: &[f32],
    max: &[f32],
) -> Result<Vec<Field>> {
    validate(min, max)?;
    let mut values: Vec<String> = min.iter().map(f32::to_string).collect();
    values.extend(max.iter().map(f32::to_string));
    Ok(vec![Field::with_type(
        name,
        values.join(","),
        FieldType::new()
            .set_point_dimensions(2 * min.len(), BYTES)
            .set_point_float(true),
    )])
}

/// Creates a query matching ranges that intersect the given range, Lucene's
/// `FloatRange.newIntersectsQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_intersects_query(
    field: impl Into<String>,
    min: &[f32],
    max: &[f32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Intersects)
}

/// Creates a query matching ranges within the given range, Lucene's
/// `FloatRange.newWithinQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_within_query(
    field: impl Into<String>,
    min: &[f32],
    max: &[f32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Within)
}

/// Creates a query matching ranges that contain the given range, Lucene's
/// `FloatRange.newContainsQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_contains_query(
    field: impl Into<String>,
    min: &[f32],
    max: &[f32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Contains)
}

/// Creates a query matching ranges that cross the given range, Lucene's
/// `FloatRange.newCrossesQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_crosses_query(
    field: impl Into<String>,
    min: &[f32],
    max: &[f32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Crosses)
}

/// Creates a doc-values float range field, Lucene's
/// `FloatRangeDocValuesField`.
///
/// The range is stored as the binary doc value [`encode`] produces, and found
/// with [`new_slow_intersects_query`].
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn doc_values_field(name: impl Into<String>, min: &[f32], max: &[f32]) -> Result<Field> {
    Ok(Field::binary_doc_values(name, &encode(min, max)?))
}

/// Creates a query matching ranges that intersect the given range, answered from
/// the doc values column, Lucene's
/// `FloatRangeDocValuesField.newSlowIntersectsQuery`.
///
/// This does not use the index and may be slow; Lucene recommends pairing it
/// with [`new_intersects_query`] in an `IndexOrDocValuesQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_slow_intersects_query(
    field: impl Into<String>,
    min: &[f32],
    max: &[f32],
) -> Result<Box<dyn Query>> {
    super::range_doc_values::new_slow_range_query(
        field,
        encode(min, max)?,
        min.len(),
        QueryType::Intersects,
        RangeKind::Float,
    )
}

/// Builds the relational query for a valid range, Lucene's `newRelationQuery`.
fn new_relation_query(
    field: impl Into<String>,
    min: &[f32],
    max: &[f32],
    relation: QueryType,
) -> Result<Box<dyn Query>> {
    let ranges = encode(min, max)?;
    Ok(Box::new(RangeFieldQuery::new(
        field,
        ranges,
        min.len(),
        relation,
        RangeKind::Float,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_encodes_the_minima_then_the_maxima() {
        let bytes = encode(&[-1.5, 2.5], &[3.5, 4.5]).unwrap();
        assert_eq!(decode_min(&bytes, 0), -1.5);
        assert_eq!(decode_min(&bytes, 1), 2.5);
        assert_eq!(decode_max(&bytes, 0), 3.5);
        assert_eq!(decode_max(&bytes, 1), 4.5);
    }

    #[test]
    fn a_nan_bound_is_rejected() {
        assert!(encode(&[f32::NAN], &[1.0]).is_err());
        assert!(encode(&[1.0], &[f32::NAN]).is_err());
        assert!(encode(&[f32::NEG_INFINITY], &[f32::INFINITY]).is_ok());
    }

    #[test]
    fn an_inverted_range_is_rejected() {
        assert!(encode(&[5.0], &[1.0]).is_err());
        assert!(encode(&[], &[]).is_err());
    }

    #[test]
    fn the_factories_describe_the_relation() {
        assert_eq!(
            new_intersects_query("p", &[1.5], &[2.0])
                .unwrap()
                .describe(),
            "p:<ranges:[1.5 : 2]>"
        );
    }
}
