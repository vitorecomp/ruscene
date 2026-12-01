//! Divergence from randomness, Lucene's DFR similarity framework.
//!
//! Amati and van Rijsbergen's *divergence from randomness* scores a term by how
//! surprising its frequency is compared to what a random process would produce.
//! The score is assembled from three pluggable pieces, each a trait here and an
//! abstract class in Lucene:
//!
//! * [`BasicModel`] — the informative content of the term, from the collection
//!   statistics (how rare the term is).
//! * [`AfterEffect`] — the first normalization, which discounts a term that has
//!   already occurred (the "information gain").
//! * [`Normalization`] — the second, length-based normalization, which turns
//!   the raw term frequency into a normalized `tfn`.
//!
//! [`DFRSimilarity`] wires one of each together: it computes `tfn`, asks the
//! after effect for its fixed factor, and hands both to the basic model.

use std::fmt;

use super::{Similarity, TermStats, log2};

/// The informative content of a term, Lucene's `BasicModel`.
///
/// `tfn` is the normalized term frequency and `ae_times_1p_tfn` the after
/// effect's factor (Lucene folds it in here so the combined result cannot
/// decrease as `tfn` grows).
pub trait BasicModel: fmt::Debug + Send + Sync {
    /// Scores `tfn` occurrences, Lucene's
    /// `score(BasicStats, double tfn, double aeTimes1pTfn)`.
    fn score(&self, stats: &TermStats, tfn: f64, ae_times_1p_tfn: f64) -> f64;

    /// The formula's code, Lucene's `toString`.
    fn code(&self) -> &'static str;

    /// Duplicates this model as a trait object.
    fn clone_box(&self) -> Box<dyn BasicModel>;
}

impl Clone for Box<dyn BasicModel> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl fmt::Display for dyn BasicModel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

/// Geometric approximation of the Bose-Einstein model, Lucene's `BasicModelG`.
///
/// Lucene nudges the paper's formula: `F` is increased by one and `N` by `F`,
/// which keeps the approximation valid while `F << N`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BasicModelG;

impl BasicModelG {
    /// Creates the model.
    pub const fn new() -> Self {
        BasicModelG
    }
}

impl BasicModel for BasicModelG {
    fn score(&self, stats: &TermStats, tfn: f64, ae_times_1p_tfn: f64) -> f64 {
        // The approximation only holds while `F << N`, so `lambda = F / (N + F)`.
        let f = stats.total_term_freq as f64 + 1.0;
        let n = stats.doc_count as f64;
        let lambda = f / (n + f);
        let a = log2(lambda + 1.0);
        let b = log2((1.0 + lambda) / lambda);
        // `A + B * tfn` is rewritten as `B * (1 + tfn) - (B - A)`, which stays
        // non-decreasing in `tfn` once the after effect multiplies in (`B >= A`).
        (b - (b - a) / (1.0 + tfn)) * ae_times_1p_tfn
    }

    fn code(&self) -> &'static str {
        "G"
    }

    fn clone_box(&self) -> Box<dyn BasicModel> {
        Box::new(*self)
    }
}

/// An approximation of the `I(n_e)` model, Lucene's `BasicModelIF`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BasicModelIF;

impl BasicModelIF {
    /// Creates the model.
    pub const fn new() -> Self {
        BasicModelIF
    }
}

impl BasicModel for BasicModelIF {
    fn score(&self, stats: &TermStats, tfn: f64, ae_times_1p_tfn: f64) -> f64 {
        let n = stats.doc_count as f64;
        let f = stats.total_term_freq as f64;
        let a = log2(1.0 + (n + 1.0) / (f + 0.5));
        // `A * tfn` as `A * (1 + tfn) - A`, for the same monotonicity reason.
        a * ae_times_1p_tfn * (1.0 - 1.0 / (1.0 + tfn))
    }

    fn code(&self) -> &'static str {
        "I(F)"
    }

    fn clone_box(&self) -> Box<dyn BasicModel> {
        Box::new(*self)
    }
}

/// The basic tf-idf model of randomness, Lucene's `BasicModelIn`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BasicModelIn;

impl BasicModelIn {
    /// Creates the model.
    pub const fn new() -> Self {
        BasicModelIn
    }
}

