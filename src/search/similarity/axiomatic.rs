//! Axiomatic retrieval models, Lucene's `Axiomatic` family.
//!
//! Fang and Zhai's axiomatic approach starts from BM25, pivoted length
//! normalization and the Dirichlet language model, then modifies individual
//! components so they satisfy a set of retrieval axioms. The score multiplies
//! four components and subtracts a fifth:
//!
//! ```text
//! score = tf · ln · tfln · idf - gamma
//! ```
//!
//! Each model fills the components differently, so each is a struct here that
//! implements [`AxiomaticModel`] for the components and gets its [`Similarity`]
//! implementation from one of the two helper macros below.

use std::fmt;

use super::{Similarity, TermStats};

/// The hyper-parameters shared by every axiomatic model.
///
/// * `s` — the growth function's parameter, in `[0, 1]`.
/// * `k` — the primitive weighting function's parameter, in `[0, 1]`.
/// * `query_len` — the query length, Lucene's `queryLen`.
#[derive(Clone, Copy, Debug)]
pub struct AxiomaticConfig {
    s: f32,
    k: f32,
    query_len: i32,
}

impl Default for AxiomaticConfig {
    fn default() -> Self {
        AxiomaticConfig::new(0.25, 1, 0.35)
    }
}

impl AxiomaticConfig {
    /// Creates a configuration, Lucene's
    /// `Axiomatic(float s, int queryLen, float k)`.
    ///
    /// # Panics
    ///
    /// Panics if `s` or `k` is outside `[0, 1]`, or if `query_len` is negative.
    pub fn new(s: f32, query_len: i32, k: f32) -> Self {
        assert!(
            s.is_finite() && (0.0..=1.0).contains(&s),
            "illegal s value: {s}, must be between 0 and 1"
        );
        assert!(
            k.is_finite() && (0.0..=1.0).contains(&k),
            "illegal k value: {k}, must be between 0 and 1"
        );
        assert!(
            query_len >= 0,
            "illegal query length value: {query_len}, must be larger 0"
        );
        AxiomaticConfig { s, k, query_len }
    }

    /// Creates a configuration from `s` alone, Lucene's `Axiomatic(float s)`.
    pub fn with_s(s: f32) -> Self {
        AxiomaticConfig::new(s, 1, 0.35)
    }

    /// The growth function's parameter.
    pub const fn s(&self) -> f32 {
        self.s
    }

    /// The primitive weighting function's parameter.
    pub const fn k(&self) -> f32 {
        self.k
    }

    /// The query length.
    pub const fn query_len(&self) -> i32 {
        self.query_len
    }
}

/// The components of an axiomatic model, Lucene's `Axiomatic` abstract methods.
pub trait AxiomaticModel: fmt::Debug + Send + Sync {
    /// The model's hyper-parameters.
    fn config(&self) -> AxiomaticConfig;

    /// The term-frequency component, Lucene's `tf`.
    fn tf(&self, stats: &TermStats, freq: f64, doc_len: f64) -> f64;

    /// The document-length component, Lucene's `ln`.
    fn ln(&self, stats: &TermStats, freq: f64, doc_len: f64) -> f64;

    /// The mixed term-frequency and document-length component, Lucene's
    /// `tfln`.
    fn tfln(&self, stats: &TermStats, freq: f64, doc_len: f64) -> f64;

    /// The inverse-document-frequency component.
    ///
    /// Lucene spells this `idf(stats, freq, docLen)`, but every axiomatic model
    /// computes it from `N` and `n` alone, so it is expressed that way here.
    fn inverse_document_frequency(&self, doc_count: i64, doc_freq: i64) -> f64;

    /// The gamma component; only the F3 models use it, so it defaults to zero.
    fn gamma(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        0.0
    }

    /// The model's name, Lucene's `toString`.
    fn code(&self) -> &'static str;

    /// Scores one term occurrence, Lucene's `Axiomatic.score`.
    ///
    /// The result is clamped at zero because the F3 gamma component can drive
    /// the raw score negative.
    fn axiomatic_score(&self, stats: &TermStats) -> f32 {
        let freq = f64::from(stats.freq);
        let doc_len = f64::from(stats.length);
        // A zero-length field, or one with no average length recorded, cannot be
        // normalized; an absent term is no match.
        if freq <= 0.0 || doc_len <= 0.0 || stats.average_length <= 0.0 {
            return 0.0;
        }
        let raw = self.tf(stats, freq, doc_len)
            * self.ln(stats, freq, doc_len)
            * self.tfln(stats, freq, doc_len)
            * self.inverse_document_frequency(stats.doc_count, stats.doc_freq)
            - self.gamma(stats, freq, doc_len);
        raw.max(0.0) as f32
    }
}

