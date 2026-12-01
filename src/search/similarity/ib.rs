//! Information-based models, Lucene's `IBSimilarity` framework.
//!
//! Clinchant and Gaussier's retrieval function scores a term by
//! `-log P(X >= tfn | lambda)`: the probability, under a [`Distribution`] of
//! term occurrences, that a word occurs at least as often as it does in this
//! document. The distribution's `lambda` parameter comes from a [`Lambda`]
//! model and the normalized term frequency from a DFR [`Normalization`], so the
//! framework reuses the DFR normalization classes directly.

use std::fmt;

use super::dfr::Normalization;
use super::{Similarity, TermStats};

/// The probabilistic distribution of term occurrences, Lucene's `Distribution`.
pub trait Distribution: fmt::Debug + Send + Sync {
    /// The score for the normalized term frequency `tfn` under `lambda`,
    /// Lucene's `score`.
    fn score(&self, stats: &TermStats, tfn: f64, lambda: f64) -> f64;

    /// The distribution's name, Lucene's `toString`.
    fn code(&self) -> &'static str;

    /// Duplicates this distribution as a trait object.
    fn clone_box(&self) -> Box<dyn Distribution>;
}

impl Clone for Box<dyn Distribution> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl fmt::Display for dyn Distribution {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

/// The log-logistic distribution, Lucene's `DistributionLL`.
///
/// Unlike the DFR models this uses the natural logarithm, as the original paper
/// expresses no preference and it is cheaper to compute.
#[derive(Clone, Copy, Debug, Default)]
pub struct DistributionLL;

impl DistributionLL {
    /// Creates the distribution.
    pub const fn new() -> Self {
        DistributionLL
    }
}

impl Distribution for DistributionLL {
    fn score(&self, _stats: &TermStats, tfn: f64, lambda: f64) -> f64 {
        -(lambda / (tfn + lambda)).ln()
    }

    fn code(&self) -> &'static str {
        "LL"
    }

    fn clone_box(&self) -> Box<dyn Distribution> {
        Box::new(*self)
    }
}

/// The smoothed power-law distribution, Lucene's `DistributionSPL`.
///
/// Lucene warns that this can return effectively infinite scores for very small
/// term frequencies. The `tfn / (tfn + 1)` factor is written as
/// `1 - 1/(tfn + 1)` so it stays non-decreasing in `tfn`, and the rounding
/// traps Lucene guards against are reproduced here exactly: `q` is nudged below
/// one, and the power is nudged off `lambda` when they collide.
#[derive(Clone, Copy, Debug, Default)]
pub struct DistributionSPL;

impl DistributionSPL {
    /// Creates the distribution.
    pub const fn new() -> Self {
        DistributionSPL
    }
}

impl Distribution for DistributionSPL {
    fn score(&self, _stats: &TermStats, tfn: f64, lambda: f64) -> f64 {
        let mut q = 1.0 - 1.0 / (tfn + 1.0);
        if q == 1.0 {
            q = 1.0f64.next_down();
        }

        let mut power = lambda.powf(q);
        if power == lambda {
            // Floating-point rounding can leave `power == lambda`, whose log is
            // infinite; nudge it in the direction that keeps the score finite.
            power = if lambda < 1.0 {
                lambda.next_up()
            } else {
                lambda.next_down()
            };
        }

        let fraction = (power - lambda) / (1.0 - lambda);
        // Clamp away negative scores produced by rounding.
        (-fraction.ln()).max(0.0)
    }

    fn code(&self) -> &'static str {
        "SPL"
    }

    fn clone_box(&self) -> Box<dyn Distribution> {
        Box::new(*self)
    }
}

/// The `lambda_w` parameter of an information-based model, Lucene's `Lambda`.
pub trait Lambda: fmt::Debug + Send + Sync {
    /// Computes `lambda`, Lucene's `lambda`.
    fn lambda(&self, stats: &TermStats) -> f32;

    /// The formula's code, Lucene's `toString`.
    fn code(&self) -> &'static str;

    /// Duplicates this lambda as a trait object.
    fn clone_box(&self) -> Box<dyn Lambda>;
}

