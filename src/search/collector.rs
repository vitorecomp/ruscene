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

    /// Whether collection may stop early.
    ///
    /// Checked by the searcher after every [`collect`](Collector::collect); the
    /// default never terminates.
    fn is_terminated(&self) -> bool {
        false
    }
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

/// Records the highest score seen.
///
/// Lucene's `MaxScoreCollector`.
#[derive(Clone, Copy, Debug)]
pub struct MaxScoreCollector {
    max: f32,
    count: i64,
}

impl Default for MaxScoreCollector {
    fn default() -> Self {
        MaxScoreCollector {
            max: f32::NEG_INFINITY,
            count: 0,
        }
    }
}

impl MaxScoreCollector {
    /// Creates an empty collector.
    pub fn new() -> Self {
        MaxScoreCollector::default()
    }

    /// The highest score seen, or `NEG_INFINITY` when nothing matched.
    pub fn max_score(&self) -> f32 {
        self.max
    }

    /// The number of documents collected.
    pub fn count(&self) -> i64 {
        self.count
    }
}

impl Collector for MaxScoreCollector {
    fn collect(&mut self, _doc: i32, score: f32) {
        self.count += 1;
        if score > self.max {
            self.max = score;
        }
    }
}

/// Buffers every `(doc, score)` pair for later reuse.
///
/// Lucene's `CachingCollector`; handy when one query's hits feed several
/// post-processing steps.
#[derive(Clone, Debug, Default)]
pub struct CachingCollector {
    hits: Vec<ScoreDoc>,
}

impl CachingCollector {
    /// Creates an empty caching collector.
    pub fn new() -> Self {
        CachingCollector::default()
    }

    /// The buffered hits, in collection (ascending document-id) order.
    pub fn hits(&self) -> &[ScoreDoc] {
        &self.hits
    }

    /// The number of buffered hits.
    pub fn len(&self) -> usize {
        self.hits.len()
    }

    /// Whether no document was collected.
    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }
}

impl Collector for CachingCollector {
    fn collect(&mut self, doc: i32, score: f32) {
        self.hits.push(ScoreDoc { doc, score });
    }
}

/// Stops collecting once a deadline passes, forwarding to an inner collector.
///
/// Lucene's `TimeLimitingCollector`, simplified to a hard deadline.
pub struct TimeLimitingCollector<C: Collector> {
    inner: C,
    deadline: std::time::Instant,
}

impl<C: Collector> TimeLimitingCollector<C> {
    /// Wraps `inner`, terminating once `budget` has elapsed.
    pub fn new(inner: C, budget: std::time::Duration) -> Self {
        TimeLimitingCollector {
            inner,
            deadline: std::time::Instant::now() + budget,
        }
    }

    /// A reference to the wrapped collector.
    pub fn inner(&self) -> &C {
        &self.inner
    }

    /// Consumes the wrapper, returning the wrapped collector.
    pub fn into_inner(self) -> C {
        self.inner
    }
}

impl<C: Collector> Collector for TimeLimitingCollector<C> {
    fn collect(&mut self, doc: i32, score: f32) {
        self.inner.collect(doc, score);
    }

    fn is_terminated(&self) -> bool {
        std::time::Instant::now() >= self.deadline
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

    #[test]
    fn max_score_collector_tracks_the_peak() {
        let mut collector = MaxScoreCollector::new();
        assert_eq!(collector.max_score(), f32::NEG_INFINITY);
        collector.collect(0, 1.0);
        collector.collect(1, 4.0);
        collector.collect(2, 2.0);
        assert_eq!(collector.count(), 3);
        assert_eq!(collector.max_score(), 4.0);
    }

    #[test]
    fn caching_collector_buffers_hits() {
        let mut collector = CachingCollector::new();
        collector.collect(2, 0.5);
        collector.collect(5, 1.5);
        assert_eq!(collector.len(), 2);
        assert_eq!(collector.hits()[1].doc, 5);
    }

    #[test]
    fn time_limiting_collector_terminates_after_a_zero_budget() {
        let mut collector =
            TimeLimitingCollector::new(TotalHitCountCollector::new(), std::time::Duration::ZERO);
        collector.collect(0, 1.0);
        // A zero budget has already elapsed, so the searcher would stop here.
        assert!(collector.is_terminated());
        assert_eq!(collector.into_inner().count(), 1);
    }
}
