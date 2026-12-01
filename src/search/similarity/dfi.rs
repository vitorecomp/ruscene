//! Divergence from independence, Lucene's DFI similarity.
//!
//! DFI compares the term's observed frequency in a document with the frequency
//! independence would predict for a field of that length, and scores the
//! divergence. It is both parameter-free and non-parametric. The divergence
//! itself is supplied by an [`Independence`] measure.

use std::fmt;

use super::{Similarity, TermStats, log2};

/// A measure of divergence from independence, Lucene's `Independence`.
///
/// `freq` is the observed term frequency and `expected` the frequency
/// independence predicts.
pub trait Independence: fmt::Debug + Send + Sync {
    /// The distance from independence, Lucene's `score`.
    fn score(&self, freq: f64, expected: f64) -> f64;

    /// The measure's name, Lucene's `toString`.
    fn code(&self) -> &'static str;

    /// Duplicates this measure as a trait object.
    fn clone_box(&self) -> Box<dyn Independence>;
}

impl Clone for Box<dyn Independence> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl fmt::Display for dyn Independence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

/// A saturated measure of distance from independence, Lucene's
/// `IndependenceSaturated`.
///
/// `(freq - expected) / expected`; Lucene recommends it for recall on long
/// queries.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndependenceSaturated;

impl IndependenceSaturated {
    /// Creates the measure.
    pub const fn new() -> Self {
        IndependenceSaturated
    }
}

impl Independence for IndependenceSaturated {
    fn score(&self, freq: f64, expected: f64) -> f64 {
        (freq - expected) / expected
    }

    fn code(&self) -> &'static str {
        "Saturated"
    }

    fn clone_box(&self) -> Box<dyn Independence> {
        Box::new(*self)
    }
}

/// A standardized measure of distance from independence, Lucene's
/// `IndependenceStandardized`.
///
/// `(freq - expected) / sqrt(expected)`; Lucene recommends it for short queries
/// where both precision and recall matter.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndependenceStandardized;

impl IndependenceStandardized {
    /// Creates the measure.
    pub const fn new() -> Self {
        IndependenceStandardized
    }
}

impl Independence for IndependenceStandardized {
    fn score(&self, freq: f64, expected: f64) -> f64 {
        (freq - expected) / expected.sqrt()
    }

    fn code(&self) -> &'static str {
        "Standardized"
    }

    fn clone_box(&self) -> Box<dyn Independence> {
        Box::new(*self)
    }
}

/// The normalized chi-squared distance from independence, Lucene's
/// `IndependenceChiSquared`.
///
/// `(freq - expected)^2 / expected`; Lucene recommends it for high-precision
/// tasks.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndependenceChiSquared;

impl IndependenceChiSquared {
    /// Creates the measure.
    pub const fn new() -> Self {
        IndependenceChiSquared
    }
}

impl Independence for IndependenceChiSquared {
    fn score(&self, freq: f64, expected: f64) -> f64 {
        let difference = freq - expected;
        difference * difference / expected
    }

    fn code(&self) -> &'static str {
        "ChiSquared"
    }

    fn clone_box(&self) -> Box<dyn Independence> {
        Box::new(*self)
    }
}

/// The divergence-from-independence scoring model, Lucene's `DFISimilarity`.
///
/// The expected frequency is `(F + 1) · dl / (T + 1)`, where `F` is the term's
/// collection frequency, `dl` the document length and `T` the field's token
/// count. A term no more frequent than expected scores zero; otherwise the
/// score is `log2(measure + 1)`.
///
/// Query boost is applied by the caller in ruscene, so unlike Lucene's version
/// this does not multiply by it.
#[derive(Clone)]
pub struct DFISimilarity {
    independence: Box<dyn Independence>,
}

impl DFISimilarity {
    /// Creates a similarity from its divergence measure.
    pub fn new(independence: Box<dyn Independence>) -> Self {
        DFISimilarity { independence }
    }

    /// The divergence measure.
    pub fn independence(&self) -> &dyn Independence {
        self.independence.as_ref()
    }

    /// The measure's name, Lucene's `toString`.
    pub fn code(&self) -> String {
        format!("DFI({})", self.independence.code())
    }

