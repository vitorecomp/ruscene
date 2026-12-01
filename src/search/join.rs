//! Block join queries, Lucene's `org.apache.lucene.search.join`.
//!
//! A *block join* indexes a parent document together with its children in one
//! contiguous block, the children first and the parent last. A filter query
//! marks which documents are parents. [`ToParentBlockJoinQuery`] maps matching
//! children back to their parent, and [`ToChildBlockJoinQuery`] maps matching
//! parents to all of their children — the two directions Lucene's
//! `ToParentBlockJoinQuery` and `ToChildBlockJoinQuery` provide.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};

use super::{IndexSearcher, Query};

/// How a [`ToParentBlockJoinQuery`] scores a joined parent.
///
/// Mirrors Lucene's `ScoreMode` in `join`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreMode {
    /// Score every parent `0.0` (the child matches still gate the parent).
    None,
    /// The average score of the block's matching children.
    Avg,
    /// The highest score of the block's matching children.
    Max,
    /// The lowest score of the block's matching children.
    Min,
    /// The sum of the block's matching children's scores.
    Total,
}

impl ScoreMode {
    /// Reduces a block's child scores to the parent score.
    fn reduce(self, scores: &[f32]) -> f32 {
        match self {
            ScoreMode::None => 0.0,
            ScoreMode::Max => scores.iter().copied().fold(f32::NEG_INFINITY, f32::max),
            ScoreMode::Min => scores.iter().copied().fold(f32::INFINITY, f32::min),
            ScoreMode::Total => scores.iter().sum(),
            ScoreMode::Avg => scores.iter().sum::<f32>() / scores.len() as f32,
        }
    }
}

/// The parent document ids of `parents`, ascending.
///
/// `parents` must only match parent documents. The result drives the block
/// boundaries: a child belongs to the first parent that follows it.
fn parent_docs(searcher: &IndexSearcher, parents: &dyn Query) -> Result<Vec<i32>> {
    let mut docs: Vec<i32> = parents
        .matches(searcher)?
        .into_iter()
        .map(|(doc, _)| doc)
        .collect();
    docs.sort_unstable();
    docs.dedup();
    Ok(docs)
}

/// The parent of `child`: the first parent whose id is greater than `child`.
fn parent_of(parents: &[i32], child: i32) -> Option<i32> {
    let index = parents.partition_point(|&parent| parent <= child);
    parents.get(index).copied()
}

/// Matches the parents of documents selected by a child query.
///
/// Mirrors Lucene's `ToParentBlockJoinQuery`: the child query runs first, each
/// matching child is mapped to its parent, and the parent is scored from its
/// matching children according to [`ScoreMode`].
///
/// The child query must not match a parent document, and every matching child
/// must belong to a block (a child after the last parent matches nothing).
#[derive(Debug)]
pub struct ToParentBlockJoinQuery {
    child_query: Box<dyn Query>,
    parents: Box<dyn Query>,
    score_mode: ScoreMode,
}

impl ToParentBlockJoinQuery {
    /// Creates a query joining `child_query`'s matches to their parents.
    ///
    /// `parents` must match exactly the parent documents.
    pub fn new(
        child_query: impl Query + 'static,
        parents: impl Query + 'static,
        score_mode: ScoreMode,
    ) -> Self {
        ToParentBlockJoinQuery {
            child_query: Box::new(child_query),
            parents: Box::new(parents),
            score_mode,
        }
    }

    /// The score mode.
    pub fn score_mode(&self) -> ScoreMode {
        self.score_mode
    }
}

impl Query for ToParentBlockJoinQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let parents = parent_docs(searcher, &*self.parents)?;
        let parent_set: BTreeSet<i32> = parents.iter().copied().collect();

        // Group each matching child's score under its parent.
        let mut blocks: BTreeMap<i32, Vec<f32>> = BTreeMap::new();
        for (child, score) in self.child_query.matches(searcher)? {
            if parent_set.contains(&child) {
                return Err(Error::illegal_argument(format!(
                    "child query matched parent document {child}"
                )));
            }
            if let Some(parent) = parent_of(&parents, child) {
                blocks.entry(parent).or_default().push(score);
            }
        }

        Ok(blocks
            .into_iter()
            .map(|(parent, scores)| (parent, self.score_mode.reduce(&scores)))
            .collect())
    }

    fn describe(&self) -> String {
        format!(
            "ToParentBlockJoinQuery [child={}, parents={}, mode={:?}]",
            self.child_query.describe(),
            self.parents.describe(),
            self.score_mode
        )
    }
}

/// Matches every child of the parents selected by a parent query.
///
/// Mirrors Lucene's `ToChildBlockJoinQuery`: the parent query runs first, and
/// each matching parent's block of preceding children is returned. Every child
/// inherits its parent's score.
///
/// The parent query must not match a non-parent document.
#[derive(Debug)]
pub struct ToChildBlockJoinQuery {
    parent_query: Box<dyn Query>,
    parents: Box<dyn Query>,
}

impl ToChildBlockJoinQuery {
    /// Creates a query returning the children of `parent_query`'s matches.
    ///
    /// `parents` must match exactly the parent documents.
    pub fn new(parent_query: impl Query + 'static, parents: impl Query + 'static) -> Self {
        ToChildBlockJoinQuery {
            parent_query: Box::new(parent_query),
            parents: Box::new(parents),
        }
    }
}

impl Query for ToChildBlockJoinQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let parents = parent_docs(searcher, &*self.parents)?;
        let parent_set: BTreeSet<i32> = parents.iter().copied().collect();
        let live = searcher.reader().live_docs();

        let mut results = Vec::new();
        for (parent, score) in self.parent_query.matches(searcher)? {
            let index = parents.partition_point(|&doc| doc < parent);
            if !parent_set.contains(&parent) || parents.get(index) != Some(&parent) {
                return Err(Error::illegal_argument(format!(
                    "parent query matched non-parent document {parent}"
                )));
            }
            // The block's children run from just after the previous parent up to
            // (but not including) this parent.
            let start = if index == 0 {
                0
            } else {
                parents[index - 1] + 1
            };
            for child in start..parent {
                if live.get(child as usize).copied().unwrap_or(false) {
                    results.push((child, score));
                }
            }
        }

        results.sort_unstable_by_key(|&(doc, _)| doc);
        results.dedup_by_key(|&mut (doc, _)| doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "ToChildBlockJoinQuery [parent={}, parents={}]",
            self.parent_query.describe(),
            self.parents.describe()
        )
    }
}
