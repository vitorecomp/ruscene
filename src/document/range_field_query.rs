//! The query behind the `RangeField` types, Lucene's `RangeFieldQuery`.
//!
//! A range field stores each dimension as a min/max pair, so a document's value
//! is `2 * num_dims` packed dimensions: the minima first, then the maxima. This
//! query decides, per cell of the BKD tree and per point inside a leaf, how the
//! stored ranges relate to the query's own range under one of four relations:
//! [`QueryType::Intersects`] (the ranges overlap), [`QueryType::Within`] (the
//! stored range is inside the query), [`QueryType::Contains`] (the stored range
//! contains the query) and [`QueryType::Crosses`] (they overlap without either
//! containing the other).

use std::cmp::Ordering;

use crate::error::{Error, Result};
use crate::index::point_values::Relation;
use crate::search::{IndexSearcher, Query};
use crate::util::bkd::IntersectVisitor;
use crate::util::numeric::{
    sortable_bytes_to_double, sortable_bytes_to_float, sortable_bytes_to_int,
    sortable_bytes_to_long,
};

/// The relation a range query searches by, Lucene's
/// `RangeFieldQuery.QueryType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryType {
    /// Matches ranges that intersect the query range.
    Intersects,
    /// Matches ranges that are within the query range.
    Within,
    /// Matches ranges that contain the query range.
    Contains,
    /// Matches ranges that cross the query range: they overlap without either
    /// containing the other.
    Crosses,
}

/// Which numeric width a range query's dimensions carry, used to decode a
/// dimension for [`Query::describe`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeKind {
    /// Four-byte integers, `IntRange`.
    Int,
    /// Eight-byte integers, `LongRange`.
    Long,
    /// Four-byte floats, `FloatRange`.
    Float,
    /// Eight-byte floats, `DoubleRange`.
    Double,
}

/// The unsigned byte comparison of `width` bytes of `a` at `a_offset` against
/// `b` at `b_offset`, Lucene's `ArrayUtil.ByteArrayComparator`.
fn compare(a: &[u8], a_offset: usize, b: &[u8], b_offset: usize, width: usize) -> Ordering {
    a[a_offset..a_offset + width].cmp(&b[b_offset..b_offset + width])
}

/// The inclusive bounds of dimension `dim` inside a range field's packed value:
/// its minimum at `min_offset` and its maximum at `max_offset`, which is one
/// block of dimensions past the minima.
fn bounds(num_dims: usize, bytes_per_dim: usize, dim: usize) -> (usize, usize) {
    let min_offset = dim * bytes_per_dim;
    (min_offset, min_offset + bytes_per_dim * num_dims)
}

impl QueryType {
    /// How one dimension of a cell relates to the query, Lucene's per-dimension
    /// `compare`.
    fn compare_dim(
        self,
        query: &[u8],
        min: &[u8],
        max: &[u8],
        num_dims: usize,
        bytes_per_dim: usize,
        dim: usize,
    ) -> Relation {
        let (min_offset, max_offset) = bounds(num_dims, bytes_per_dim, dim);
        match self {
            QueryType::Intersects => {
                if compare(query, max_offset, min, min_offset, bytes_per_dim) == Ordering::Less
                    || compare(query, min_offset, max, max_offset, bytes_per_dim)
                        == Ordering::Greater
                {
                    Relation::CellOutsideQuery
                } else if compare(query, max_offset, max, min_offset, bytes_per_dim)
                    != Ordering::Less
                    && compare(query, min_offset, min, max_offset, bytes_per_dim)
                        != Ordering::Greater
                {
                    Relation::CellInsideQuery
                } else {
                    Relation::CellCrossesQuery
                }
            }
            QueryType::Within => {
                if compare(query, max_offset, min, max_offset, bytes_per_dim) == Ordering::Less
                    || compare(query, min_offset, max, min_offset, bytes_per_dim)
                        == Ordering::Greater
                {
                    Relation::CellOutsideQuery
                } else if compare(query, max_offset, max, max_offset, bytes_per_dim)
                    != Ordering::Less
                    && compare(query, min_offset, min, min_offset, bytes_per_dim)
                        != Ordering::Greater
                {
                    Relation::CellInsideQuery
                } else {
                    Relation::CellCrossesQuery
                }
            }
            QueryType::Contains => {
                if compare(query, max_offset, max, max_offset, bytes_per_dim) == Ordering::Greater
                    || compare(query, min_offset, min, min_offset, bytes_per_dim) == Ordering::Less
                {
                    Relation::CellOutsideQuery
                } else if compare(query, max_offset, min, max_offset, bytes_per_dim)
                    != Ordering::Greater
                    && compare(query, min_offset, max, min_offset, bytes_per_dim) != Ordering::Less
                {
                    Relation::CellInsideQuery
                } else {
                    Relation::CellCrossesQuery
                }
            }
            // Crosses has no per-dimension form, Lucene's
            // `UnsupportedOperationException`; its multi-dimension form folds
            // Intersects and Within.
            QueryType::Crosses => unreachable!("Crosses has no per-dimension relation"),
        }
    }