impl BasicModel for BasicModelIn {
    fn score(&self, stats: &TermStats, tfn: f64, ae_times_1p_tfn: f64) -> f64 {
        let n = stats.doc_count as f64;
        let df = stats.doc_freq as f64;
        let a = log2((n + 1.0) / (df + 0.5));
        a * ae_times_1p_tfn * (1.0 - 1.0 / (1.0 + tfn))
    }

    fn code(&self) -> &'static str {
        "I(n)"
    }

    fn clone_box(&self) -> Box<dyn BasicModel> {
        Box::new(*self)
    }
}

/// A mixture of the Poisson and idf models, Lucene's `BasicModelIne`.
///
/// The expected number of documents containing the term, `n_e`, is the Poisson
/// estimate `N · (1 - ((N - 1) / N)^F)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BasicModelIne;

impl BasicModelIne {
    /// Creates the model.
    pub const fn new() -> Self {
        BasicModelIne
    }
}

impl BasicModel for BasicModelIne {
    fn score(&self, stats: &TermStats, tfn: f64, ae_times_1p_tfn: f64) -> f64 {
        let n = stats.doc_count as f64;
        let f = stats.total_term_freq as f64;
        let ne = n * (1.0 - ((n - 1.0) / n).powf(f));
        let a = log2((n + 1.0) / (ne + 0.5));
        a * ae_times_1p_tfn * (1.0 - 1.0 / (1.0 + tfn))
    }

    fn code(&self) -> &'static str {
        "I(ne)"
    }

    fn clone_box(&self) -> Box<dyn BasicModel> {
        Box::new(*self)
    }
}

/// The first normalization of the information content, Lucene's `AfterEffect`.
///
/// Also called the *after effect*: a term that has already occurred somewhere
/// is less surprising the second time.
pub trait AfterEffect: fmt::Debug + Send + Sync {
    /// The after effect times `1 + tfn`; it may not depend on `tfn`, Lucene's
    /// `scoreTimes1pTfn`.
    fn score_times_1p_tfn(&self, stats: &TermStats) -> f64;

    /// The formula's code, Lucene's `toString`.
    fn code(&self) -> &'static str;

    /// Duplicates this after effect as a trait object.
    fn clone_box(&self) -> Box<dyn AfterEffect>;
}

impl Clone for Box<dyn AfterEffect> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl fmt::Display for dyn AfterEffect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

/// The ratio of two Bernoulli processes, Lucene's `AfterEffectB`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AfterEffectB;

impl AfterEffectB {
    /// Creates the after effect.
    pub const fn new() -> Self {
        AfterEffectB
    }
}

impl AfterEffect for AfterEffectB {
    fn score_times_1p_tfn(&self, stats: &TermStats) -> f64 {
        let f = stats.total_term_freq + 1;
        let n = stats.doc_freq + 1;
        (f as f64 + 1.0) / n as f64
    }

    fn code(&self) -> &'static str {
        "B"
    }

    fn clone_box(&self) -> Box<dyn AfterEffect> {
        Box::new(*self)
    }
}

/// Laplace's law of succession, Lucene's `AfterEffectL`.
///
/// The neutral after effect: it contributes a factor of exactly one.
#[derive(Clone, Copy, Debug, Default)]
pub struct AfterEffectL;

impl AfterEffectL {
    /// Creates the after effect.
    pub const fn new() -> Self {
        AfterEffectL
    }
}

impl AfterEffect for AfterEffectL {
    fn score_times_1p_tfn(&self, _stats: &TermStats) -> f64 {
        1.0
    }

    fn code(&self) -> &'static str {
        "L"
    }

    fn clone_box(&self) -> Box<dyn AfterEffect> {
        Box::new(*self)
    }
}

/// The length normalization, Lucene's `Normalization`.
///
/// Turns a raw term frequency and a document length into the normalized `tfn`
/// the basic model scores.
pub trait Normalization: fmt::Debug + Send + Sync {
    /// The normalized term frequency, Lucene's `tfn`.
    fn tfn(&self, stats: &TermStats, tf: f64, len: f64) -> f64;

    /// The formula's code, Lucene's `toString`; it carries the parameters.
    fn code(&self) -> String;

    /// Duplicates this normalization as a trait object.
    fn clone_box(&self) -> Box<dyn Normalization>;
}

