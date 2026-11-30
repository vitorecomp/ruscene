//! Hit collection, Lucene's `org.apache.lucene.search.Collector`.
//!
//! Lucene pushes each matching document into a [`Collector`] as it scores,
//! instead of building a result list itself. [`IndexSearcher::collect`] exposes
//! the same hook over this port's eager evaluation: matches arrive in ascending
//! document-id order, exactly as Lucene drives a collector.
//!
//! [`IndexSearcher::collect`]: super::IndexSearcher::collect

use crate::util::BoundedPriorityQueue;

use super::{ScoreDoc, TopDocs};

/// Receives each matching document while a query runs.
pub trait Collector {
    /// Called once per match, in ascending document-id order.
    fn collect(&mut self, doc: i32, score: f32);
}

/// Counts the matches, like Lucene's `TotalHitCountCollector`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TotalHitCountCollector {
    count: i64,
}

impl TotalHitCountCollector {
    /// Creates an empty counting collector.
    pub const fn new() -> Self {
        TotalHitCountCollector { count: 0 }
    }

    /// The number of documents collected so far.
    pub const fn count(&self) -> i64 {
        self.count
    }
}

impl Collector for TotalHitCountCollector {
    fn collect(&mut self, _doc: i32, _score: f32) {
        self.count += 1;
    }
}

/// Keeps the best `top_n` matches, like Lucene's `TopScoreDocCollector`.
#[derive(Debug)]
pub struct TopScoreCollector {
    total: i64,
    queue: BoundedPriorityQueue<ScoreDoc>,
}

impl TopScoreCollector {
    /// Creates a collector that will return the best `top_n` hits.
    pub fn new(top_n: usize) -> Self {
        TopScoreCollector {
            total: 0,
            queue: BoundedPriorityQueue::new(top_n, |a: &ScoreDoc, b: &ScoreDoc| {
                // "less than" means "ranks after": lower score, then higher id.
                a.score < b.score || (a.score == b.score && a.doc > b.doc)
            }),
        }
    }

    /// The number of documents collected so far, before truncation.
    pub fn total_hits(&self) -> i64 {
        self.total
    }

    /// Ranks the collected hits and truncates to `top_n`.
    pub fn into_top_docs(self) -> TopDocs {
        let mut score_docs = self.queue.into_sorted_vec();
        score_docs.reverse();
        TopDocs {
            total_hits: self.total,
            score_docs,
        }
    }
}

impl Collector for TopScoreCollector {
    fn collect(&mut self, doc: i32, score: f32) {
        self.total += 1;
        self.queue.insert_with_overflow(ScoreDoc { doc, score });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_hit_count_counts_every_match() {
        let mut collector = TotalHitCountCollector::new();
        collector.collect(0, 1.0);
        collector.collect(3, 2.0);
        assert_eq!(collector.count(), 2);
    }

    #[test]
    fn top_score_collector_ranks_and_truncates() {
        let mut collector = TopScoreCollector::new(2);
        collector.collect(0, 1.0);
        collector.collect(1, 3.0);
        collector.collect(2, 2.0);
        let top = collector.into_top_docs();
        assert_eq!(top.total_hits, 3);
        assert_eq!(top.doc_ids(), vec![1, 2]);
    }
}