    /// How a cell relates to the query, Lucene's multi-dimension `compare`.
    pub fn compare(
        self,
        query: &[u8],
        min: &[u8],
        max: &[u8],
        num_dims: usize,
        bytes_per_dim: usize,
    ) -> Relation {
        if self == QueryType::Crosses {
            let intersects =
                QueryType::Intersects.compare(query, min, max, num_dims, bytes_per_dim);
            if intersects == Relation::CellOutsideQuery {
                return Relation::CellOutsideQuery;
            }
            let within = QueryType::Within.compare(query, min, max, num_dims, bytes_per_dim);
            if within == Relation::CellInsideQuery {
                return Relation::CellOutsideQuery;
            }
            if intersects == Relation::CellInsideQuery && within == Relation::CellOutsideQuery {
                return Relation::CellInsideQuery;
            }
            return Relation::CellCrossesQuery;
        }

        let mut inside = true;
        for dim in 0..num_dims {
            let relation = self.compare_dim(query, min, max, num_dims, bytes_per_dim, dim);
            match relation {
                Relation::CellOutsideQuery => return Relation::CellOutsideQuery,
                Relation::CellInsideQuery => {}
                Relation::CellCrossesQuery => inside = false,
            }
        }
        if inside {
            Relation::CellInsideQuery
        } else {
            Relation::CellCrossesQuery
        }
    }

    /// Whether one dimension of a stored range matches, Lucene's
    /// per-dimension `matches`.
    fn matches_dim(
        self,
        query: &[u8],
        packed: &[u8],
        num_dims: usize,
        bytes_per_dim: usize,
        dim: usize,
    ) -> bool {
        let (min_offset, max_offset) = bounds(num_dims, bytes_per_dim, dim);
        match self {
            QueryType::Intersects => {
                compare(query, max_offset, packed, min_offset, bytes_per_dim) != Ordering::Less
                    && compare(query, min_offset, packed, max_offset, bytes_per_dim)
                        != Ordering::Greater
            }
            QueryType::Within => {
                compare(query, min_offset, packed, min_offset, bytes_per_dim) != Ordering::Greater
                    && compare(query, max_offset, packed, max_offset, bytes_per_dim)
                        != Ordering::Less
            }
            QueryType::Contains => {
                compare(query, min_offset, packed, min_offset, bytes_per_dim) != Ordering::Less
                    && compare(query, max_offset, packed, max_offset, bytes_per_dim)
                        != Ordering::Greater
            }
            QueryType::Crosses => unreachable!("Crosses has no per-dimension match"),
        }
    }

    /// Whether a stored range matches the query, Lucene's multi-dimension
    /// `matches`.
    pub fn matches(
        self,
        query: &[u8],
        packed: &[u8],
        num_dims: usize,
        bytes_per_dim: usize,
    ) -> bool {
        if self == QueryType::Crosses {
            return QueryType::Intersects.matches(query, packed, num_dims, bytes_per_dim)
                && !QueryType::Within.matches(query, packed, num_dims, bytes_per_dim);
        }
        (0..num_dims).all(|dim| self.matches_dim(query, packed, num_dims, bytes_per_dim, dim))
    }
}

/// Matches documents whose range field relates to a query range, Lucene's
/// `RangeFieldQuery`.
///
/// The stored value is `2 * num_dims` packed dimensions — the minima first,
/// then the maxima — and [`Query::matches`] answers through the BKD tree. A
/// field whose dimension count is not `num_dims` is an error, Lucene's
/// `checkFieldInfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeFieldQuery {
    field: String,
    query_type: QueryType,
    num_dims: usize,
    ranges: Vec<u8>,
    bytes_per_dim: usize,
    kind: RangeKind,
}

