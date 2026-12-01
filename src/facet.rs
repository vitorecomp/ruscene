//! Faceted search, Lucene's `org.apache.lucene.facet`.
//!
//! A *facet* is a dimension plus a path of values — Lucene's
//! `FacetField("Author", "Bob")` is dimension `Author`, path `["Bob"]`. This
//! port indexes each facet as one value of a sorted-set doc values field whose
//! name is the dimension, encoded as `dimension \u{1F} path0 \u{1F} path1 …`,
//! exactly Lucene's `SortedSetDocValuesFacetField` layout.
//!
//! [`FacetCounts`] tallies those values across a query's hits. A flat dimension
//! counts each distinct path once per document; a [hierarchical](FacetCounts::from_query)
//! one additionally counts every ancestor path, so `Author/Bob` also counts
//! under its parent and the root.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::Field;
use crate::error::{Error, Result};
use crate::search::{IndexSearcher, Query};

/// The separator between the dimension and each path component.
pub const FACET_SEPARATOR: char = '\u{1F}';

/// An index-time facet: a dimension and a path of values.
///
/// Mirrors Lucene's `FacetField` over a sorted-set doc values field: the field
/// is named after the dimension and its value is the dimension followed by the
/// path components, all joined by [`FACET_SEPARATOR`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacetField {
    dimension: String,
    path: Vec<String>,
}

impl FacetField {
    /// Creates a facet in `dimension` with `path` components, in order.
    pub fn new<I, S>(dimension: impl Into<String>, path: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        FacetField {
            dimension: dimension.into(),
            path: path.into_iter().map(Into::into).collect(),
        }
    }

    /// The dimension this facet belongs to.
    pub fn dimension(&self) -> &str {
        &self.dimension
    }

    /// The path components, outermost first.
    pub fn path(&self) -> &[String] {
        &self.path
    }

    /// The encoded value: the dimension, then each path component joined by
    /// [`FACET_SEPARATOR`].
    pub fn encoded(&self) -> String {
        let mut value = self.dimension.clone();
        for component in &self.path {
            value.push(FACET_SEPARATOR);
            value.push_str(component);
        }
        value
    }

    /// This facet as a sorted-set doc values field, added to a document with
    /// [`crate::document::Document::add`].
    pub fn to_field(&self) -> Field {
        Field::sorted_set(self.dimension.clone(), self.encoded())
    }
}

/// Decodes a facet value into its dimension and path.
fn decode(value: &str) -> (String, Vec<String>) {
    let mut components = value.split(FACET_SEPARATOR);
    let dimension = components.next().unwrap_or_default().to_string();
    let path = components.map(str::to_string).collect();
    (dimension, path)
}

/// One dimension's facet counts, keyed by path.
///
/// Paths are stored as component vectors; the empty vector is the dimension's
/// root and only occurs for [hierarchical](FacetCounts::from_query) counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacetCounts {
    dimension: String,
    counts: BTreeMap<Vec<String>, i64>,
}

impl FacetCounts {
    /// Counts dimension `dimension` across `query`'s hits.
    ///
    /// Each document contributes each of its distinct facet paths once. When
    /// `hierarchical` is set, every proper ancestor of a path is counted too,
    /// down to the empty root path — Lucene's hierarchical roll-up.
    pub fn from_query(
        searcher: &IndexSearcher,
        query: &dyn Query,
        dimension: &str,
        hierarchical: bool,
    ) -> Result<Self> {
        let mut counts: BTreeMap<Vec<String>, i64> = BTreeMap::new();
        for (doc, _) in query.matches(searcher)? {
            let mut seen: BTreeSet<Vec<String>> = BTreeSet::new();
            for value in searcher.reader().sorted_set_doc_values(doc, dimension) {
                let (value_dimension, path) = decode(value);
                if value_dimension != dimension {
                    return Err(Error::corrupt(format!(
                        "facet value {value:?} does not belong to dimension {dimension:?}"
                    )));
                }
                if !seen.insert(path.clone()) {
                    continue;
                }
                *counts.entry(path.clone()).or_insert(0) += 1;
                if hierarchical {
                    for length in 0..path.len() {
                        *counts.entry(path[..length].to_vec()).or_insert(0) += 1;
                    }
                }
            }
        }
        Ok(FacetCounts {
            dimension: dimension.to_string(),
            counts,
        })
    }

    /// The dimension these counts belong to.
    pub fn dimension(&self) -> &str {
        &self.dimension
    }

    /// The count for `path`, or `0` when nothing matched it.
    pub fn count(&self, path: &[&str]) -> i64 {
        let key: Vec<String> = path.iter().map(|component| component.to_string()).collect();
        self.counts.get(&key).copied().unwrap_or(0)
    }

    /// Every counted path with its count, ordered by path.
    pub fn counts(&self) -> &BTreeMap<Vec<String>, i64> {
        &self.counts
    }

    /// The number of counted paths.
    pub fn len(&self) -> usize {
        self.counts.len()
    }

    /// Whether no path was counted.
    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// The `num` most frequent paths directly below `parent`, highest first,
    /// ties broken by path. The parent itself is not a child, and deeper
    /// descendants are excluded.
    pub fn top_children(&self, parent: &[&str], num: usize) -> Vec<(Vec<String>, i64)> {
        let parent: Vec<String> = parent
            .iter()
            .map(|component| component.to_string())
            .collect();
        let mut children: Vec<(Vec<String>, i64)> = self
            .counts
            .iter()
            .filter(|(path, _)| {
                path.len() == parent.len() + 1 && path[..parent.len()] == parent[..]
            })
            .map(|(path, count)| (path.clone(), *count))
            .collect();
        children.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        children.truncate(num);
        children
    }

    /// A summary of `path`: its count, and how many distinct child paths it has.
    ///
    /// Mirrors Lucene's `FacetResult` for one path.
    pub fn result(&self, path: &[&str]) -> FacetResult {
        let parent: Vec<String> = path.iter().map(|component| component.to_string()).collect();
        let child_count = self
            .counts
            .keys()
            .filter(|candidate| {
                candidate.len() == parent.len() + 1 && candidate[..parent.len()] == parent[..]
            })
            .count();
        FacetResult {
            dimension: self.dimension.clone(),
            path: parent.clone(),
            value: self.counts.get(&parent).copied().unwrap_or(0),
            child_count,
        }
    }
}

/// A dimension and path with its aggregate count, Lucene's `FacetResult`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacetResult {
    /// The facet dimension.
    pub dimension: String,
    /// The path this result summarizes.
    pub path: Vec<String>,
    /// The count for the path.
    pub value: i64,
    /// The number of distinct child paths directly below it.
    pub child_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facet_field_encodes_dimension_and_path() {
        let facet = FacetField::new("Author", ["Bob", "BobJr"]);
        assert_eq!(facet.dimension(), "Author");
        assert_eq!(facet.path(), ["Bob", "BobJr"]);
        assert_eq!(facet.encoded(), "Author\u{1F}Bob\u{1F}BobJr");

        let (dimension, path) = decode(&facet.encoded());
        assert_eq!(dimension, "Author");
        assert_eq!(path, vec!["Bob".to_string(), "BobJr".to_string()]);
    }

    #[test]
    fn decode_handles_a_pathless_value() {
        let (dimension, path) = decode("Author");
        assert_eq!(dimension, "Author");
        assert!(path.is_empty());
    }
}
