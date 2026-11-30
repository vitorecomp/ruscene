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

/// The classic TF-IDF scoring model.
///
/// Lucene's `ClassicSimilarity`: the score grows with the square root of the
/// term frequency and the square of the inverse document frequency, and shrinks
/// with the square root of the field length.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassicSimilarity;

impl ClassicSimilarity {
    /// Creates a classic similarity.
    pub const fn new() -> Self {
        ClassicSimilarity
    }
}

impl Similarity for ClassicSimilarity {
    fn idf(&self, doc_freq: i64, doc_count: i64) -> f32 {
        let df = doc_freq.max(1) as f64;
        let n = doc_count.max(1) as f64;
        ((n / (df + 1.0)).ln() + 1.0) as f32
    }

    fn score(
        &self,
        freq: f32,
        length: f32,
        _average_length: f32,
        doc_freq: i64,
        doc_count: i64,
    ) -> f32 {
        let tf = freq.sqrt();
        let idf = self.idf(doc_freq, doc_count);
        let norm = 1.0 / length.max(1.0).sqrt();
        tf * idf * idf * norm
    }

    fn clone_box(&self) -> Box<dyn Similarity> {
        Box::new(*self)
    }
}

/// A scoring model where every match scores the same.
///
/// Lucene's `BooleanSimilarity`: term frequency and document frequency are
/// ignored, so a bare query scores `1.0` and only explicit boosts change the
/// ranking.
#[derive(Clone, Copy, Debug, Default)]
pub struct BooleanSimilarity;

impl BooleanSimilarity {
    /// Creates a boolean similarity.
    pub const fn new() -> Self {
        BooleanSimilarity
    }
}

impl Similarity for BooleanSimilarity {
    fn idf(&self, _doc_freq: i64, _doc_count: i64) -> f32 {
        1.0
    }

    fn score(
        &self,
        _freq: f32,
        _length: f32,
        _average_length: f32,
        _doc_freq: i64,
        _doc_count: i64,
    ) -> f32 {
        1.0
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

    #[test]
    fn classic_similarity_prefers_rare_and_short() {
        let similarity = ClassicSimilarity::new();
        let rare = similarity.score(1.0, 4.0, 4.0, 1, 100);
        let common = similarity.score(1.0, 4.0, 4.0, 90, 100);
        assert!(rare > common);

        let short = similarity.score(1.0, 1.0, 4.0, 10, 100);
        let long = similarity.score(1.0, 16.0, 4.0, 10, 100);
        assert!(short > long);
    }

    #[test]
    fn boolean_similarity_is_constant() {
        let similarity = BooleanSimilarity::new();
        assert_eq!(similarity.idf(1, 100), 1.0);
        assert_eq!(similarity.score(5.0, 30.0, 4.0, 1, 100), 1.0);
        assert_eq!(similarity.score(1.0, 1.0, 4.0, 90, 100), 1.0);
    }
}