    /// The frequency independence predicts for a document of length `doc_len`.
    fn expected(&self, stats: &TermStats, doc_len: f64) -> f64 {
        (stats.total_term_freq as f64 + 1.0) * doc_len / (stats.sum_total_term_freq as f64 + 1.0)
    }
}

impl fmt::Debug for DFISimilarity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code())
    }
}

impl fmt::Display for DFISimilarity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code())
    }
}

impl Similarity for DFISimilarity {
    fn idf(&self, _doc_freq: i64, _doc_count: i64) -> f32 {
        // DFI carries its weighting inside the score.
        1.0
    }

    fn score(&self, stats: &TermStats) -> f32 {
        let freq = f64::from(stats.freq);
        let doc_len = f64::from(stats.length);
        // A zero-length field would make `expected` zero and the divergence
        // infinite; treat it as no match.
        if freq <= 0.0 || doc_len <= 0.0 {
            return 0.0;
        }
        let expected = self.expected(stats, doc_len);
        if freq <= expected {
            return 0.0;
        }
        log2(self.independence.score(freq, expected) + 1.0) as f32
    }

    fn clone_box(&self) -> Box<dyn Similarity> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(freq: f32, length: f32) -> TermStats {
        TermStats::new(freq, length, 4.0, 10, 100).with_totals(19, 199)
    }

    #[test]
    fn measures_match_their_formulas() {
        let saturated = IndependenceSaturated::new();
        assert_eq!(saturated.score(3.0, 1.0), 2.0);
        assert_eq!(saturated.score(1.0, 2.0), -0.5);
        assert_eq!(saturated.code(), "Saturated");

        let standardized = IndependenceStandardized::new();
        assert_eq!(standardized.score(3.0, 1.0), 2.0);
        assert_eq!(standardized.score(1.0, 4.0), -1.5);
        assert_eq!(standardized.code(), "Standardized");

        let chi_squared = IndependenceChiSquared::new();
        assert_eq!(chi_squared.score(3.0, 1.0), 4.0);
        assert_eq!(chi_squared.score(1.0, 4.0), 2.25);
        assert_eq!(chi_squared.code(), "ChiSquared");
    }

    #[test]
    fn expected_frequency_matches_the_formula() {
        let similarity = DFISimilarity::new(Box::new(IndependenceChiSquared::new()));
        // (F + 1) * dl / (T + 1) = 20 * 10 / 200 = 1.
        assert_eq!(similarity.expected(&stats(1.0, 10.0), 10.0), 1.0);
    }

    #[test]
    fn divergence_from_expectation_scores() {
        let similarity = DFISimilarity::new(Box::new(IndependenceChiSquared::new()));
        assert_eq!(similarity.code(), "DFI(ChiSquared)");
        assert_eq!(similarity.independence().code(), "ChiSquared");

        // freq == expected scores zero.
        assert_eq!(similarity.score(&stats(1.0, 10.0)), 0.0);
        // freq < expected also scores zero.
        assert_eq!(similarity.score(&stats(0.5, 10.0)), 0.0);
        // freq = 2 against expected 1: log2((2-1)^2 / 1 + 1) = 1.
        assert_eq!(similarity.score(&stats(2.0, 10.0)), 1.0);
        // The score grows with the divergence.
        assert!(similarity.score(&stats(5.0, 10.0)) > similarity.score(&stats(2.0, 10.0)));
    }

    #[test]
    fn dfi_guards_empty_documents() {
        let similarity = DFISimilarity::new(Box::new(IndependenceSaturated::new()));
        assert_eq!(similarity.score(&stats(1.0, 0.0)), 0.0);
        assert_eq!(similarity.score(&stats(0.0, 10.0)), 0.0);
    }

    #[test]
    fn dfi_clones_through_the_trait_object() {
        let similarity = DFISimilarity::new(Box::new(IndependenceStandardized::new()));
        let boxed: Box<dyn Similarity> = Box::new(similarity.clone());
        let cloned = boxed.clone();
        assert_eq!(format!("{boxed:?}"), "DFI(Standardized)");
        assert_eq!(
            cloned.score(&stats(4.0, 10.0)),
            similarity.score(&stats(4.0, 10.0))
        );
    }
}
