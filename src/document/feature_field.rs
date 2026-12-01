//! Static scoring factors stored as term frequencies, Lucene's `FeatureField`
//! and `FeatureQuery`.
//!
//! A feature is a query-independent score such as a pagerank that is combined
//! with a query-dependent score. The value travels in the term frequency of the
//! `feature_name` term of the field, keeping only the top 17 bits of the float,
//! which stores it on 16 bits with a relative precision of `2^-8`. The
//! queries then turn that stored value into a score through one of four
//! functions — linear, logarithmic, saturation or sigmoid — each scaled by a
//! weight.

use super::field::Field;
use super::field_type::FieldType;
use crate::error::{Error, Result};
use crate::index::IndexOptions;
use crate::search::{BoostQuery, Explanation, IndexSearcher, Query};

/// The largest feature frequency, Lucene's `FeatureField.MAX_FREQ`.
///
/// Frequencies above this never occur in practice but the `SimScorer` API can
/// pass `Float.MAX_VALUE` when computing a maximum score.
pub const MAX_FREQ: i32 = (f32::MAX.to_bits() >> 15) as i32;

/// The largest weight a feature query accepts, Lucene's `FeatureField.MAX_WEIGHT`.
pub const MAX_WEIGHT: f32 = 64.0;

/// Decodes a feature value from a term frequency, Lucene's
/// `FeatureField.decodeFeatureValue`.
///
/// The frequency holds the top bits of the float's representation, so the value
/// is reconstructed by shifting them back into place.
pub fn decode_feature_value(freq: f32) -> f32 {
    if freq > MAX_FREQ as f32 {
        return f32::MAX;
    }
    let tf = freq as i32;
    f32::from_bits((tf << 15) as u32)
}

/// The term frequency a feature value is stored as, Lucene's
/// `FeatureField.tokenStream` encoding.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the value is not a
/// positive, finite, normal float.
fn feature_frequency(feature_value: f32) -> Result<i32> {
    if !feature_value.is_finite() {
        return Err(Error::illegal_argument(format!(
            "featureValue must be finite, got: {feature_value}"
        )));
    }
    if feature_value < f32::MIN_POSITIVE {
        return Err(Error::illegal_argument(format!(
            "featureValue must be a positive normal float, got: {feature_value} which is less \
             than the minimum positive normal float: {}",
            f32::MIN_POSITIVE
        )));
    }
    Ok((feature_value.to_bits() >> 15) as i32)
}

/// The field type a feature field indexes with, Lucene's `FeatureField`
/// `FIELD_TYPE`/`FIELD_TYPE_STORE_TERM_VECTORS`.
fn feature_field_type(store_term_vectors: bool) -> FieldType {
    FieldType::new()
        .set_indexed(true)
        .set_omit_norms(true)
        .set_index_options(IndexOptions::DocsAndFreqs)
        .set_store_term_vectors(store_term_vectors)
}

/// Creates a feature field, Lucene's `FeatureField(String, String, float)`.
///
/// The feature name is indexed as a term of `field_name`; all features may
/// share one field.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the value is not a
/// positive, finite, normal float.
pub fn feature_field(
    field_name: impl Into<String>,
    feature_name: impl Into<String>,
    feature_value: f32,
) -> Result<Field> {
    feature_field_with_vectors(field_name, feature_name, feature_value, false)
}

/// Creates a feature field that also stores term vectors, Lucene's
/// `FeatureField(String, String, float, boolean)`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the value is not a
/// positive, finite, normal float.
pub fn feature_field_with_vectors(
    field_name: impl Into<String>,
    feature_name: impl Into<String>,
    feature_value: f32,
    store_term_vectors: bool,
) -> Result<Field> {
    let frequency = feature_frequency(feature_value)?;
    Ok(Field::with_type(
        field_name,
        feature_name,
        feature_field_type(store_term_vectors),
    )
    .with_term_frequency(frequency))
}