/// Gives an [`AxiomaticModel`] the [`Similarity`] implementation it inherits in
/// Lucene.
///
/// The model's idf component doubles as the similarity's idf, which keeps the
/// explanations meaningful; the boost is applied by the caller.
macro_rules! axiomatic_similarity {
    ($($model:ty),* $(,)?) => {
        $(
            impl Similarity for $model {
                fn idf(&self, doc_freq: i64, doc_count: i64) -> f32 {
                    self.inverse_document_frequency(doc_count, doc_freq) as f32
                }

                fn score(&self, stats: &TermStats) -> f32 {
                    self.axiomatic_score(stats)
                }

                fn clone_box(&self) -> Box<dyn Similarity> {
                    Box::new(self.clone())
                }
            }
        )*
    };
}

/// The `F1EXP` model, Lucene's `AxiomaticF1EXP`.
///
/// Combines a saturated term-frequency component with a pivoted length
/// normalization and an exponential idf.
#[derive(Clone, Copy, Debug)]
pub struct AxiomaticF1EXP {
    config: AxiomaticConfig,
}

impl Default for AxiomaticF1EXP {
    fn default() -> Self {
        AxiomaticF1EXP::new()
    }
}

impl AxiomaticF1EXP {
    /// Creates the model with Lucene's defaults.
    pub const fn new() -> Self {
        AxiomaticF1EXP {
            config: AxiomaticConfig {
                s: 0.25,
                k: 0.35,
                query_len: 1,
            },
        }
    }

    /// Creates the model with an explicit configuration.
    pub const fn with_config(config: AxiomaticConfig) -> Self {
        AxiomaticF1EXP { config }
    }
}

impl AxiomaticModel for AxiomaticF1EXP {
    fn config(&self) -> AxiomaticConfig {
        self.config
    }

    fn tf(&self, _stats: &TermStats, freq: f64, _doc_len: f64) -> f64 {
        1.0 + (1.0 + freq.ln()).ln()
    }

    fn ln(&self, stats: &TermStats, _freq: f64, doc_len: f64) -> f64 {
        let average = f64::from(stats.average_length);
        let s = f64::from(self.config.s);
        (average + s) / (average + doc_len * s)
    }

    fn tfln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn inverse_document_frequency(&self, doc_count: i64, doc_freq: i64) -> f64 {
        ((doc_count as f64 + 1.0) / doc_freq as f64).powf(f64::from(self.config.k))
    }

    fn code(&self) -> &'static str {
        "F1EXP"
    }
}

/// The `F1LOG` model, Lucene's `AxiomaticF1LOG`.
///
/// `F1EXP` with a logarithmic idf instead of a power.
#[derive(Clone, Copy, Debug)]
pub struct AxiomaticF1LOG {
    config: AxiomaticConfig,
}

impl Default for AxiomaticF1LOG {
    fn default() -> Self {
        AxiomaticF1LOG::new()
    }
}

impl AxiomaticF1LOG {
    /// Creates the model with Lucene's defaults.
    pub const fn new() -> Self {
        AxiomaticF1LOG {
            config: AxiomaticConfig {
                s: 0.25,
                k: 0.35,
                query_len: 1,
            },
        }
    }

    /// Creates the model with an explicit configuration.
    pub const fn with_config(config: AxiomaticConfig) -> Self {
        AxiomaticF1LOG { config }
    }
}

impl AxiomaticModel for AxiomaticF1LOG {
    fn config(&self) -> AxiomaticConfig {
        self.config
    }

    fn tf(&self, _stats: &TermStats, freq: f64, _doc_len: f64) -> f64 {
        1.0 + (1.0 + freq.ln()).ln()
    }

    fn ln(&self, stats: &TermStats, _freq: f64, doc_len: f64) -> f64 {
        let average = f64::from(stats.average_length);
        let s = f64::from(self.config.s);
        (average + s) / (average + doc_len * s)
    }

    fn tfln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn inverse_document_frequency(&self, doc_count: i64, doc_freq: i64) -> f64 {
        ((doc_count as f64 + 1.0) / doc_freq as f64).ln()
    }

    fn code(&self) -> &'static str {
        "F1LOG"
    }
}