impl RangeFieldQuery {
    /// Creates a query over an already encoded range, Lucene's
    /// `RangeFieldQuery(String, byte[], int, QueryType)`.
    ///
    /// `ranges` holds `num_dims` minima followed by `num_dims` maxima, each a
    /// sortable dimension of the same width.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when `field` is empty,
    /// `num_dims` is zero or greater than four, or `ranges` does not hold a
    /// whole number of dimensions.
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
        let bytes_per_dim = ranges.len() / (2 * num_dims);
        Ok(RangeFieldQuery {
            field,
            query_type,
            num_dims,
            ranges,
            bytes_per_dim,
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

    /// The encoded range: the `num_dims` minima then the `num_dims` maxima.
    pub fn ranges(&self) -> &[u8] {
        &self.ranges
    }

    /// The bytes per dimension.
    pub fn bytes_per_dim(&self) -> usize {
        self.bytes_per_dim
    }

    /// The human-readable `[min : max]` of one dimension.
    fn describe_dim(&self, dim: usize) -> String {
        let (min_offset, max_offset) = bounds(self.num_dims, self.bytes_per_dim, dim);
        let width = self.bytes_per_dim;
        let (min, max) = (
            &self.ranges[min_offset..min_offset + width],
            &self.ranges[max_offset..max_offset + width],
        );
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

/// Collects the documents a range query accepts as it walks the tree.
struct RangeVisitor<'a> {
    query: &'a RangeFieldQuery,
    results: &'a mut Vec<(i32, f32)>,
}

impl IntersectVisitor for RangeVisitor<'_> {
    fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation {
        self.query.query_type.compare(
            &self.query.ranges,
            min,
            max,
            self.query.num_dims,
            self.query.bytes_per_dim,
        )
    }

    fn visit_doc(&mut self, doc: i32) {
        // A cell the relation reported inside holds only matching ranges.
        self.results.push((doc, 1.0));
    }

    fn visit_point(&mut self, doc: i32, packed_value: &[u8]) {
        if self.query.query_type.matches(
            &self.query.ranges,
            packed_value,
            self.query.num_dims,
            self.query.bytes_per_dim,
        ) {
            self.results.push((doc, 1.0));
        }
    }
}

impl Query for RangeFieldQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        // A segment with no points for the field contributes nothing, Lucene's
        // `getPointValues` returning null.
        let Some(config) = reader.points_config(&self.field) else {
            return Ok(Vec::new());
        };
        if config.num_dims / 2 != self.num_dims {
            return Err(Error::illegal_argument(format!(
                "field=\"{}\" was indexed with numDims={} but this query has numDims={}",
                self.field,
                config.num_dims / 2,
                self.num_dims
            )));
        }
        let mut results = Vec::new();
        let mut visitor = RangeVisitor {
            query: self,
            results: &mut results,
        };
        reader.points_intersect_visitor(&self.field, &mut visitor);
        results.sort_unstable_by_key(|&(doc, _)| doc);
        results.dedup_by_key(|(doc, _)| *doc);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::numeric::{double_to_sortable_bytes, int_to_sortable_bytes};

    /// The packed ranges of a one-dimensional int query range.
    fn int_range(min: i32, max: i32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&int_to_sortable_bytes(min));
        bytes.extend_from_slice(&int_to_sortable_bytes(max));
        bytes
    }

    #[test]
    fn a_single_dimension_range_relation_is_exact() {
        let query = int_range(5, 10);
        let cases = [
            // value, intersects, within, contains, crosses
            (int_range(1, 3), false, false, false, false),
            (int_range(1, 5), true, false, false, true),
            (int_range(7, 8), true, true, false, false),
            (int_range(5, 10), true, true, true, false),
            // A value that contains the query is not wholly inside it, so it
            // crosses, exactly Lucene's "complement of within and disjoint".
            (int_range(1, 20), true, false, true, true),
            (int_range(10, 20), true, false, false, true),
            (int_range(11, 20), false, false, false, false),
        ];
        for (value, intersects, within, contains, crosses) in cases {
            let matches = |query_type| QueryType::matches(query_type, &query, &value, 1, 4);
            assert_eq!(
                matches(QueryType::Intersects),
                intersects,
                "intersects {value:?}"
            );
            assert_eq!(matches(QueryType::Within), within, "within {value:?}");
            assert_eq!(matches(QueryType::Contains), contains, "contains {value:?}");
            assert_eq!(matches(QueryType::Crosses), crosses, "crosses {value:?}");
        }
    }