impl Clone for Box<dyn Lambda> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl fmt::Display for dyn Lambda {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

/// `lambda = (n + 1) / (N + 1)`, the average number of documents the term
/// occurs in, Lucene's `LambdaDF`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LambdaDF;

impl LambdaDF {
    /// Creates the lambda model.
    pub const fn new() -> Self {
        LambdaDF
    }
}

impl Lambda for LambdaDF {
    fn lambda(&self, stats: &TermStats) -> f32 {
        let lambda = ((stats.doc_freq as f64 + 1.0) / (stats.doc_count as f64 + 1.0)) as f32;
        // `DistributionSPL` cannot work with `lambda == 1`.
        if lambda == 1.0 {
            lambda.next_down()
        } else {
            lambda
        }
    }

    fn code(&self) -> &'static str {
        "D"
    }

    fn clone_box(&self) -> Box<dyn Lambda> {
        Box::new(*self)
    }
}

/// `lambda = (F + 1) / (N + 1)`, the average number of occurrences of the term
/// in the collection, Lucene's `LambdaTTF`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LambdaTTF;

impl LambdaTTF {
    /// Creates the lambda model.
    pub const fn new() -> Self {
        LambdaTTF
    }
}

impl Lambda for LambdaTTF {
    fn lambda(&self, stats: &TermStats) -> f32 {
        let lambda = ((stats.total_term_freq as f64 + 1.0) / (stats.doc_count as f64 + 1.0)) as f32;
        // `DistributionSPL` cannot work with `lambda == 1`.
        if lambda == 1.0 {
            lambda.next_up()
        } else {
            lambda
        }
    }

    fn code(&self) -> &'static str {
        "L"
    }

    fn clone_box(&self) -> Box<dyn Lambda> {
        Box::new(*self)
    }
}

/// An information-based scoring model, Lucene's `IBSimilarity`.
///
/// The score is `distribution.score(tfn, lambda)`, where `tfn` comes from the
/// normalization and `lambda` from the lambda model. Query boost is applied by
/// the caller in ruscene, so unlike Lucene's version this does not multiply by
/// it.
#[derive(Clone)]
pub struct IBSimilarity {
    distribution: Box<dyn Distribution>,
    lambda: Box<dyn Lambda>,
    normalization: Box<dyn Normalization>,
}

impl IBSimilarity {
    /// Creates a similarity from its three components.
    pub fn new(
        distribution: Box<dyn Distribution>,
        lambda: Box<dyn Lambda>,
        normalization: Box<dyn Normalization>,
    ) -> Self {
        IBSimilarity {
            distribution,
            lambda,
            normalization,
        }
    }

    /// The probabilistic distribution.
    pub fn distribution(&self) -> &dyn Distribution {
        self.distribution.as_ref()
    }

    /// The lambda model.
    pub fn lambda(&self) -> &dyn Lambda {
        self.lambda.as_ref()
    }

    /// The term-frequency normalization.
    pub fn normalization(&self) -> &dyn Normalization {
        self.normalization.as_ref()
    }

    /// The components' names, Lucene's `toString`.
    pub fn code(&self) -> String {
        format!(
            "IB {}-{}{}",
            self.distribution.code(),
            self.lambda.code(),
            self.normalization.code()
        )
    }
}

impl fmt::Debug for IBSimilarity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code())
    }
}

impl fmt::Display for IBSimilarity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code())
    }
}

impl Similarity for IBSimilarity {
    fn idf(&self, _doc_freq: i64, _doc_count: i64) -> f32 {
        // An information-based model carries its weighting inside the score.
        1.0
    }

    fn score(&self, stats: &TermStats) -> f32 {
        let freq = f64::from(stats.freq);
        let doc_len = f64::from(stats.length);
        // A zero-length field cannot be normalized; treat it as no match.
        if freq <= 0.0 || doc_len <= 0.0 {
            return 0.0;
        }
        let tfn = self.normalization.tfn(stats, freq, doc_len);
        let lambda = f64::from(self.lambda.lambda(stats));
        self.distribution.score(stats, tfn, lambda) as f32
    }

    fn clone_box(&self) -> Box<dyn Similarity> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::similarity::dfr::{NormalizationH1, NormalizationH2};

    fn stats(freq: f32, length: f32) -> TermStats {
        TermStats::new(freq, length, 4.0, 10, 100).with_totals(19, 199)
    }