axiomatic_similarity!(AxiomaticF1EXP, AxiomaticF1LOG);

/// The `F2EXP` model, Lucene's `AxiomaticF2EXP`.
///
/// Drops the separate term-frequency and length components and folds both into
/// the mixed component, with an exponential idf.
#[derive(Clone, Copy, Debug)]
pub struct AxiomaticF2EXP {
    config: AxiomaticConfig,
}

impl Default for AxiomaticF2EXP {
    fn default() -> Self {
        AxiomaticF2EXP::new()
    }
}

impl AxiomaticF2EXP {
    /// Creates the model with Lucene's defaults.
    pub const fn new() -> Self {
        AxiomaticF2EXP {
            config: AxiomaticConfig {
                s: 0.25,
                k: 0.35,
                query_len: 1,
            },
        }
    }

    /// Creates the model with an explicit configuration.
    pub const fn with_config(config: AxiomaticConfig) -> Self {
        AxiomaticF2EXP { config }
    }
}

impl AxiomaticModel for AxiomaticF2EXP {
    fn config(&self) -> AxiomaticConfig {
        self.config
    }

    fn tf(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn ln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn tfln(&self, stats: &TermStats, freq: f64, doc_len: f64) -> f64 {
        let s = f64::from(self.config.s);
        let average = f64::from(stats.average_length);
        freq / (freq + s + s * doc_len / average)
    }

    fn inverse_document_frequency(&self, doc_count: i64, doc_freq: i64) -> f64 {
        ((doc_count as f64 + 1.0) / doc_freq as f64).powf(f64::from(self.config.k))
    }

    fn code(&self) -> &'static str {
        "F2EXP"
    }
}

/// The `F2LOG` model, Lucene's `AxiomaticF2LOG`.
///
/// `F2EXP` with a logarithmic idf instead of a power.
#[derive(Clone, Copy, Debug)]
pub struct AxiomaticF2LOG {
    config: AxiomaticConfig,
}

impl Default for AxiomaticF2LOG {
    fn default() -> Self {
        AxiomaticF2LOG::new()
    }
}

impl AxiomaticF2LOG {
    /// Creates the model with Lucene's defaults.
    pub const fn new() -> Self {
        AxiomaticF2LOG {
            config: AxiomaticConfig {
                s: 0.25,
                k: 0.35,
                query_len: 1,
            },
        }
    }

    /// Creates the model with an explicit configuration.
    pub const fn with_config(config: AxiomaticConfig) -> Self {
        AxiomaticF2LOG { config }
    }
}

impl AxiomaticModel for AxiomaticF2LOG {
    fn config(&self) -> AxiomaticConfig {
        self.config
    }

    fn tf(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn ln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn tfln(&self, stats: &TermStats, freq: f64, doc_len: f64) -> f64 {
        let s = f64::from(self.config.s);
        let average = f64::from(stats.average_length);
        freq / (freq + s + s * doc_len / average)
    }

    fn inverse_document_frequency(&self, doc_count: i64, doc_freq: i64) -> f64 {
        ((doc_count as f64 + 1.0) / doc_freq as f64).ln()
    }

    fn code(&self) -> &'static str {
        "F2LOG"
    }
}

/// The `F3EXP` model, Lucene's `AxiomaticF3EXP`.
///
/// The only model with a gamma component, which penalizes documents whose
/// length differs from the query length; it can push the score to zero.
#[derive(Clone, Copy, Debug)]
pub struct AxiomaticF3EXP {
    config: AxiomaticConfig,
}

impl AxiomaticF3EXP {
    /// Creates the model for a query of `query_len` terms, Lucene's
    /// `AxiomaticF3EXP(float s, int queryLen)` with the default `s`.
    pub fn with_query_len(query_len: i32) -> Self {
        AxiomaticF3EXP {
            config: AxiomaticConfig::new(0.25, query_len, 0.35),
        }
    }

    /// Creates the model with an explicit configuration.
    pub const fn with_config(config: AxiomaticConfig) -> Self {
        AxiomaticF3EXP { config }
    }
}

impl AxiomaticModel for AxiomaticF3EXP {
    fn config(&self) -> AxiomaticConfig {
        self.config
    }

    fn tf(&self, _stats: &TermStats, freq: f64, _doc_len: f64) -> f64 {
        1.0 + (1.0 + freq.ln()).ln()
    }

