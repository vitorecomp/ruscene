//! Relevance scoring, Lucene's `Similarity`.
//!
//! The [`Similarity`] trait is Lucene's scoring abstraction; the default and
//! only implementation so far is [`BM25Similarity`].

use std::fmt;

/// Scores term occurrences into document relevance.
pub trait Similarity: fmt::Debug + Send + Sync {
    /// The inverse document frequency of a term.
    fn idf(&self, doc_freq: i64, doc_count: i64) -> f32;

    /// Scores one term occurrence in a document.
    ///
    /// `length` is the field length for the document and `average_length` the
    /// mean field length across the collection.
    fn score(
        &self,
        freq: f32,
        length: f32,
        average_length: f32,
        doc_freq: i64,
        doc_count: i64,
    ) -> f32;

    /// Duplicates this similarity.
    fn clone_box(&self) -> Box<dyn Similarity>;
}

impl Clone for Box<dyn Similarity> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// The BM25 scoring model.
#[derive(Clone, Copy, Debug)]
pub struct BM25Similarity {
    /// Term-frequency saturation (`k1` in the BM25 paper).
    pub k1: f32,
    /// Length-normalization weight (`b` in the BM25 paper).
    pub b: f32,
}

impl Default for BM25Similarity {
    fn default() -> Self {
        BM25Similarity::new()
    }
}

impl BM25Similarity {
    /// The Lucene defaults: `k1 = 1.2`, `b = 0.75`.
    pub const fn new() -> Self {
        BM25Similarity { k1: 1.2, b: 0.75 }
    }
}

impl Similarity for BM25Similarity {
    fn idf(&self, doc_freq: i64, doc_count: i64) -> f32 {
        let df = doc_freq as f64;
        let n = doc_count as f64;
        (1.0 + (n - df + 0.5) / (df + 0.5)).ln() as f32
    }

    fn score(
        &self,
        freq: f32,
        length: f32,
        average_length: f32,
        doc_freq: i64,
        doc_count: i64,
    ) -> f32 {
        let idf = self.idf(doc_freq, doc_count);
        let average_length = if average_length <= 0.0 {
            1.0
        } else {
            average_length
        };
        let norm = 1.0 - self.b + self.b * length / average_length;
        let tf = freq * (self.k1 + 1.0) / (freq + self.k1 * norm);
        idf * tf
    }

    fn clone_box(&self) -> Box<dyn Similarity> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rarer_terms_score_higher() {
        let similarity = BM25Similarity::new();
        let common = similarity.score(1.0, 1.0, 1.0, 90, 100);
        let rare = similarity.score(1.0, 1.0, 1.0, 1, 100);
        assert!(rare > common);
    }

    #[test]
    fn higher_frequency_scores_higher_but_saturates() {
        let similarity = BM25Similarity::new();
        let one = similarity.score(1.0, 1.0, 1.0, 10, 100);
        let two = similarity.score(2.0, 1.0, 1.0, 10, 100);
        let hundred = similarity.score(100.0, 1.0, 1.0, 10, 100);
        assert!(two > one);
        // Term frequency saturates at `k1 + 1`, so 100 occurrences score
        // little more than a single occurrence times that bound.
        assert!(hundred < one * (BM25Similarity::new().k1 + 1.0) + 1e-3);
    }

    #[test]
    fn longer_fields_score_lower() {
        let similarity = BM25Similarity::new();
        let short = similarity.score(1.0, 1.0, 4.0, 10, 100);
        let long = similarity.score(1.0, 8.0, 4.0, 10, 100);
        assert!(short > long);
    }
}
