//! The stable term-frequency-and-length similarity, Lucene's
//! `StableTflSimilarity`.
//!
//! Instead of corpus statistics, this model estimates a term's rarity from the
//! term's own length — a proxy, since long terms tend to be rare — together with
//! the document's length:
//!
//! ```text
//! tf = freq / (freq + k1)
//! p  = 1 - (1 - m · 2^(-c·|t|))^|d|
//! tr = ln(1 + (1 - p + 0.05) / (p + 0.05))
//! score = boost · tr · tf
//! ```
//!
//! `m` is a fixed internal constant and `c` the decay constant.
//!
//! Unlike the other models in this module it needs each query term's length,
//! which a [`TermStats`] does not carry, so it does not implement the
//! [`Similarity`] trait: [`StableTflSimilarity::score_for`] takes the term
//! length explicitly, and the caller — which holds the query terms — supplies
//! it. Query boost is applied by the caller as everywhere else in ruscene.

use super::TermStats;

/// Multiplicative constant applied to the term-matching probability; not
/// user-adjustable in Lucene either.
const M: f64 = 0.00781;

/// The term length assumed when a term is not valid UTF-8, close to the average
/// English word length, Lucene's `NON_UTF_8_DEFAULT_TERM_LENGTH`.
pub const NON_UTF_8_DEFAULT_TERM_LENGTH: f32 = 5.0;

/// A synthetic-rarity similarity, Lucene's `StableTflSimilarity`.
///
/// * `k1` — term-frequency saturation, in `[0, ∞)`.
/// * `c` — how much the term's length affects its rarity, in `[0, ∞)`.
/// * `k3` — query-side saturation; a negative value disables it.
#[derive(Clone, Copy, Debug)]
pub struct StableTflSimilarity {
    k1: f32,
    c: f32,
    k3: f32,
}

impl StableTflSimilarity {
    /// Lucene's default `k1`, the same value BM25 uses.
    pub const DEFAULT_K1: f32 = 1.2;
    /// Lucene's empirical decay constant, derived from English corpora.
    pub const DEFAULT_C: f32 = 0.917;
    /// The default `k3`; negative disables query-term frequency saturation.
    pub const DEFAULT_K3: f32 = -1.0;

    /// Creates the similarity from its parameters.
    ///
    /// # Panics
    ///
    /// Panics if `k1` or `c` is negative or not finite, or if `k3` is not
    /// finite.
    pub fn new(k1: f32, c: f32, k3: f32) -> Self {
        assert!(
            k1.is_finite() && k1 >= 0.0,
            "illegal k1 value: {k1}, must be a non-negative finite value"
        );
        assert!(
            c.is_finite() && c >= 0.0,
            "illegal c value: {c}, must be a non-negative finite value"
        );
        assert!(
            k3.is_finite(),
            "illegal k3 value: {k3}, must be a finite value (negative to disable)"
        );
        StableTflSimilarity { k1, c, k3 }
    }

    /// Creates the similarity with query-term saturation disabled, Lucene's
    /// `StableTflSimilarity(float k1, float c)`.
    pub fn with_k1_and_c(k1: f32, c: f32) -> Self {
        StableTflSimilarity::new(k1, c, Self::DEFAULT_K3)
    }

    /// The term-frequency saturation parameter.
    pub const fn k1(&self) -> f32 {
        self.k1
    }

    /// The term-length decay constant.
    pub const fn c(&self) -> f32 {
        self.c
    }

    /// The query-term saturation parameter; negative when disabled.
    pub const fn k3(&self) -> f32 {
        self.k3
    }

    /// The weight of a query term occurring `query_term_frequency` times in the
    /// query, Lucene's `computeQueryTermWeight`.
    ///
    /// BM25's k3 saturation, `((k3 + 1) · qtf) / (k3 + qtf)`; with `k3`
    /// negative the weight is simply the query term frequency.
    pub fn compute_query_term_weight(&self, query_term_frequency: i32) -> f32 {
        if self.k3 < 0.0 {
            return query_term_frequency as f32;
        }
        let k3 = self.k3;
        ((k3 + 1.0) * query_term_frequency as f32) / (k3 + query_term_frequency as f32)
    }

    /// The term-rarity factor `tr`, Lucene's `tr`.
    ///
    /// `p` is the probability that the term occurs at all in a document of
    /// `doc_length` tokens, and `tr` is a smoothed log-odds of that
    /// probability; rarer terms score higher.
    pub fn term_rarity(&self, term_length: f32, doc_length: f32) -> f32 {
        let c = f64::from(self.c);
        let p =
            1.0 - (1.0 - M * 2f64.powf(-c * f64::from(term_length))).powf(f64::from(doc_length));
        (1.0 + (1.0 - p + 0.05) / (p + 0.05)).ln() as f32
    }

