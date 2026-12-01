//! An indexed integer range field and the queries that find it, Lucene's
//! `IntRange`.
//!
//! A range field stores each dimension as a min/max pair; the field is a points
//! field with `2 * num_dims` sortable dimensions, the minima first. Up to four
//! dimensions are supported, and a range may be open-ended with [`i32::MIN`] and
//! [`i32::MAX`].

use super::field::Field;
use super::field_type::FieldType;
use super::range_field_query::{QueryType, RangeFieldQuery, RangeKind};
use crate::error::{Error, Result};
use crate::search::Query;
use crate::util::numeric::{int_to_sortable_bytes, sortable_bytes_to_int};

/// The number of bytes per dimension: 32 bits, Lucene's `Integer.BYTES`.
pub const BYTES: usize = 4;

/// The most dimensions an `IntRange` supports.
pub const MAX_DIMS: usize = 4;

/// Validates a min/max pair, Lucene's `checkArgs` and `verifyAndEncode`.
fn validate(min: &[i32], max: &[i32]) -> Result<()> {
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
            "IntRange does not support greater than 4 dimensions",
        ));
    }
    for dim in 0..min.len() {
        if min[dim] > max[dim] {
            return Err(Error::illegal_argument(format!(
                "min value ({}) is greater than max value ({})",
                min[dim], max[dim]
            )));
        }
    }
    Ok(())
}

/// Encodes a range, Lucene's `IntRange.encode`: the `min.len()` minima followed
/// by the maxima, each a sortable dimension.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is empty,
/// mismatched, longer than four dimensions, or a minimum exceeds its maximum.
pub fn encode(min: &[i32], max: &[i32]) -> Result<Vec<u8>> {
    validate(min, max)?;
    let mut bytes = vec![0u8; BYTES * 2 * min.len()];
    for dim in 0..min.len() {
        bytes[dim * BYTES..(dim + 1) * BYTES].copy_from_slice(&int_to_sortable_bytes(min[dim]));
        let offset = min.len() * BYTES + dim * BYTES;
        bytes[offset..offset + BYTES].copy_from_slice(&int_to_sortable_bytes(max[dim]));
    }
    Ok(bytes)
}

/// Decodes the minimum of a dimension, Lucene's `IntRange.decodeMin`.
pub fn decode_min(ranges: &[u8], dimension: usize) -> i32 {
    sortable_bytes_to_int(&ranges[dimension * BYTES..dimension * BYTES + BYTES])
}

/// Decodes the maximum of a dimension, Lucene's `IntRange.decodeMax`.
pub fn decode_max(ranges: &[u8], dimension: usize) -> i32 {
    let offset = ranges.len() / 2 + dimension * BYTES;
    sortable_bytes_to_int(&ranges[offset..offset + BYTES])
}

/// Indexable fields for an integer range, Lucene's `IntRange(String, int[], int[])`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn point_indexable_fields(
    name: impl Into<String>,
    min: &[i32],
    max: &[i32],
) -> Result<Vec<Field>> {
    validate(min, max)?;
    let mut values: Vec<String> = min.iter().map(i32::to_string).collect();
    values.extend(max.iter().map(i32::to_string));
    Ok(vec![Field::with_type(
        name,
        values.join(","),
        FieldType::new().set_point_dimensions(2 * min.len(), BYTES),
    )])
}

/// Creates a query matching ranges that intersect the given range, Lucene's
/// `IntRange.newIntersectsQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_intersects_query(
    field: impl Into<String>,
    min: &[i32],
    max: &[i32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Intersects)
}

/// Creates a query matching ranges within the given range, Lucene's
/// `IntRange.newWithinQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_within_query(
    field: impl Into<String>,
    min: &[i32],
    max: &[i32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Within)
}

/// Creates a query matching ranges that contain the given range, Lucene's
/// `IntRange.newContainsQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_contains_query(
    field: impl Into<String>,
    min: &[i32],
    max: &[i32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Contains)
}

/// Creates a query matching ranges that cross the given range — they overlap
/// without being wholly inside it — Lucene's `IntRange.newCrossesQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_crosses_query(
    field: impl Into<String>,
    min: &[i32],
    max: &[i32],
) -> Result<Box<dyn Query>> {
    new_relation_query(field, min, max, QueryType::Crosses)
}

/// Creates a doc-values integer range field, Lucene's
/// `IntRangeDocValuesField`.
///
/// The range is stored as the binary doc value [`encode`] produces, and found
/// with [`new_slow_intersects_query`].
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn doc_values_field(name: impl Into<String>, min: &[i32], max: &[i32]) -> Result<Field> {
    Ok(Field::binary_doc_values(name, &encode(min, max)?))
}

/// Creates a query matching ranges that intersect the given range, answered from
/// the doc values column, Lucene's `IntRangeDocValuesField.newSlowIntersectsQuery`.
///
/// This does not use the index and may be slow; Lucene recommends pairing it
/// with [`new_intersects_query`] in an `IndexOrDocValuesQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the pair is invalid.
pub fn new_slow_intersects_query(
    field: impl Into<String>,
    min: &[i32],
    max: &[i32],
) -> Result<Box<dyn Query>> {
    super::range_doc_values::new_slow_range_query(
        field,
        encode(min, max)?,
        min.len(),
        QueryType::Intersects,
        RangeKind::Int,
    )
}

/// Builds the relational query for a valid range, Lucene's `newRelationQuery`.
fn new_relation_query(
    field: impl Into<String>,
    min: &[i32],
    max: &[i32],
    relation: QueryType,
) -> Result<Box<dyn Query>> {
    let ranges = encode(min, max)?;
    Ok(Box::new(RangeFieldQuery::new(
        field,
        ranges,
        min.len(),
        relation,
        RangeKind::Int,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_encodes_the_minima_then_the_maxima() {
        let bytes = encode(&[1, 2], &[3, 4]).unwrap();
        assert_eq!(decode_min(&bytes, 0), 1);
        assert_eq!(decode_min(&bytes, 1), 2);
        assert_eq!(decode_max(&bytes, 0), 3);
        assert_eq!(decode_max(&bytes, 1), 4);
    }

    #[test]
    fn an_inverted_or_empty_range_is_rejected() {
        assert!(encode(&[5], &[1]).is_err());
        assert!(encode(&[], &[]).is_err());
        assert!(encode(&[1], &[1, 2]).is_err());
        assert!(encode(&[1, 2, 3, 4, 5], &[1, 2, 3, 4, 5]).is_err());
        assert!(encode(&[i32::MIN], &[i32::MAX]).is_ok());
    }

    #[test]
    fn the_factories_describe_the_relation() {
        assert_eq!(
            new_intersects_query("p", &[5], &[10]).unwrap().describe(),
            "p:<ranges:[5 : 10]>"
        );
        assert_eq!(
            new_within_query("p", &[1, 2], &[3, 4]).unwrap().describe(),
            "p:<ranges:[1 : 3] [2 : 4]>"
        );
        assert!(new_contains_query("p", &[5], &[1]).is_err());
    }
}
