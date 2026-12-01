//! An indexed binary field for fast range filters, Lucene's `BinaryPoint`.
//!
//! Each dimension is an arbitrary run of raw bytes, and every dimension of a
//! point must be the same length. The value is indexed into a BKD tree, so an
//! exact, range or set query over the raw bytes is answered off the points
//! index. Unlike the numeric and geo point fields there is no order-preserving
//! transform: the bytes are stored as they came, so unsigned byte order is the
//! sort order.
//!
//! A [`Field`] carries its value as a string, so the raw bytes travel as
//! lowercase hex, one comma-separated run per dimension; the segment writer
//! decodes them again on the way into the tree.

use super::field::Field;
use super::field_type::FieldType;
use crate::error::{Error, Result};
use crate::search::{MatchNoDocsQuery, PointInSetQuery, PointRangeQuery, Query};

/// Validates the dimensions of a point, Lucene's `BinaryPoint.getType`.
///
/// Returns the number of bytes per dimension.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the point has no
/// dimensions, a dimension is empty, or the dimensions disagree on their
/// length.
fn check(point: &[&[u8]]) -> Result<usize> {
    if point.is_empty() {
        return Err(Error::illegal_argument("point must not be 0 dimensions"));
    }
    let mut bytes_per_dim = None;
    for dim in point {
        if dim.is_empty() {
            return Err(Error::illegal_argument(
                "point must not have 0-length values",
            ));
        }
        match bytes_per_dim {
            None => bytes_per_dim = Some(dim.len()),
            Some(width) if width != dim.len() => {
                return Err(Error::illegal_argument(format!(
                    "all dimensions must have same bytes length; got {width} and {}",
                    dim.len()
                )));
            }
            Some(_) => {}
        }
    }
    Ok(bytes_per_dim.expect("a non-empty point has at least one dimension"))
}

/// Packs an N-dimensional binary point into one run of bytes, Lucene's
/// `BinaryPoint.pack`.
///
/// The dimensions are concatenated in order, so a point of `d` dimensions of
/// `w` bytes each becomes `d * w` bytes. A one-dimensional point is its own
/// bytes.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the dimensions are
/// invalid; see [`check`].
pub fn pack(point: &[&[u8]]) -> Result<Vec<u8>> {
    let bytes_per_dim = check(point)?;
    if point.len() == 1 {
        return Ok(point[0].to_vec());
    }
    let mut packed = Vec::with_capacity(bytes_per_dim * point.len());
    for dim in point {
        packed.extend_from_slice(dim);
    }
    Ok(packed)
}

/// Lowercase hex of raw bytes, the field value's encoding.
pub fn to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// Decodes a lowercase or uppercase hex string back into bytes.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the string has an odd
/// length or contains a non-hex character.
pub fn decode_hex(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return Err(Error::illegal_argument(format!(
            "hex string has odd length {}",
            text.len()
        )));
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    for start in (0..text.len()).step_by(2) {
        bytes.push(
            u8::from_str_radix(&text[start..start + 2], 16).map_err(|_| {
                Error::illegal_argument(format!("invalid hex byte at {start} in \"{text}\""))
            })?,
        );
    }
    Ok(bytes)
}

/// Indexable fields for a binary point, Lucene's
/// `BinaryPoint(String, byte[]...)`.
///
/// The result is one points field whose value is the hex of each dimension,
/// joined by commas.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the point is invalid;
/// see [`check`].
pub fn point_indexable_fields(name: impl Into<String>, point: &[&[u8]]) -> Result<Vec<Field>> {
    let bytes_per_dim = check(point)?;
    let value = point
        .iter()
        .map(|dim| to_hex(dim))
        .collect::<Vec<_>>()
        .join(",");
    Ok(vec![Field::with_type(
        name,
        value,
        FieldType::binary_point(point.len(), bytes_per_dim),
    )])
}

/// Creates a query matching an exact binary value, Lucene's
/// `BinaryPoint.newExactQuery`.
///
/// This is for a one-dimensional point; a multi-dimensional one is a range
/// query over [`new_range_query_dims`].
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the field name is
/// empty.
pub fn new_exact_query(field: impl Into<String>, value: &[u8]) -> Result<Box<dyn Query>> {
    new_range_query(field, value, value)
}

/// Creates a range query over one-dimensional binary values, Lucene's
/// `BinaryPoint.newRangeQuery(String, byte[], byte[])`.
///
/// The range is inclusive.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the field name is
/// empty or the bounds differ in length.
pub fn new_range_query(
    field: impl Into<String>,
    lower_value: &[u8],
    upper_value: &[u8],
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if field.is_empty() {
        return Err(Error::illegal_argument("field must not be null"));
    }
    if lower_value.len() != upper_value.len() {
        return Err(Error::illegal_argument(format!(
            "lowerValue.length ({}) must equal upperValue.length ({})",
            lower_value.len(),
            upper_value.len()
        )));
    }
    Ok(Box::new(PointRangeQuery::new(
        field,
        1,
        lower_value.to_vec(),
        upper_value.to_vec(),
    )))
}

