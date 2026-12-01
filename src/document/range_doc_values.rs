//! Doc-values queries over range fields, Lucene's `BinaryRangeFieldRangeQuery`.
//!
//! A range can also be stored as a binary doc value instead of a points field
//! (see [`int_range`](super::int_range)'s `doc_values_field` and its siblings).
//! The query here answers by reading each document's packed range and asking
//! [`QueryType::matches`] whether it relates to the query range, which is why
//! Lucene names it "slow" and recommends pairing it with the indexed query in
//! an `IndexOrDocValuesQuery`.
//!
//! Only [`QueryType::Intersects`] is accepted, as in Lucene: the other relations
//! have no doc-values implementation there, and a query that asked for one
//! throws rather than answering wrongly.

use super::range_field_query::{QueryType, RangeKind};
use crate::error::{Error, Result};
use crate::search::{IndexSearcher, Query};
use crate::util::numeric::{
    sortable_bytes_to_double, sortable_bytes_to_float, sortable_bytes_to_int,
    sortable_bytes_to_long,
};

/// Matches documents whose stored range relates to a query range, Lucene's
/// `BinaryRangeFieldRangeQuery`.
///
/// The stored value is `2 * num_dims` packed dimensions — the minima first, then
/// the maxima — and [`Query::matches`] reads it from the binary doc values
/// column. A document with no value for the field does not match, and a stored
/// value that is present but not exactly `2 * num_dims * bytes_per_dim` bytes is
/// an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeDocValuesQuery {
    field: String,
    query_type: QueryType,
    num_dims: usize,
    bytes_per_dim: usize,
    ranges: Vec<u8>,
    kind: RangeKind,
}

impl RangeDocValuesQuery {
    /// Creates a query over an already encoded range, Lucene's
    /// `BinaryRangeFieldRangeQuery`.
    ///
    /// `ranges` holds `num_dims` minima followed by `num_dims` maxima, each a
    /// sortable dimension of the same width.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `field` is empty, `num_dims` is
    /// zero or greater than four, `ranges` does not hold a whole number of
    /// dimensions, or `query_type` is not [`QueryType::Intersects`].
    pub fn new(
        field: impl Into<String>,
        ranges: Vec<u8>,
        num_dims: usize,
        query_type: QueryType,
        kind: RangeKind,
    ) -> Result<Self> {
        let field = field.into();
        if field.is_empty() {
            return Err(Error::illegal_argument("field must not be null"));
        }
        if num_dims == 0 {
            return Err(Error::illegal_argument(
                "dimension size cannot be zero or less",
            ));
        }
        if num_dims > 4 {
            return Err(Error::illegal_argument(
                "dimension size cannot be greater than 4",
            ));
        }
        if ranges.is_empty() {
            return Err(Error::illegal_argument(
                "encoded ranges cannot be null or empty",
            ));
        }
        if !ranges.len().is_multiple_of(2 * num_dims) {
            return Err(Error::illegal_argument(
                "encoded ranges must hold a whole number of dimensions",
            ));
        }
        if query_type != QueryType::Intersects {
            return Err(Error::illegal_argument(
                "INTERSECTS is the only query type supported for this field type right now",
            ));
        }
        let bytes_per_dim = ranges.len() / (2 * num_dims);
        Ok(RangeDocValuesQuery {
            field,
            query_type,
            num_dims,
            bytes_per_dim,
            ranges,
            kind,
        })
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The relation being searched by.
    pub fn query_type(&self) -> QueryType {
        self.query_type
    }

    /// The number of range dimensions.
    pub fn num_dims(&self) -> usize {
        self.num_dims
    }

    /// The bytes per dimension.
    pub fn bytes_per_dim(&self) -> usize {
        self.bytes_per_dim
    }

    /// The encoded range: the `num_dims` minima then the `num_dims` maxima.
    pub fn ranges(&self) -> &[u8] {
        &self.ranges
    }

    /// The human-readable `[min : max]` of one dimension.
    fn describe_dim(&self, dim: usize) -> String {
        let width = self.bytes_per_dim;
        let min = &self.ranges[dim * width..(dim + 1) * width];
        let max_start = self.num_dims * width + dim * width;
        let max = &self.ranges[max_start..max_start + width];
        match self.kind {
            RangeKind::Int => format!(
                "[{} : {}]",
                sortable_bytes_to_int(min),
                sortable_bytes_to_int(max)
            ),
            RangeKind::Long => format!(
                "[{} : {}]",
                sortable_bytes_to_long(min),
                sortable_bytes_to_long(max)
            ),
            RangeKind::Float => format!(
                "[{} : {}]",
                sortable_bytes_to_float(min),
                sortable_bytes_to_float(max)
            ),
            RangeKind::Double => format!(
                "[{} : {}]",
                sortable_bytes_to_double(min),
                sortable_bytes_to_double(max)
            ),
        }
    }
}

impl Query for RangeDocValuesQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let expected = 2 * self.num_dims * self.bytes_per_dim;
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            // A document without the field, or one that is deleted, has no
            // stored range, Lucene's `advanceExact` returning false.
            let Some(packed) = reader.binary_doc_value(doc, &self.field) else {
                continue;
            };
            if packed.is_empty() {
                continue;
            }
            if packed.len() != expected {
                return Err(Error::illegal_argument(format!(
                    "field=\"{}\" was indexed with a {}-byte range but this query expects {}",
                    self.field,
                    packed.len(),
                    expected
                )));
            }
            if self
                .query_type
                .matches(&self.ranges, packed, self.num_dims, self.bytes_per_dim)
            {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        let mut description = format!("{}:<ranges:{}", self.field, self.describe_dim(0));
        for dim in 1..self.num_dims {
            description.push(' ');
            description.push_str(&self.describe_dim(dim));
        }
        description.push('>');
        description
    }
}