/// The pivot a saturation or sigmoid query uses when none is given: an
/// approximation of the geometric mean of the feature values, Lucene's
/// `computePivotFeatureValue`.
pub fn compute_pivot_feature_value(
    searcher: &IndexSearcher,
    feature_field: &str,
    feature_name: &str,
) -> f32 {
    let reader = searcher.reader();
    let doc_freq = reader.doc_freq(feature_field, feature_name);
    if doc_freq == 0 {
        // The term does not exist; the value is never used for scoring, but it
        // must be legal, Lucene returns 1.
        return 1.0;
    }
    let total_term_freq = reader.total_term_freq(feature_field, feature_name);
    let average = (total_term_freq as f64 / doc_freq as f64) as f32;
    decode_feature_value(average)
}

/// How a feature value is turned into a score, Lucene's
/// `FeatureField.FeatureFunction`.
#[derive(Clone, Debug, PartialEq)]
pub enum FeatureFunction {
    /// `w * S`.
    Linear,
    /// `w * log(a + S)`.
    Log {
        /// The scaling factor added before the logarithm, `a >= 1`.
        scaling_factor: f32,
    },
    /// `w * S / (S + k)`.
    Saturation {
        /// The field the feature is stored in, needed to compute a default
        /// pivot.
        field: String,
        /// The feature's name.
        feature: String,
        /// The pivot `k`; `None` asks for the index-derived default, which is
        /// resolved when the query runs.
        pivot: Option<f32>,
    },
    /// `w * S^a / (S^a + k^a)`.
    Sigmoid {
        /// The pivot `k` at which the score is half the weight.
        pivot: f32,
        /// The exponent `a`.
        exponent: f32,
    },
}

impl FeatureFunction {
    /// Resolves a default pivot against the index, Lucene's
    /// `FeatureFunction.rewrite`.
    fn resolve(&self, searcher: &IndexSearcher) -> Result<FeatureFunction> {
        match self {
            FeatureFunction::Saturation {
                field,
                feature,
                pivot: None,
            } => Ok(FeatureFunction::Saturation {
                field: field.clone(),
                feature: feature.clone(),
                pivot: Some(compute_pivot_feature_value(searcher, field, feature)),
            }),
            other => Ok(other.clone()),
        }
    }

    /// The function's name, Lucene's `toString`.
    pub fn name(&self) -> String {
        match self {
            FeatureFunction::Linear => "LinearFunction".to_string(),
            FeatureFunction::Log { scaling_factor } => {
                format!("LogFunction(scalingFactor={scaling_factor})")
            }
            FeatureFunction::Saturation { pivot, .. } => {
                let pivot = match pivot {
                    Some(pivot) => pivot.to_string(),
                    None => "null".to_string(),
                };
                format!("SaturationFunction(pivot={pivot})")
            }
            FeatureFunction::Sigmoid { pivot, exponent } => {
                format!("SigmoidFunction(pivot={pivot}, a={exponent})")
            }
        }
    }

    /// Scores a decoded feature value, Lucene's `SimScorer.score` with a weight
    /// of `1`; the weight is applied by a surrounding boost.
    pub fn score(&self, feature_value: f32) -> f32 {
        match self {
            FeatureFunction::Linear => feature_value,
            // `scalingFactor + f` is a single-precision sum, promoted to double
            // only for the logarithm, exactly as in Java.
            FeatureFunction::Log { scaling_factor } => {
                ((scaling_factor + feature_value) as f64).ln() as f32
            }
            FeatureFunction::Saturation { pivot, .. } => {
                let pivot = pivot.unwrap_or(1.0);
                // Written as `1 - k / (f + k)` so it cannot decrease with `f`
                // in spite of rounding, Lucene's comment.
                1.0 - pivot / (feature_value + pivot)
            }
            FeatureFunction::Sigmoid { pivot, exponent } => {
                let pivot_pa = (*pivot as f64).powf(*exponent as f64);
                let f_pa = (feature_value as f64).powf(*exponent as f64);
                (1.0 - pivot_pa / (f_pa + pivot_pa)) as f32
            }
        }
    }

