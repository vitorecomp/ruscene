//! Faceting: counting values of a sorted doc values field across a result set.
//!
//! Lucene's `facets` package computes counts and other aggregates per value.
//! This port provides the common case — value counts — by scanning the hits of
//! a query and tallying a sorted doc values field.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::Result;

use super::{IndexSearcher, Query};

/// Per-value counts for one sorted doc values field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FacetCounts {
    counts: BTreeMap<String, i64>,
}

impl FacetCounts {
    /// The count for `value`, or `0` if the value never occurred.
    pub fn count(&self, value: &str) -> i64 {
        self.counts.get(value).copied().unwrap_or(0)
    }

    /// Every `(value, count)` pair, ordered by value.
    pub fn counts(&self) -> &BTreeMap<String, i64> {
        &self.counts
    }

    /// The number of distinct values that occurred.
    pub fn len(&self) -> usize {
        self.counts.len()
    }

    /// Whether no value occurred.
    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// The `n` most frequent values, highest count first, ties broken by value.
    pub fn top(&self, n: usize) -> Vec<(&str, i64)> {
        let mut pairs: Vec<(&str, i64)> = self
            .counts
            .iter()
            .map(|(value, count)| (value.as_str(), *count))
            .collect();
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        pairs.truncate(n);
        pairs
    }

    fn tally(&mut self, value: &str) {
        *self.counts.entry(value.to_string()).or_insert(0) += 1;
    }
}

impl IndexSearcher {
    /// Counts the values of a sorted doc values `field` across `query`'s hits.
    pub fn facet_counts(&self, query: &dyn Query, field: &str) -> Result<FacetCounts> {
        let mut counts = FacetCounts::default();
        for (doc, _) in query.matches(self)? {
            if let Some(value) = self.reader().sorted_doc_value(doc, field) {
                counts.tally(value);
            }
        }
        Ok(counts)
    }

    /// Counts the values of a sorted-set doc values `field` across the hits.
    ///
    /// A document contributes each of its distinct values at most once, matching
    /// Lucene's `SortedSetDocValuesFacetCounts`.
    pub fn sorted_set_facet_counts(&self, query: &dyn Query, field: &str) -> Result<FacetCounts> {
        let mut counts = FacetCounts::default();
        for (doc, _) in query.matches(self)? {
            let values: BTreeSet<&str> = self
                .reader()
                .sorted_set_doc_values(doc, field)
                .into_iter()
                .collect();
            for value in values {
                counts.tally(value);
            }
        }
        Ok(counts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_orders_by_count_then_value() {
        let mut counts = FacetCounts::default();
        counts.tally("b");
        counts.tally("a");
        counts.tally("b");
        counts.tally("c");
        counts.tally("b");
        counts.tally("a");

        assert_eq!(counts.count("b"), 3);
        assert_eq!(counts.count("missing"), 0);
        assert_eq!(counts.top(2), vec![("b", 3), ("a", 2)]);
    }
}