    #[test]
    fn crosses_is_the_complement_of_within_over_intersects() {
        let query = int_range(5, 10);
        for (min, max) in [(1, 3), (1, 5), (7, 8), (1, 20), (10, 20)] {
            let value = int_range(min, max);
            let intersects = QueryType::Intersects.matches(&query, &value, 1, 4);
            let within = QueryType::Within.matches(&query, &value, 1, 4);
            let crosses = QueryType::Crosses.matches(&query, &value, 1, 4);
            assert_eq!(crosses, intersects && !within);
        }
    }

    #[test]
    fn a_two_dimension_box_requires_every_dimension_to_match() {
        // A 2-D box [5,10] x [5,10]: a box inside it matches, one sticking out
        // in a single dimension does not.
        let query = [
            int_to_sortable_bytes(5).as_slice(),
            int_to_sortable_bytes(5).as_slice(),
            int_to_sortable_bytes(10).as_slice(),
            int_to_sortable_bytes(10).as_slice(),
        ]
        .concat();
        let inside = [
            int_to_sortable_bytes(6).as_slice(),
            int_to_sortable_bytes(6).as_slice(),
            int_to_sortable_bytes(8).as_slice(),
            int_to_sortable_bytes(8).as_slice(),
        ]
        .concat();
        assert!(QueryType::Within.matches(&query, &inside, 2, 4));
        let sticking_out = [
            int_to_sortable_bytes(6).as_slice(),
            int_to_sortable_bytes(1).as_slice(),
            int_to_sortable_bytes(8).as_slice(),
            int_to_sortable_bytes(20).as_slice(),
        ]
        .concat();
        assert!(!QueryType::Within.matches(&query, &sticking_out, 2, 4));
        assert!(QueryType::Intersects.matches(&query, &sticking_out, 2, 4));
    }

    #[test]
    fn the_constructor_rejects_bad_arguments() {
        let ranges = int_range(1, 2);
        assert!(
            RangeFieldQuery::new("", ranges.clone(), 1, QueryType::Intersects, RangeKind::Int)
                .is_err()
        );
        assert!(
            RangeFieldQuery::new(
                "p",
                ranges.clone(),
                0,
                QueryType::Intersects,
                RangeKind::Int
            )
            .is_err()
        );
        assert!(
            RangeFieldQuery::new(
                "p",
                ranges.clone(),
                5,
                QueryType::Intersects,
                RangeKind::Int
            )
            .is_err()
        );
        assert!(
            RangeFieldQuery::new("p", Vec::new(), 1, QueryType::Intersects, RangeKind::Int)
                .is_err()
        );
        // Five bytes cannot hold a whole number of four-byte dimensions.
        assert!(
            RangeFieldQuery::new("p", vec![0; 5], 1, QueryType::Intersects, RangeKind::Int)
                .is_err()
        );
        assert!(
            RangeFieldQuery::new("p", ranges, 1, QueryType::Intersects, RangeKind::Int).is_ok()
        );
    }

    #[test]
    fn the_description_decodes_each_dimension() {
        let query = RangeFieldQuery::new(
            "p",
            int_range(5, 10),
            1,
            QueryType::Intersects,
            RangeKind::Int,
        )
        .unwrap();
        assert_eq!(query.describe(), "p:<ranges:[5 : 10]>");
    }

    #[test]
    fn a_double_description_decodes_through_its_bits() {
        let mut ranges = Vec::new();
        ranges.extend_from_slice(&double_to_sortable_bytes(1.5));
        ranges.extend_from_slice(&double_to_sortable_bytes(2.0));
        let query =
            RangeFieldQuery::new("p", ranges, 1, QueryType::Within, RangeKind::Double).unwrap();
        assert_eq!(query.describe(), "p:<ranges:[1.5 : 2]>");
    }
}