    /// The explanation's children, Lucene's `FeatureFunction.explain`.
    fn details(&self, feature_value: f32) -> Vec<Explanation> {
        match self {
            FeatureFunction::Linear => vec![Explanation::new(feature_value, "S, feature value")],
            FeatureFunction::Log { scaling_factor } => vec![
                Explanation::new(*scaling_factor, "a, scaling factor"),
                Explanation::new(feature_value, "S, feature value"),
            ],
            FeatureFunction::Saturation { pivot, .. } => vec![
                Explanation::new(pivot.unwrap_or(1.0), "k, pivot feature value"),
                Explanation::new(feature_value, "S, feature value"),
            ],
            FeatureFunction::Sigmoid { pivot, exponent } => vec![
                Explanation::new(*pivot, "k, pivot feature value"),
                Explanation::new(*exponent, "a, exponent"),
                Explanation::new(feature_value, "S, feature value"),
            ],
        }
    }
}

/// Scores documents by a static feature, Lucene's `FeatureQuery`.
///
/// The score is the [`FeatureFunction`] applied to the feature value carried by
/// the term frequency of `feature_name` in `field_name`. Documents without the
/// feature do not match.
#[derive(Clone, Debug, PartialEq)]
pub struct FeatureQuery {
    field_name: String,
    feature_name: String,
    function: FeatureFunction,
}

impl FeatureQuery {
    /// Creates a query scoring the `feature_name` feature of `field_name`
    /// through `function`.
    pub fn new(
        field_name: impl Into<String>,
        feature_name: impl Into<String>,
        function: FeatureFunction,
    ) -> Self {
        FeatureQuery {
            field_name: field_name.into(),
            feature_name: feature_name.into(),
            function,
        }
    }

    /// The field the features are stored in.
    pub fn field(&self) -> &str {
        &self.field_name
    }

    /// The feature being scored.
    pub fn feature(&self) -> &str {
        &self.feature_name
    }

    /// The function turning the feature value into a score.
    pub fn function(&self) -> &FeatureFunction {
        &self.function
    }
}

impl Query for FeatureQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let function = self.function.resolve(searcher)?;
        let reader = searcher.reader();
        let mut results: Vec<(i32, f32)> = reader
            .term_frequencies(&self.field_name, &self.feature_name)?
            .into_iter()
            .map(|(doc, freq)| {
                let feature_value = decode_feature_value(freq as f32);
                (doc, function.score(feature_value))
            })
            .collect();
        results.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "FeatureQuery(field={}, feature={}, function={})",
            self.field_name,
            self.feature_name,
            self.function.name()
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        vec![(self.field_name.clone(), self.feature_name.clone())]
    }

    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let reader = searcher.reader();
        let Some(freq) = reader
            .term_frequencies(&self.field_name, &self.feature_name)?
            .into_iter()
            .find(|(candidate, _)| *candidate == doc)
            .map(|(_, freq)| freq)
        else {
            return Ok(Explanation::new(
                0.0,
                format!("no match for {}", self.describe()),
            ));
        };
        let function = self.function.resolve(searcher)?;
        let feature_value = decode_feature_value(freq as f32);
        Ok(Explanation::with_details(
            function.score(feature_value),
            format!(
                "{} on the {} field for the {} feature from:",
                function.name(),
                self.field_name,
                self.feature_name
            ),
            function.details(feature_value),
        ))
    }
}

/// Wraps a feature query in a boost when the weight is not `1`, Lucene's
/// `newLinearQuery` and friends.
fn with_weight(query: FeatureQuery, weight: f32) -> Box<dyn Query> {
    if weight != 1.0 {
        Box::new(BoostQuery::new(Box::new(query), weight))
    } else {
        Box::new(query)
    }
}