    fn ln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn tfln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn inverse_document_frequency(&self, doc_count: i64, doc_freq: i64) -> f64 {
        ((doc_count as f64 + 1.0) / doc_freq as f64).powf(f64::from(self.config.k))
    }

    fn gamma(&self, stats: &TermStats, _freq: f64, doc_len: f64) -> f64 {
        let s = f64::from(self.config.s);
        let query_len = f64::from(self.config.query_len);
        (doc_len - query_len) * s * query_len / f64::from(stats.average_length)
    }

    fn code(&self) -> &'static str {
        "F3EXP"
    }
}

/// The `F3LOG` model, Lucene's `AxiomaticF3LOG`.
///
/// `F3EXP` with a logarithmic idf instead of a power.
#[derive(Clone, Copy, Debug)]
pub struct AxiomaticF3LOG {
    config: AxiomaticConfig,
}

impl AxiomaticF3LOG {
    /// Creates the model for a query of `query_len` terms, Lucene's
    /// `AxiomaticF3LOG(float s, int queryLen)` with the default `s`.
    pub fn with_query_len(query_len: i32) -> Self {
        AxiomaticF3LOG {
            config: AxiomaticConfig::new(0.25, query_len, 0.35),
        }
    }

    /// Creates the model with an explicit configuration.
    pub const fn with_config(config: AxiomaticConfig) -> Self {
        AxiomaticF3LOG { config }
    }
}

impl AxiomaticModel for AxiomaticF3LOG {
    fn config(&self) -> AxiomaticConfig {
        self.config
    }

    fn tf(&self, _stats: &TermStats, freq: f64, _doc_len: f64) -> f64 {
        1.0 + (1.0 + freq.ln()).ln()
    }

    fn ln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn tfln(&self, _stats: &TermStats, _freq: f64, _doc_len: f64) -> f64 {
        1.0
    }

    fn inverse_document_frequency(&self, doc_count: i64, doc_freq: i64) -> f64 {
        ((doc_count as f64 + 1.0) / doc_freq as f64).ln()
    }

    fn gamma(&self, stats: &TermStats, _freq: f64, doc_len: f64) -> f64 {
        let s = f64::from(self.config.s);
        let query_len = f64::from(self.config.query_len);
        (doc_len - query_len) * s * query_len / f64::from(stats.average_length)
    }

    fn code(&self) -> &'static str {
        "F3LOG"
    }
}