/// Creates a range query over N-dimensional binary values, Lucene's
/// `BinaryPoint.newRangeQuery(String, byte[][], byte[][])`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the field name is
/// empty, the two points disagree on their number of dimensions, or either
/// point is invalid; see [`check`].
pub fn new_range_query_dims(
    field: impl Into<String>,
    lower_value: &[&[u8]],
    upper_value: &[&[u8]],
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if field.is_empty() {
        return Err(Error::illegal_argument("field must not be null"));
    }
    if lower_value.len() != upper_value.len() {
        return Err(Error::illegal_argument(format!(
            "lowerValue.length ({}) must equal upperValue.length ({})",
            lower_value.len(),
            upper_value.len()
        )));
    }
    let lower = pack(lower_value)?;
    let upper = pack(upper_value)?;
    Ok(Box::new(PointRangeQuery::new(
        field,
        lower_value.len(),
        lower,
        upper,
    )))
}

/// Creates a query matching any of a set of one-dimensional binary values,
/// Lucene's `BinaryPoint.newSetQuery`.
///
/// An empty set matches nothing, Lucene's `MatchNoDocsQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the values disagree on
/// their length.
pub fn new_set_query(field: impl Into<String>, values: &[&[u8]]) -> Result<Box<dyn Query>> {
    if values.is_empty() {
        return Ok(Box::new(MatchNoDocsQuery));
    }
    let bytes_per_dim = values[0].len();
    for value in values {
        if value.len() != bytes_per_dim {
            return Err(Error::illegal_argument(format!(
                "all byte[] must be the same length, but saw {bytes_per_dim} and {}",
                value.len()
            )));
        }
    }
    // PointInSetQuery orders the packed points itself; the `BTreeSet` it builds
    // also dedupes, which Lucene's `PointInSetQuery` does internally too.
    Ok(Box::new(PointInSetQuery::new(
        field,
        values.iter().map(|value| value.to_vec()),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_dimension_packs_to_its_own_bytes() {
        assert_eq!(pack(&[&[1, 2, 3]]).unwrap(), vec![1, 2, 3]);
    }

    #[test]
    fn several_dimensions_concatenate_in_order() {
        assert_eq!(
            pack(&[&[1, 2], &[3, 4], &[5, 6]]).unwrap(),
            vec![1, 2, 3, 4, 5, 6]
        );
    }

    #[test]
    fn invalid_points_are_rejected() {
        assert!(pack(&[]).is_err());
        assert!(pack(&[&[]]).is_err());
        assert!(pack(&[&[1, 2], &[3]]).is_err());
        assert!(pack(&[&[1], &[2, 3]]).is_err());
    }

    #[test]
    fn hex_round_trips() {
        let bytes = [0x00, 0x0f, 0xf0, 0xff];
        assert_eq!(to_hex(&bytes), "000ff0ff");
        assert_eq!(decode_hex("000ff0ff").unwrap(), bytes);
        assert_eq!(decode_hex("000FF0FF").unwrap(), bytes);
        assert!(decode_hex("abc").is_err());
        assert!(decode_hex("zz").is_err());
    }

    #[test]
    fn a_field_carries_the_hex_of_each_dimension() {
        let fields = point_indexable_fields("p", &[&[0xde, 0xad], &[0xbe, 0xef]]).unwrap();
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].value(), "dead,beef");
        let ty = fields[0].field_type();
        assert_eq!(ty.point_num_dims(), 2);
        assert_eq!(ty.point_bytes_per_dim(), 2);
        assert!(ty.points_are_binary());
    }

    #[test]
    fn the_factories_describe_their_bounds() {
        assert_eq!(
            new_exact_query("p", &[1, 2]).unwrap().describe(),
            "p:[0102 TO 0102]"
        );
        assert_eq!(
            new_range_query("p", &[1], &[9]).unwrap().describe(),
            "p:[01 TO 09]"
        );
        assert!(new_range_query("p", &[1], &[9, 9]).is_err());
        assert!(new_exact_query("", &[1]).is_err());
        assert_eq!(
            new_range_query_dims("p", &[&[1], &[2]], &[&[3], &[4]])
                .unwrap()
                .describe(),
            "p:[0102 TO 0304]"
        );
    }

    #[test]
    fn an_empty_set_matches_nothing() {
        let query = new_set_query("p", &[]).unwrap();
        assert_eq!(query.describe(), "<no docs>");
        assert!(new_set_query("p", &[&[1], &[2, 3]]).is_err());
    }
}