/// Validates a feature weight, Lucene's `MAX_WEIGHT` check.
fn check_weight(weight: f32) -> Result<()> {
    if weight <= 0.0 || weight > MAX_WEIGHT {
        return Err(Error::illegal_argument(format!(
            "weight must be in (0, {MAX_WEIGHT}], got: {weight}"
        )));
    }
    Ok(())
}

/// A query scoring documents as `weight * S`, Lucene's
/// `FeatureField.newLinearQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the weight is not in
/// `(0, 64]`.
pub fn new_linear_query(
    field_name: impl Into<String>,
    feature_name: impl Into<String>,
    weight: f32,
) -> Result<Box<dyn Query>> {
    check_weight(weight)?;
    Ok(with_weight(
        FeatureQuery::new(field_name, feature_name, FeatureFunction::Linear),
        weight,
    ))
}

/// A query scoring documents as `weight * log(scaling_factor + S)`, Lucene's
/// `FeatureField.newLogQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the weight is not in
/// `(0, 64]` or the scaling factor is not at least `1`.
pub fn new_log_query(
    field_name: impl Into<String>,
    feature_name: impl Into<String>,
    weight: f32,
    scaling_factor: f32,
) -> Result<Box<dyn Query>> {
    check_weight(weight)?;
    if scaling_factor < 1.0 || !scaling_factor.is_finite() {
        return Err(Error::illegal_argument(format!(
            "scalingFactor must be >= 1, got: {scaling_factor}"
        )));
    }
    Ok(with_weight(
        FeatureQuery::new(
            field_name,
            feature_name,
            FeatureFunction::Log { scaling_factor },
        ),
        weight,
    ))
}

/// A query scoring documents as `weight * S / (S + pivot)`, Lucene's
/// `FeatureField.newSaturationQuery(String, String, float, float)`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the weight is not in
/// `(0, 64]` or the pivot is not positive.
pub fn new_saturation_query(
    field_name: impl Into<String>,
    feature_name: impl Into<String>,
    weight: f32,
    pivot: f32,
) -> Result<Box<dyn Query>> {
    check_weight(weight)?;
    if pivot <= 0.0 || !pivot.is_finite() {
        return Err(Error::illegal_argument(format!(
            "pivot must be > 0, got: {pivot}"
        )));
    }
    let field_name = field_name.into();
    let feature_name = feature_name.into();
    Ok(with_weight(
        FeatureQuery::new(
            field_name.clone(),
            feature_name.clone(),
            FeatureFunction::Saturation {
                field: field_name,
                feature: feature_name,
                pivot: Some(pivot),
            },
        ),
        weight,
    ))
}

/// A saturation query with weight `1` and the index-derived default pivot,
/// Lucene's `FeatureField.newSaturationQuery(String, String)`.
pub fn new_saturation_query_default(
    field_name: impl Into<String>,
    feature_name: impl Into<String>,
) -> Box<dyn Query> {
    let field_name = field_name.into();
    let feature_name = feature_name.into();
    Box::new(FeatureQuery::new(
        field_name.clone(),
        feature_name.clone(),
        FeatureFunction::Saturation {
            field: field_name,
            feature: feature_name,
            pivot: None,
        },
    ))
}