    /// Scores one occurrence, Lucene's `TflScorer.score` without the boost.
    ///
    /// `term_length` is the query term's length in code points. The result is
    /// `tr · freq / (freq + k1)`; Lucene rewrites the ratio as
    /// `1 - 1 / (1 + freq / k1)` to stay monotonic in `freq` without promoting
    /// to doubles, and that form is kept here.
    pub fn score_for(&self, stats: &TermStats, term_length: f32) -> f32 {
        let freq = stats.freq;
        if freq <= 0.0 || stats.length <= 0.0 {
            return 0.0;
        }
        let rarity = self.term_rarity(term_length, stats.length);
        rarity * (1.0 - 1.0 / (1.0 + freq / self.k1))
    }
}

impl Default for StableTflSimilarity {
    /// Lucene's no-argument constructor: `k1 = 1.2`, `c = 0.917`, `k3 = -1`.
    fn default() -> Self {
        StableTflSimilarity::new(Self::DEFAULT_K1, Self::DEFAULT_C, Self::DEFAULT_K3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(freq: f32, length: f32) -> TermStats {
        TermStats::new(freq, length, 4.0, 10, 100)
    }

    #[test]
    fn defaults_match_lucene() {
        let similarity = StableTflSimilarity::default();
        assert_eq!(similarity.k1(), 1.2);
        assert_eq!(similarity.c(), 0.917);
        assert_eq!(similarity.k3(), -1.0);
        assert_eq!(
            StableTflSimilarity::with_k1_and_c(2.0, 0.5).k3(),
            StableTflSimilarity::DEFAULT_K3
        );
    }

    #[test]
    #[should_panic(expected = "illegal k1 value")]
    fn rejects_a_negative_k1() {
        StableTflSimilarity::new(-1.0, 0.917, -1.0);
    }

    #[test]
    #[should_panic(expected = "illegal c value")]
    fn rejects_a_non_finite_c() {
        StableTflSimilarity::new(1.2, f32::INFINITY, -1.0);
    }

    #[test]
    #[should_panic(expected = "illegal k3 value")]
    fn rejects_a_non_finite_k3() {
        StableTflSimilarity::new(1.2, 0.917, f32::NAN);
    }

    #[test]
    fn rarity_matches_its_formula() {
        let similarity = StableTflSimilarity::default();
        let c = 0.917f64;
        let p = 1.0 - (1.0 - 0.00781 * 2f64.powf(-c * 5.0)).powf(10.0);
        let expected = (1.0 + (1.0 - p + 0.05) / (p + 0.05)).ln() as f32;
        assert!((similarity.term_rarity(5.0, 10.0) - expected).abs() < 1e-6);
    }

    #[test]
    fn longer_terms_are_rarer() {
        let similarity = StableTflSimilarity::default();
        assert!(similarity.term_rarity(9.0, 10.0) > similarity.term_rarity(3.0, 10.0));
    }

    #[test]
    fn rarity_decreases_with_document_length() {
        let similarity = StableTflSimilarity::default();
        // A term is likelier to appear in a longer document, so it is less
        // surprising — and hence less valuable — there.
        assert!(similarity.term_rarity(5.0, 20.0) < similarity.term_rarity(5.0, 5.0));
    }

    #[test]
    fn score_saturates_with_frequency() {
        let similarity = StableTflSimilarity::default();
        let rarity = similarity.term_rarity(5.0, 10.0);
        // freq = k1 gives exactly half the rarity.
        assert!((similarity.score_for(&stats(1.2, 10.0), 5.0) - rarity / 2.0).abs() < 1e-6);
        // freq = 1 gives 1 / (1 + 1/1.2).
        let expected = rarity * (1.0 - 1.0 / (1.0 + 1.0 / 1.2));
        assert!((similarity.score_for(&stats(1.0, 10.0), 5.0) - expected).abs() < 1e-6);
        // Monotonic, and bounded by the rarity.
        let low = similarity.score_for(&stats(1.0, 10.0), 5.0);
        let high = similarity.score_for(&stats(50.0, 10.0), 5.0);
        assert!(high > low && high < rarity);
    }

    #[test]
    fn query_term_weight_follows_k3() {
        let disabled = StableTflSimilarity::default();
        assert_eq!(disabled.compute_query_term_weight(3), 3.0);

        let saturated = StableTflSimilarity::new(1.2, 0.917, 7.0);
        // ((k3 + 1) * qtf) / (k3 + qtf) = 8 * 3 / 10.
        assert!((saturated.compute_query_term_weight(3) - 2.4).abs() < 1e-6);
        // A single occurrence always weighs one.
        assert_eq!(saturated.compute_query_term_weight(1), 1.0);
        // Repeated query terms saturate below linear growth.
        assert!(saturated.compute_query_term_weight(10) < 10.0);
    }

    #[test]
    fn score_guards_unusable_statistics() {
        let similarity = StableTflSimilarity::default();
        assert_eq!(similarity.score_for(&stats(0.0, 10.0), 5.0), 0.0);
        assert_eq!(similarity.score_for(&stats(1.0, 0.0), 5.0), 0.0);
    }
}