impl Clone for Box<dyn Normalization> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl fmt::Display for dyn Normalization {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code())
    }
}

/// No second normalization: `tfn = tf`, Lucene's `Normalization.NoNormalization`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoNormalization;

impl NoNormalization {
    /// Creates the normalization.
    pub const fn new() -> Self {
        NoNormalization
    }
}

impl Normalization for NoNormalization {
    fn tfn(&self, _stats: &TermStats, tf: f64, _len: f64) -> f64 {
        tf
    }

    fn code(&self) -> String {
        String::new()
    }

    fn clone_box(&self) -> Box<dyn Normalization> {
        Box::new(*self)
    }
}

/// Uniform term-frequency distribution, Lucene's `NormalizationH1`.
///
/// `tfn = tf · c · (avgfl / len)`, the classic inverse-length scaling.
#[derive(Clone, Copy, Debug)]
pub struct NormalizationH1 {
    c: f32,
}

impl Default for NormalizationH1 {
    fn default() -> Self {
        NormalizationH1::new()
    }
}

impl NormalizationH1 {
    /// Creates the normalization with `c = 1`, Lucene's default.
    pub const fn new() -> Self {
        NormalizationH1 { c: 1.0 }
    }

    /// Creates the normalization with an explicit `c`.
    ///
    /// # Panics
    ///
    /// Panics if `c` is not a non-negative finite value.
    pub fn with_c(c: f32) -> Self {
        assert!(
            c.is_finite() && c >= 0.0,
            "illegal c value: {c}, must be a non-negative finite value"
        );
        NormalizationH1 { c }
    }

    /// The hyper-parameter.
    pub const fn c(&self) -> f32 {
        self.c
    }
}

impl Normalization for NormalizationH1 {
    fn tfn(&self, stats: &TermStats, tf: f64, len: f64) -> f64 {
        tf * f64::from(self.c) * (f64::from(stats.average_length) / len)
    }

    fn code(&self) -> String {
        "1".to_string()
    }

    fn clone_box(&self) -> Box<dyn Normalization> {
        Box::new(*self)
    }
}

/// Term frequency inversely related to length, Lucene's `NormalizationH2`.
///
/// `tfn = tf · log2(1 + c · avgfl / len)`.
#[derive(Clone, Copy, Debug)]
pub struct NormalizationH2 {
    c: f32,
}

impl Default for NormalizationH2 {
    fn default() -> Self {
        NormalizationH2::new()
    }
}

impl NormalizationH2 {
    /// Creates the normalization with `c = 1`, Lucene's default.
    pub const fn new() -> Self {
        NormalizationH2 { c: 1.0 }
    }

    /// Creates the normalization with an explicit `c`.
    ///
    /// # Panics
    ///
    /// Panics if `c` is not a non-negative finite value.
    pub fn with_c(c: f32) -> Self {
        assert!(
            c.is_finite() && c >= 0.0,
            "illegal c value: {c}, must be a non-negative finite value"
        );
        NormalizationH2 { c }
    }

    /// The hyper-parameter.
    pub const fn c(&self) -> f32 {
        self.c
    }
}

impl Normalization for NormalizationH2 {
    fn tfn(&self, stats: &TermStats, tf: f64, len: f64) -> f64 {
        tf * log2(1.0 + f64::from(self.c) * f64::from(stats.average_length) / len)
    }

    fn code(&self) -> String {
        "2".to_string()
    }

    fn clone_box(&self) -> Box<dyn Normalization> {
        Box::new(*self)
    }
}

/// Dirichlet-prior normalization, Lucene's `NormalizationH3`.
///
/// `tfn = (tf + mu · ((F + 1) / (T + 1))) / (len + mu) · mu`, where `F` is the
/// term's collection frequency and `T` the field's token count.
#[derive(Clone, Copy, Debug)]
pub struct NormalizationH3 {
    mu: f32,
}

impl Default for NormalizationH3 {
    fn default() -> Self {
        NormalizationH3::new()
    }
}

impl NormalizationH3 {
    /// Creates the normalization with `mu = 800`, Lucene's default.
    pub const fn new() -> Self {
        NormalizationH3 { mu: 800.0 }
    }

