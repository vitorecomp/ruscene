//! Numeric range faceting, Lucene's `org.apache.lucene.facet.range`.
//!
//! Value faceting (see [`super::facet`]) tallies each distinct value. Range
//! faceting instead counts how many documents fall into caller-defined numeric
//! buckets, computed over the hits of a query using a numeric doc values field.
//!
//! This port provides the common `LongRangeFacetCounts` case: [`LongRange`]
//! labels a half-open or closed interval and [`RangeFacetCounts`] holds the
//! per-label totals.

use std::collections::BTreeMap;

use crate::error::Result;

use super::{IndexSearcher, Query};

/// A labelled numeric interval to count documents into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LongRange {
    label: String,
    min: i64,
    max: i64,
    include_min: bool,
    include_max: bool,
}

impl LongRange {
    /// Creates an inclusive range `[min, max]` with the given label.
    pub fn new(label: impl Into<String>, min: i64, max: i64) -> Self {
        LongRange {
            label: label.into(),
            min,
            max,
            include_min: true,
            include_max: true,
        }
    }

    /// Sets whether each bound is inclusive.
    pub fn with_bounds(mut self, include_min: bool, include_max: bool) -> Self {
        self.include_min = include_min;
        self.include_max = include_max;
        self
    }

    /// The label reported with this range's count.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Whether `value` falls in the range.
    pub fn contains(&self, value: i64) -> bool {
        let lower = if self.include_min {
            value >= self.min
        } else {
            value > self.min
        };
        let upper = if self.include_max {
            value <= self.max
        } else {
            value < self.max
        };
        lower && upper
    }
}

/// Per-range document counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RangeFacetCounts {
    counts: BTreeMap<String, i64>,
    values: i64,
}

impl RangeFacetCounts {
    /// The count for `label`, or `0` if the label is unknown.
    pub fn count(&self, label: &str) -> i64 {
        self.counts.get(label).copied().unwrap_or(0)
    }

    /// Every `(label, count)` pair, ordered by label.
    pub fn counts(&self) -> &BTreeMap<String, i64> {
        &self.counts
    }

    /// The number of documents that had a value for the facet field.
    pub fn values(&self) -> i64 {
        self.values
    }
}

impl IndexSearcher {
    /// Counts `query`'s hits into each of `ranges` by a numeric doc values field.
    ///
    /// Documents without a value for `field` are ignored. Overlapping ranges all
    /// count the documents they contain, as in Lucene.
    pub fn long_range_facet_counts(
        &self,
        query: &dyn Query,
        field: &str,
        ranges: &[LongRange],
    ) -> Result<RangeFacetCounts> {
        let mut counts: BTreeMap<String, i64> = ranges
            .iter()
            .map(|range| (range.label.clone(), 0))
            .collect();
        let mut values = 0i64;
        for (doc, _) in query.matches(self)? {
            let Some(value) = self.reader().numeric_doc_value(doc, field) else {
                continue;
            };
            values += 1;
            for range in ranges {
                if range.contains(value)
                    && let Some(count) = counts.get_mut(&range.label)
                {
                    *count += 1;
                }
            }
        }
        Ok(RangeFacetCounts { counts, values })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_contains_respects_bounds() {
        let closed = LongRange::new("c", 10, 20);
        assert!(closed.contains(10));
        assert!(closed.contains(20));
        assert!(!closed.contains(9));

        let half_open = LongRange::new("h", 10, 20).with_bounds(true, false);
        assert!(half_open.contains(10));
        assert!(!half_open.contains(20));
    }
}