    #[test]
    fn log_logistic_matches_its_formula() {
        let ll = DistributionLL::new();
        assert_eq!(ll.score(&stats(1.0, 4.0), 1.0, 0.5), -(0.5f64 / 1.5).ln());
        // `tfn = 0` is the baseline: `-log(1) = 0`.
        assert_eq!(ll.score(&stats(1.0, 4.0), 0.0, 0.5), 0.0);
        assert!(ll.score(&stats(1.0, 4.0), 2.0, 0.5) > ll.score(&stats(1.0, 4.0), 1.0, 0.5));
        assert_eq!(ll.code(), "LL");
    }

    #[test]
    fn smoothed_power_law_matches_its_formula() {
        let spl = DistributionSPL::new();
        assert_eq!(spl.code(), "SPL");
        // q = 0.5, power = sqrt(0.5), fraction = (sqrt(0.5) - 0.5) / 0.5.
        let expected = -((0.5f64.sqrt() - 0.5) / 0.5).ln();
        assert!((spl.score(&stats(1.0, 4.0), 1.0, 0.5) - expected).abs() < 1e-12);
        // At `tfn = 0` the factor is 1 and the log vanishes.
        assert_eq!(spl.score(&stats(1.0, 4.0), 0.0, 0.5), 0.0);
        // Non-decreasing in tfn.
        assert!(spl.score(&stats(1.0, 4.0), 5.0, 0.5) >= spl.score(&stats(1.0, 4.0), 1.0, 0.5));
    }

    #[test]
    fn lambdas_match_their_formulas() {
        let stats = stats(1.0, 4.0);
        let df = LambdaDF::new();
        assert_eq!(df.code(), "D");
        assert!((f64::from(df.lambda(&stats)) - 11.0 / 101.0).abs() < 1e-6);

        let ttf = LambdaTTF::new();
        assert_eq!(ttf.code(), "L");
        assert!((f64::from(ttf.lambda(&stats)) - 20.0 / 101.0).abs() < 1e-6);

        // A lambda of exactly one is nudged so SPL stays finite.
        let saturated = TermStats::new(1.0, 4.0, 4.0, 100, 100).with_totals(100, 199);
        assert!(LambdaDF::new().lambda(&saturated) < 1.0);
        assert!(LambdaTTF::new().lambda(&saturated) > 1.0);
    }

    #[test]
    fn name_follows_lucene() {
        let similarity = IBSimilarity::new(
            Box::new(DistributionLL::new()),
            Box::new(LambdaDF::new()),
            Box::new(NormalizationH2::new()),
        );
        assert_eq!(similarity.code(), "IB LL-D2");
        assert_eq!(similarity.distribution().code(), "LL");
        assert_eq!(similarity.lambda().code(), "D");
        assert_eq!(similarity.normalization().code(), "2");
    }

    #[test]
    fn score_wires_the_components_together() {
        let stats = stats(2.0, 4.0);
        let similarity = IBSimilarity::new(
            Box::new(DistributionLL::new()),
            Box::new(LambdaTTF::new()),
            Box::new(NormalizationH1::new()),
        );
        let tfn = NormalizationH1::new().tfn(&stats, 2.0, 4.0);
        let lambda = f64::from(LambdaTTF::new().lambda(&stats));
        let expected = DistributionLL::new().score(&stats, tfn, lambda);
        assert!((f64::from(similarity.score(&stats)) - expected).abs() < 1e-6);
    }

    #[test]
    fn ib_guards_empty_documents() {
        let similarity = IBSimilarity::new(
            Box::new(DistributionLL::new()),
            Box::new(LambdaDF::new()),
            Box::new(NormalizationH1::new()),
        );
        assert_eq!(similarity.score(&stats(1.0, 0.0)), 0.0);
        assert_eq!(similarity.score(&stats(0.0, 4.0)), 0.0);
    }

    #[test]
    fn ib_clones_through_the_trait_object() {
        let similarity = IBSimilarity::new(
            Box::new(DistributionSPL::new()),
            Box::new(LambdaTTF::new()),
            Box::new(NormalizationH1::new()),
        );
        let boxed: Box<dyn Similarity> = Box::new(similarity.clone());
        let cloned = boxed.clone();
        assert_eq!(format!("{boxed:?}"), "IB SPL-L1");
        assert_eq!(
            cloned.score(&stats(3.0, 4.0)),
            similarity.score(&stats(3.0, 4.0))
        );
    }
}