    /// Creates the normalization with an explicit `mu`.
    ///
    /// # Panics
    ///
    /// Panics if `mu` is not a non-negative finite value.
    pub fn with_mu(mu: f32) -> Self {
        assert!(
            mu.is_finite() && mu >= 0.0,
            "illegal mu value: {mu}, must be a non-negative finite value"
        );
        NormalizationH3 { mu }
    }

    /// The smoothing parameter.
    pub const fn mu(&self) -> f32 {
        self.mu
    }
}

impl Normalization for NormalizationH3 {
    fn tfn(&self, stats: &TermStats, tf: f64, len: f64) -> f64 {
        let mu = f64::from(self.mu);
        let f = stats.total_term_freq as f64 + 1.0;
        let t = stats.sum_total_term_freq as f64 + 1.0;
        (tf + mu * (f / t)) / (len + mu) * mu
    }

    fn code(&self) -> String {
        format!("3({})", self.mu)
    }

    fn clone_box(&self) -> Box<dyn Normalization> {
        Box::new(*self)
    }
}

/// Pareto-Zipf normalization, Lucene's `NormalizationZ`.
///
/// `tfn = tf · (avgfl / len)^z`; `z` ranges over `(0 .. 0.5)` and measures how
/// language-specific the collection is.
#[derive(Clone, Copy, Debug)]
pub struct NormalizationZ {
    z: f32,
}

impl Default for NormalizationZ {
    fn default() -> Self {
        NormalizationZ::new()
    }
}

impl NormalizationZ {
    /// Creates the normalization with `z = 0.30`, Lucene's default.
    pub const fn new() -> Self {
        NormalizationZ { z: 0.3 }
    }

    /// Creates the normalization with an explicit `z`.
    ///
    /// # Panics
    ///
    /// Panics if `z` is `NaN` or outside `(0 .. 0.5)`.
    pub fn with_z(z: f32) -> Self {
        assert!(
            !z.is_nan() && z > 0.0 && z < 0.5,
            "illegal z value: {z}, must be in the range (0 .. 0.5)"
        );
        NormalizationZ { z }
    }

    /// The hyper-parameter.
    pub const fn z(&self) -> f32 {
        self.z
    }
}

impl Normalization for NormalizationZ {
    fn tfn(&self, stats: &TermStats, tf: f64, len: f64) -> f64 {
        tf * (f64::from(stats.average_length) / len).powf(f64::from(self.z))
    }

    fn code(&self) -> String {
        format!("Z({})", self.z)
    }

    fn clone_box(&self) -> Box<dyn Normalization> {
        Box::new(*self)
    }
}

/// The divergence-from-randomness scoring model, Lucene's `DFRSimilarity`.
///
/// The score is `basic_model.score(tfn, after_effect)`, where `tfn` comes from
/// the normalization. Query boost is applied by the caller in ruscene, so unlike
/// Lucene's version this does not multiply by it.
#[derive(Clone)]
pub struct DFRSimilarity {
    basic_model: Box<dyn BasicModel>,
    after_effect: Box<dyn AfterEffect>,
    normalization: Box<dyn Normalization>,
}

impl DFRSimilarity {
    /// Creates a similarity from its three components.
    pub fn new(
        basic_model: Box<dyn BasicModel>,
        after_effect: Box<dyn AfterEffect>,
        normalization: Box<dyn Normalization>,
    ) -> Self {
        DFRSimilarity {
            basic_model,
            after_effect,
            normalization,
        }
    }

    /// The basic model of the information content.
    pub fn basic_model(&self) -> &dyn BasicModel {
        self.basic_model.as_ref()
    }

    /// The first normalization.
    pub fn after_effect(&self) -> &dyn AfterEffect {
        self.after_effect.as_ref()
    }

    /// The second normalization.
    pub fn normalization(&self) -> &dyn Normalization {
        self.normalization.as_ref()
    }

    /// The components' names, Lucene's `toString`.
    pub fn code(&self) -> String {
        format!(
            "DFR {}{}{}",
            self.basic_model.code(),
            self.after_effect.code(),
            self.normalization.code()
        )
    }
}

impl fmt::Debug for DFRSimilarity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code())
    }
}

impl fmt::Display for DFRSimilarity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code())
    }
}