axiomatic_similarity!(
    AxiomaticF2EXP,
    AxiomaticF2LOG,
    AxiomaticF3EXP,
    AxiomaticF3LOG
);

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(freq: f32, length: f32) -> TermStats {
        TermStats::new(freq, length, 4.0, 10, 100)
    }

    #[test]
    fn config_validates_its_parameters() {
        let config = AxiomaticConfig::default();
        assert_eq!(config.s(), 0.25);
        assert_eq!(config.k(), 0.35);
        assert_eq!(config.query_len(), 1);
        assert_eq!(AxiomaticConfig::with_s(0.5).s(), 0.5);
        assert_eq!(AxiomaticConfig::new(0.1, 3, 0.2).query_len(), 3);
    }

    #[test]
    #[should_panic(expected = "illegal s value")]
    fn config_rejects_a_bad_s() {
        AxiomaticConfig::new(1.5, 1, 0.35);
    }

    #[test]
    #[should_panic(expected = "illegal k value")]
    fn config_rejects_a_bad_k() {
        AxiomaticConfig::new(0.25, 1, f32::NAN);
    }

    #[test]
    #[should_panic(expected = "illegal query length value")]
    fn config_rejects_a_negative_query_length() {
        AxiomaticConfig::new(0.25, -1, 0.35);
    }

    #[test]
    fn components_match_their_formulas() {
        let stats = sample(1.0, 4.0);

        // F1: saturated tf, pivoted ln, no tfln.
        let f1 = AxiomaticF1EXP::new();
        assert_eq!(f1.code(), "F1EXP");
        assert_eq!(f1.tf(&stats, 1.0, 4.0), 1.0);
        // (avg + s) / (avg + dl * s) = (4 + 0.25) / (4 + 1) = 0.85.
        assert_eq!(f1.ln(&stats, 1.0, 4.0), 0.85);
        assert_eq!(f1.tfln(&stats, 1.0, 4.0), 1.0);
        // ((N + 1) / n)^k; `k` is a float parameter, so this is approximate.
        assert!((f1.inverse_document_frequency(100, 10) - 10.1f64.powf(0.35)).abs() < 1e-6);

        let f1_log = AxiomaticF1LOG::new();
        assert_eq!(f1_log.code(), "F1LOG");
        assert!((f1_log.inverse_document_frequency(100, 10) - 10.1f64.ln()).abs() < 1e-12);

        // F2: only the mixed component survives.
        let f2 = AxiomaticF2EXP::new();
        assert_eq!(f2.code(), "F2EXP");
        assert_eq!(f2.tf(&stats, 1.0, 4.0), 1.0);
        assert_eq!(f2.ln(&stats, 1.0, 4.0), 1.0);
        // freq / (freq + s + s * dl / avg) = 1 / (1 + 0.25 + 0.25) = 2/3.
        assert_eq!(f2.tfln(&stats, 1.0, 4.0), 2.0 / 3.0);
        assert_eq!(AxiomaticF2LOG::new().code(), "F2LOG");

        // F3: only tf, gamma and the idf.
        let f3 = AxiomaticF3EXP::with_query_len(1);
        assert_eq!(f3.code(), "F3EXP");
        assert_eq!(f3.ln(&stats, 1.0, 4.0), 1.0);
        assert_eq!(f3.tfln(&stats, 1.0, 4.0), 1.0);
        // (dl - queryLen) * s * queryLen / avg = (4 - 1) * 0.25 * 1 / 4.
        assert_eq!(f3.gamma(&stats, 1.0, 4.0), 0.1875);
        assert_eq!(AxiomaticF3LOG::with_query_len(1).code(), "F3LOG");
    }

    #[test]
    fn score_multiplies_the_components() {
        let stats = sample(1.0, 4.0);
        let f1 = AxiomaticF1EXP::new();
        let expected = f1.tf(&stats, 1.0, 4.0)
            * f1.ln(&stats, 1.0, 4.0)
            * f1.tfln(&stats, 1.0, 4.0)
            * f1.inverse_document_frequency(100, 10);
        assert!((f64::from(f1.axiomatic_score(&stats)) - expected).abs() < 1e-6);

        // The F3 gamma is subtracted.
        let f3 = AxiomaticF3LOG::with_query_len(1);
        let f3_stats = sample(2.0, 4.0);
        let expected = f3.tf(&f3_stats, 2.0, 4.0) * f3.inverse_document_frequency(100, 10)
            - f3.gamma(&f3_stats, 2.0, 4.0);
        assert!((f64::from(f3.axiomatic_score(&f3_stats)) - expected).abs() < 1e-6);
    }

    #[test]
    fn score_never_goes_negative() {
        let f3 = AxiomaticF3LOG::with_query_len(1);
        // A 1000-token document against a 1-term query: gamma dominates.
        let long = sample(1.0, 1000.0);
        assert!(
            f3.tf(&long, 1.0, 1000.0) * f3.inverse_document_frequency(100, 10)
                < f3.gamma(&long, 1.0, 1000.0)
        );
        assert_eq!(f3.axiomatic_score(&long), 0.0);
    }

    #[test]
    fn idf_is_the_models_own_component() {
        let f1_exp = AxiomaticF1EXP::new();
        let f1_log = AxiomaticF1LOG::new();
        assert!((f1_exp.idf(10, 100) - 10.1f32.powf(0.35)).abs() < 1e-6);
        assert!((f1_log.idf(10, 100) - 10.1f32.ln()).abs() < 1e-6);
    }

    #[test]
    fn axiomatic_guards_unusable_statistics() {
        let f2 = AxiomaticF2LOG::new();
        assert_eq!(f2.axiomatic_score(&sample(1.0, 0.0)), 0.0);
        assert_eq!(f2.axiomatic_score(&sample(0.0, 4.0)), 0.0);
        let no_average = TermStats::new(1.0, 4.0, 0.0, 10, 100);
        assert_eq!(f2.axiomatic_score(&no_average), 0.0);
    }

    #[test]
    fn axiomatic_clones_through_the_trait_object() {
        let model = AxiomaticF2EXP::with_config(AxiomaticConfig::with_s(0.5));
        assert_eq!(model.code(), "F2EXP");
        assert_eq!(model.config().s(), 0.5);
        let boxed: Box<dyn Similarity> = Box::new(model);
        let cloned = boxed.clone();
        assert_eq!(
            cloned.score(&sample(2.0, 4.0)),
            model.score(&sample(2.0, 4.0))
        );
    }
}
