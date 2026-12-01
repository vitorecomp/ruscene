//! Grouping search results, Lucene's `org.apache.lucene.search.grouping`.
//!
//! [`GroupingSearch`] evaluates a query and buckets the hits by a sorted
//! doc-values field, returning each group's best documents. It mirrors Lucene's
//! `GroupingSearch` over a term group selector: groups are ordered by their best
//! document's score (group sort omitted), and within a group the documents keep
//! score order.

use std::collections::BTreeMap;

use crate::error::Result;

use super::{IndexSearcher, Query, ScoreDoc, TopDocs};

/// A group's accumulator: total hits, best score, and its documents.
type GroupBucket = (i64, f32, Vec<ScoreDoc>);

/// One group of results, keyed by a shared sorted doc-values value.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupedTopDocs {
    /// The group's key: the `group_field` value its documents share, or `None`
    /// for documents that have no value for the field.
    pub group_value: Option<String>,
    /// The number of matching documents in the group (before truncation).
    pub total_hits: i64,
    /// The highest score in the group.
    pub max_score: f32,
    /// The group's best documents, best first, at most
    /// [`top_hits_per_group`](GroupingSearch::top_hits_per_group) of them.
    pub top_docs: TopDocs,
}

impl GroupedTopDocs {
    /// The group's returned document ids, best first.
    pub fn doc_ids(&self) -> Vec<i32> {
        self.top_docs.doc_ids()
    }
}

/// The groups a [`GroupingSearch`] returned.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TopGroups {
    /// The total number of matching documents across every group.
    pub total_hits: i64,
    /// The number of distinct groups that matched.
    pub total_groups: usize,
    /// The requested groups, best first.
    pub groups: Vec<GroupedTopDocs>,
}

impl TopGroups {
    /// The number of groups returned.
    pub fn len(&self) -> usize {
        self.groups.len()
    }

    /// Whether no group was returned.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

/// Groups a query's hits by a sorted doc-values field.
///
/// Mirrors Lucene's `GroupingSearch`. Construct one with the group field, then
/// [`search`](GroupingSearch::search). Defaults match Lucene: one document per
/// group, no group offset, and every group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupingSearch {
    group_field: String,
    group_offset: usize,
    group_limit: usize,
    top_hits_per_group: usize,
}

impl GroupingSearch {
    /// Creates a grouping search over `group_field`, a sorted doc-values field.
    pub fn new(group_field: impl Into<String>) -> Self {
        GroupingSearch {
            group_field: group_field.into(),
            group_offset: 0,
            group_limit: 0,
            top_hits_per_group: 1,
        }
    }

    /// Sets how many documents to keep per group (default `1`).
    pub fn with_top_hits_per_group(mut self, count: usize) -> Self {
        self.top_hits_per_group = count;
        self
    }

    /// Sets how many top groups to skip before returning results (default `0`).
    pub fn with_group_offset(mut self, offset: usize) -> Self {
        self.group_offset = offset;
        self
    }

    /// Sets how many groups to return; `0` (the default) means every group.
    pub fn with_group_limit(mut self, limit: usize) -> Self {
        self.group_limit = limit;
        self
    }

    /// The sorted doc-values field the hits are grouped by.
    pub fn group_field(&self) -> &str {
        &self.group_field
    }

    /// The number of documents kept per group.
    pub fn top_hits_per_group(&self) -> usize {
        self.top_hits_per_group
    }

    /// The number of top groups skipped.
    pub fn group_offset(&self) -> usize {
        self.group_offset
    }

    /// The group limit; `0` means every group.
    pub fn group_limit(&self) -> usize {
        self.group_limit
    }

    /// Groups `query`'s hits by the group field.
    ///
    /// A document with no value for the group field joins the `None` group, so no
    /// match is dropped. Groups are ordered by their best score and then by group
    /// key; each group's documents are ordered best first.
    pub fn search(&self, searcher: &IndexSearcher, query: &dyn Query) -> Result<TopGroups> {
        let reader = searcher.reader();
        // Group key -> (total hits, best score, the group's documents).
        let mut buckets: BTreeMap<Option<String>, GroupBucket> = BTreeMap::new();
        let mut total_hits = 0i64;
        for (doc, score) in query.matches(searcher)? {
            total_hits += 1;
            let key = reader
                .sorted_doc_value(doc, &self.group_field)
                .map(str::to_string);
            let bucket = buckets
                .entry(key)
                .or_insert((0, f32::NEG_INFINITY, Vec::new()));
            bucket.0 += 1;
            bucket.1 = bucket.1.max(score);
            bucket.2.push(ScoreDoc { doc, score });
        }
        let total_groups = buckets.len();

        // Order groups by their best score, then by group key for ties.
        let mut ordered: Vec<(Option<String>, GroupBucket)> = buckets.into_iter().collect();
        ordered
            .sort_by(|(key_a, a), (key_b, b)| b.1.total_cmp(&a.1).then_with(|| key_a.cmp(key_b)));

        let mut groups = Vec::new();
        for (group_value, (count, max_score, mut docs)) in
            ordered.into_iter().skip(self.group_offset)
        {
            docs.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.doc.cmp(&b.doc)));
            docs.truncate(self.top_hits_per_group);
            groups.push(GroupedTopDocs {
                group_value,
                total_hits: count,
                max_score,
                top_docs: TopDocs {
                    total_hits: count,
                    score_docs: docs,
                },
            });
            if self.group_limit > 0 && groups.len() >= self.group_limit {
                break;
            }
        }

        Ok(TopGroups {
            total_hits,
            total_groups,
            groups,
        })
    }
}