impl Similarity for DFRSimilarity {
    fn idf(&self, _doc_freq: i64, _doc_count: i64) -> f32 {
        // A DFR model carries its information content inside the score, so
        // there is no separate idf factor to report.
        1.0
    }

    fn score(&self, stats: &TermStats) -> f32 {
        let freq = f64::from(stats.freq);
        let doc_len = f64::from(stats.length);
        // ruscene field lengths can be zero for an empty document, where
        // Lucene's normalization would divide by zero; treat that as no match.
        if freq <= 0.0 || doc_len <= 0.0 {
            return 0.0;
        }
        let tfn = self.normalization.tfn(stats, freq, doc_len);
        let ae_times_1p_tfn = self.after_effect.score_times_1p_tfn(stats);
        self.basic_model.score(stats, tfn, ae_times_1p_tfn) as f32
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
    fn after_effects_match_their_formulas() {
        let stats = stats(1.0, 4.0);
        // (F + 1) / n with F = totalTermFreq + 1 and n = docFreq + 1.
        assert_eq!(AfterEffectB::new().score_times_1p_tfn(&stats), 21.0 / 11.0);
        assert_eq!(AfterEffectL::new().score_times_1p_tfn(&stats), 1.0);
        assert_eq!(AfterEffectB::new().code(), "B");
        assert_eq!(AfterEffectL::new().code(), "L");
    }

    #[test]
    fn normalizations_match_their_formulas() {
        let stats = stats(3.0, 2.0);
        // avgfl = 4, len = 2.
        assert_eq!(NormalizationH1::new().tfn(&stats, 3.0, 2.0), 6.0);
        let h1 = NormalizationH1::with_c(2.0);
        assert_eq!(h1.c(), 2.0);
        assert_eq!(h1.tfn(&stats, 3.0, 2.0), 12.0);

        let h2 = NormalizationH2::new();
        assert_eq!(h2.c(), 1.0);
        assert_eq!(h2.tfn(&stats, 1.0, 2.0), log2(3.0));

        let z = NormalizationZ::new();
        assert_eq!(z.z(), 0.3);
        assert!((z.tfn(&stats, 1.0, 2.0) - 2.0f64.powf(0.3)).abs() < 1e-6);

        let h3 = NormalizationH3::new();
        assert_eq!(h3.mu(), 800.0);
        // (1 + 800 * 20/200) / (10 + 800) * 800 = 81/810 * 800.
        assert_eq!(h3.tfn(&stats, 1.0, 10.0), 80.0);

        assert_eq!(NoNormalization::new().tfn(&stats, 7.0, 10.0), 7.0);
        assert_eq!(NoNormalization::new().code(), "");
        assert_eq!(NormalizationH3::new().code(), "3(800)");
        assert_eq!(NormalizationZ::new().code(), "Z(0.3)");
    }

    #[test]
    fn basic_models_match_their_formulas() {
        let stats = stats(1.0, 4.0);
        let (n, f, df) = (100.0f64, 19.0f64, 10.0f64);

        // G: (A + B) / 2 at tfn = 1.
        let lambda = (f + 1.0) / (n + f + 1.0);
        let (a, b) = (log2(lambda + 1.0), log2((1.0 + lambda) / lambda));
        let g = BasicModelG::new().score(&stats, 1.0, 1.0);
        assert!((g - (a + b) / 2.0).abs() < 1e-12);
        // At tfn = 0 the G score is A, the raw information content.
        let g0 = BasicModelG::new().score(&stats, 0.0, 1.0);
        assert!((g0 - a).abs() < 1e-12);

        let ia = log2(1.0 + (n + 1.0) / (f + 0.5));
        let if_score = BasicModelIF::new().score(&stats, 1.0, 1.0);
        assert!((if_score - ia * 0.5).abs() < 1e-12);
        assert!((BasicModelIF::new().score(&stats, 0.0, 1.0)).abs() < 1e-12);

        let in_a = log2((n + 1.0) / (df + 0.5));
        let in_score = BasicModelIn::new().score(&stats, 1.0, 1.0);
        assert!((in_score - in_a * 0.5).abs() < 1e-12);

        let ne = n * (1.0 - ((n - 1.0) / n).powf(f));
        let ine_a = log2((n + 1.0) / (ne + 0.5));
        let ine = BasicModelIne::new().score(&stats, 1.0, 1.0);
        assert!((ine - ine_a * 0.5).abs() < 1e-12);

        assert_eq!(BasicModelG::new().code(), "G");
        assert_eq!(BasicModelIF::new().code(), "I(F)");
        assert_eq!(BasicModelIn::new().code(), "I(n)");
        assert_eq!(BasicModelIne::new().code(), "I(ne)");
    }

    #[test]
    fn basic_models_are_non_decreasing_in_tfn() {
        let stats = stats(1.0, 4.0);
        for model in [
            Box::new(BasicModelG::new()) as Box<dyn BasicModel>,
            Box::new(BasicModelIF::new()),
            Box::new(BasicModelIn::new()),
            Box::new(BasicModelIne::new()),
        ] {
            let mut previous = f64::NEG_INFINITY;
            for tfn in [0.0, 0.25, 0.5, 1.0, 2.0, 5.0, 20.0] {
                let score = model.score(&stats, tfn, 1.0);
                assert!(
                    score >= previous - 1e-12,
                    "{} decreased at tfn={tfn}: {score} < {previous}",
                    model.code()
                );
                previous = score;
            }
        }
    }

    #[test]
    fn drf_wires_the_components_together() {
        let stats = stats(1.0, 4.0);
        let similarity = DFRSimilarity::new(
            Box::new(BasicModelIn::new()),
            Box::new(AfterEffectB::new()),
            Box::new(NormalizationH2::new()),
        );
        assert_eq!(similarity.code(), "DFR I(n)B2");
        assert_eq!(similarity.basic_model().code(), "I(n)");
        assert_eq!(similarity.after_effect().code(), "B");
        assert_eq!(similarity.normalization().code(), "2");

        // The score is the basic model applied to the normalized term frequency
        // and the after effect's factor.
        let tfn = NormalizationH2::new().tfn(&stats, 1.0, 4.0);
        let ae = AfterEffectB::new().score_times_1p_tfn(&stats);
        let expected = BasicModelIn::new().score(&stats, tfn, ae);
        assert!((f64::from(similarity.score(&stats)) - expected).abs() < 1e-6);
    }

    #[test]
    fn drf_scores_higher_for_more_occurrences() {
        let similarity = DFRSimilarity::new(
            Box::new(BasicModelIne::new()),
            Box::new(AfterEffectL::new()),
            Box::new(NormalizationH1::new()),
        );
        let once = similarity.score(&stats(1.0, 4.0));
        let thrice = similarity.score(&stats(3.0, 4.0));
        assert!(thrice > once);
    }

    #[test]
    fn drf_guards_empty_documents() {
        let similarity = DFRSimilarity::new(
            Box::new(BasicModelG::new()),
            Box::new(AfterEffectL::new()),
            Box::new(NormalizationH1::new()),
        );
        assert_eq!(similarity.score(&stats(1.0, 0.0)), 0.0);
        assert_eq!(similarity.score(&stats(0.0, 4.0)), 0.0);
    }

    #[test]
    fn drf_clones_through_the_trait_object() {
        let similarity = DFRSimilarity::new(
            Box::new(BasicModelIne::new()),
            Box::new(AfterEffectB::new()),
            Box::new(NormalizationZ::new()),
        );
        let boxed: Box<dyn Similarity> = Box::new(similarity.clone());
        let cloned = boxed.clone();
        assert_eq!(format!("{boxed:?}"), "DFR I(ne)BZ(0.3)");
        assert_eq!(
            cloned.score(&stats(2.0, 4.0)),
            similarity.score(&stats(2.0, 4.0))
        );
    }

    #[test]
    #[should_panic(expected = "illegal c value")]
    fn normalization_h1_rejects_a_bad_c() {
        NormalizationH1::with_c(-1.0);
    }

    #[test]
    #[should_panic(expected = "illegal mu value")]
    fn normalization_h3_rejects_a_bad_mu() {
        NormalizationH3::with_mu(f32::NAN);
    }

    #[test]
    #[should_panic(expected = "illegal z value")]
    fn normalization_z_rejects_a_bad_z() {
        NormalizationZ::with_z(0.5);
    }
}