/// Creates a doc-values query over an encoded range, Lucene's
/// `IntRangeDocValuesField.newSlowRangeQuery` and its siblings.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] under the same conditions as
/// [`RangeDocValuesQuery::new`].
pub fn new_slow_range_query(
    field: impl Into<String>,
    ranges: Vec<u8>,
    num_dims: usize,
    query_type: QueryType,
    kind: RangeKind,
) -> Result<Box<dyn Query>> {
    Ok(Box::new(RangeDocValuesQuery::new(
        field, ranges, num_dims, query_type, kind,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::numeric::int_to_sortable_bytes;

    /// The packed ranges of a one-dimensional int query range.
    fn int_range(min: i32, max: i32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&int_to_sortable_bytes(min));
        bytes.extend_from_slice(&int_to_sortable_bytes(max));
        bytes
    }

    #[test]
    fn a_query_over_an_encoded_range_reports_its_parts() {
        let query = RangeDocValuesQuery::new(
            "age",
            int_range(5, 10),
            1,
            QueryType::Intersects,
            RangeKind::Int,
        )
        .unwrap();
        assert_eq!(query.field(), "age");
        assert_eq!(query.num_dims(), 1);
        assert_eq!(query.bytes_per_dim(), 4);
        assert_eq!(query.ranges().len(), 8);
        assert_eq!(query.describe(), "age:<ranges:[5 : 10]>");
    }

    #[test]
    fn only_intersects_is_accepted() {
        assert!(
            RangeDocValuesQuery::new(
                "age",
                int_range(5, 10),
                1,
                QueryType::Within,
                RangeKind::Int
            )
            .is_err()
        );
        assert!(
            RangeDocValuesQuery::new(
                "age",
                int_range(5, 10),
                1,
                QueryType::Intersects,
                RangeKind::Int
            )
            .is_ok()
        );
    }

    #[test]
    fn an_empty_or_mismatched_range_is_rejected() {
        assert!(
            RangeDocValuesQuery::new(
                "",
                int_range(5, 10),
                1,
                QueryType::Intersects,
                RangeKind::Int
            )
            .is_err()
        );
        assert!(
            RangeDocValuesQuery::new("age", Vec::new(), 1, QueryType::Intersects, RangeKind::Int)
                .is_err()
        );
        // Eight bytes cannot be split into three whole four-byte dimensions.
        assert!(
            RangeDocValuesQuery::new(
                "age",
                int_range(5, 10),
                3,
                QueryType::Intersects,
                RangeKind::Int
            )
            .is_err()
        );
        assert!(
            RangeDocValuesQuery::new(
                "age",
                int_range(5, 10),
                0,
                QueryType::Intersects,
                RangeKind::Int
            )
            .is_err()
        );
    }
}