/// A query scoring documents as `weight * S^a / (S^a + pivot^a)`, Lucene's
/// `FeatureField.newSigmoidQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the weight is not in
/// `(0, 64]`, the pivot is not positive, or the exponent is not positive.
pub fn new_sigmoid_query(
    field_name: impl Into<String>,
    feature_name: impl Into<String>,
    weight: f32,
    pivot: f32,
    exponent: f32,
) -> Result<Box<dyn Query>> {
    check_weight(weight)?;
    if pivot <= 0.0 || !pivot.is_finite() {
        return Err(Error::illegal_argument(format!(
            "pivot must be > 0, got: {pivot}"
        )));
    }
    if exponent <= 0.0 || !exponent.is_finite() {
        return Err(Error::illegal_argument(format!(
            "exp must be > 0, got: {exponent}"
        )));
    }
    Ok(with_weight(
        FeatureQuery::new(
            field_name,
            feature_name,
            FeatureFunction::Sigmoid { pivot, exponent },
        ),
        weight,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feature_value_round_trips_through_its_frequency() {
        for value in [1.0f32, 2.0, 0.5, 1e6, 123.456] {
            let freq = feature_frequency(value).unwrap() as f32;
            let decoded = decode_feature_value(freq);
            // Only the top 17 bits survive, so the relative error is 2^-8.
            assert!(
                (decoded - value).abs() / value < 0.004,
                "{value} decoded as {decoded}"
            );
        }
    }

    #[test]
    fn an_exact_power_of_two_round_trips_exactly() {
        for value in [1.0f32, 4.0, 0.25, 1024.0] {
            let freq = feature_frequency(value).unwrap() as f32;
            assert_eq!(decode_feature_value(freq), value, "{value}");
        }
    }

    #[test]
    fn the_frequency_cap_decodes_to_the_float_maximum() {
        assert_eq!(decode_feature_value(MAX_FREQ as f32 + 1.0), f32::MAX);
    }

    #[test]
    fn invalid_feature_values_are_rejected() {
        assert!(feature_frequency(f32::NAN).is_err());
        assert!(feature_frequency(f32::INFINITY).is_err());
        assert!(feature_frequency(0.0).is_err());
        assert!(feature_frequency(-1.0).is_err());
        // A subnormal is below the smallest normal float.
        assert!(feature_frequency(f32::from_bits(1)).is_err());
        assert!(feature_frequency(1.0).is_ok());
    }

    #[test]
    fn the_functions_score_their_formulas() {
        // Linear: w * S with w = 1.
        assert_eq!(FeatureFunction::Linear.score(4.0), 4.0);
        // Saturation at its pivot scores 1/2.
        let saturation = FeatureFunction::Saturation {
            field: "f".to_string(),
            feature: "p".to_string(),
            pivot: Some(3.0),
        };
        assert_eq!(saturation.score(3.0), 0.5);
        assert_eq!(saturation.score(9.0), 0.75);
        // Sigmoid at its pivot also scores 1/2 for any exponent.
        let sigmoid = FeatureFunction::Sigmoid {
            pivot: 3.0,
            exponent: 2.0,
        };
        assert!((sigmoid.score(3.0) - 0.5).abs() < 1e-6);
        // Log with a = 1 and S = e - 1 scores 1.
        let log = FeatureFunction::Log {
            scaling_factor: 1.0,
        };
        assert!((log.score(std::f32::consts::E - 1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_query_factories_validate_their_arguments() {
        assert!(new_linear_query("f", "p", 0.0).is_err());
        assert!(new_linear_query("f", "p", 65.0).is_err());
        assert!(new_linear_query("f", "p", 1.0).is_ok());
        assert!(new_log_query("f", "p", 1.0, 0.5).is_err());
        assert!(new_log_query("f", "p", 1.0, 1.0).is_ok());
        assert!(new_saturation_query("f", "p", 1.0, 0.0).is_err());
        assert!(new_saturation_query("f", "p", 1.0, 2.0).is_ok());
        assert!(new_sigmoid_query("f", "p", 1.0, 2.0, 0.0).is_err());
        assert!(new_sigmoid_query("f", "p", 1.0, 2.0, 1.0).is_ok());
    }

    #[test]
    fn a_weight_of_one_is_not_wrapped_in_a_boost() {
        assert_eq!(
            new_linear_query("f", "p", 1.0).unwrap().describe(),
            "FeatureQuery(field=f, feature=p, function=LinearFunction)"
        );
        assert!(
            new_linear_query("f", "p", 2.0)
                .unwrap()
                .describe()
                .ends_with("^ 2")
        );
    }
}
