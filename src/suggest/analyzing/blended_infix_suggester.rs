//! The blended infix suggester, Lucene's
//! `org.apache.lucene.search.suggest.analyzing.BlendedInfixSuggester`.
//!
//! It is [`AnalyzingInfixSuggester`] with a twist: instead of ranking purely by
//! the suggestion's weight, it blends the weight with *where* in the suggestion
//! the query matched. A suggestion whose matching word comes first is worth more
//! than one where it comes fifth, so typing `instant` surfaces
//! "instant coffee" above "a jar of instant coffee".
//!
//! To know where a match fell the suggester stores term vectors with positions
//! for the text fields, asks the index for `num * num_factor` candidates rather
//! than `num`, and rescales each candidate's weight by a coefficient derived from
//! the first matching term's position. The coefficient comes from a
//! [`BlenderType`], or, for [`BlenderType::Custom`], from a subclass overriding
//! the coefficient.
//!
//! Two Lucene quirks are reproduced deliberately: a weight of zero becomes one,
//! and a weight whose magnitude is below `1 / LINEAR_COEF` (ten) is multiplied by
//! `1 / LINEAR_COEF`, so a weight of five counts as fifty. Both keep the blend
//! from being dominated by the weight's scale.
//!
//! Results come back ordered by blended score descending, then by key
//! descending, then by payload; unlike [`AnalyzingInfixSuggester`] they never
//! carry contexts, matching Lucene's `createResults`.

use std::collections::BTreeSet;
use std::fmt;

use super::infix_suggester::{
    AnalyzingInfixSuggester, DEFAULT_ALL_TERMS_REQUIRED, DEFAULT_HIGHLIGHT, HitContext, InfixHook,
    InfixLookupResult, TEXT_FIELD_NAME,
};
use crate::analysis::Analyzer;
use crate::document::FieldType;
use crate::error::Result;
use crate::index::{IndexOptions, IndexReader};
use crate::store::Directory;
use crate::suggest::{InputEntry, Lookup, LookupResult};

/// The coefficient of the linear blend: `1 - LINEAR_COEF * position`.
pub const LINEAR_COEF: f64 = 0.10;

/// The default factor by which the number of searched candidates is multiplied.
pub const DEFAULT_NUM_FACTOR: usize = 10;

/// The default exponent of [`BlenderType::PositionExponentialReciprocal`].
pub const DEFAULT_EXPONENT: f64 = 2.0;

/// How the weight is blended with the match position, Lucene's `BlenderType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlenderType {
    /// Application-dependent; the coefficient is whatever a custom
    /// implementation computes (one, in this base type).
    Custom,
    /// `weight * (1 - 0.10 * position)`.
    PositionLinear,
    /// `weight / (1 + position)`.
    PositionReciprocal,
    /// `weight / pow(1 + position, exponent)`.
    PositionExponentialReciprocal,
}

impl BlenderType {
    /// The default blender, Lucene's one-analyzer constructor choice.
    pub const DEFAULT: BlenderType = BlenderType::PositionLinear;
}

/// A blended infix suggester, Lucene's `BlendedInfixSuggester`.
pub struct BlendedInfixSuggester {
    inner: AnalyzingInfixSuggester,
    num_factor: usize,
    blender_type: BlenderType,
    exponent: f64,
}

impl fmt::Debug for BlendedInfixSuggester {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BlendedInfixSuggester")
            .field("num_factor", &self.num_factor)
            .field("blender_type", &self.blender_type)
            .field("exponent", &self.exponent)
            .finish()
    }
}

impl BlendedInfixSuggester {
    /// Creates a suggester with the linear blender and a factor of ten,
    /// Lucene's one-analyzer constructor.
    pub fn new(directory: Box<dyn Directory>, analyzer: Box<dyn Analyzer>) -> Self {
        Self::with_analyzers(
            directory,
            analyzer.clone_box(),
            analyzer,
            4,
            BlenderType::DEFAULT,
            DEFAULT_NUM_FACTOR,
            false,
        )
    }

    /// Creates a suggester with a blender and a candidate factor, Lucene's
    /// `(dir, indexAnalyzer, queryAnalyzer, minPrefixChars, blenderType, numFactor, commitOnBuild)`.
    pub fn with_analyzers(
        directory: Box<dyn Directory>,
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        min_prefix_chars: usize,
        blender_type: BlenderType,
        num_factor: usize,
        commit_on_build: bool,
    ) -> Self {
        Self::full(
            directory,
            index_analyzer,
            query_analyzer,
            min_prefix_chars,
            blender_type,
            num_factor,
            None,
            commit_on_build,
            DEFAULT_ALL_TERMS_REQUIRED,
            DEFAULT_HIGHLIGHT,
        )
    }

    /// Creates a suggester with every option set explicitly, Lucene's full
    /// constructor.
    ///
    /// `num_factor` multiplies the number of candidates searched; it must be
    /// non-zero, as Lucene's result assembly divides by it.
    #[allow(clippy::too_many_arguments)]
    pub fn full(
        directory: Box<dyn Directory>,
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        min_prefix_chars: usize,
        blender_type: BlenderType,
        num_factor: usize,
        exponent: Option<f64>,
        commit_on_build: bool,
        all_terms_required: bool,
        highlight: bool,
    ) -> Self {
        let mut inner = AnalyzingInfixSuggester::with_options(
            directory,
            index_analyzer,
            query_analyzer,
            min_prefix_chars,
            commit_on_build,
            all_terms_required,
            highlight,
        );
        let exponent = exponent.unwrap_or(DEFAULT_EXPONENT);
        inner.set_hook(Box::new(BlendHook {
            blender_type,
            num_factor,
            exponent,
        }));
        BlendedInfixSuggester {
            inner,
            num_factor,
            blender_type,
            exponent,
        }
    }

    /// The minimum prefix length indexed as n-grams rather than searched as a
    /// prefix.
    pub fn min_prefix_chars(&self) -> usize {
        self.inner.min_prefix_chars()
    }

    /// Whether every query term must match.
    pub fn all_terms_required(&self) -> bool {
        self.inner.all_terms_required()
    }

    /// Whether results are highlighted.
    pub fn highlight(&self) -> bool {
        self.inner.highlight()
    }

    /// The blender this suggester uses.
    pub fn blender_type(&self) -> BlenderType {
        self.blender_type
    }

    /// The factor by which the number of searched candidates is multiplied.
    pub fn num_factor(&self) -> usize {
        self.num_factor
    }

    /// The exponent of [`BlenderType::PositionExponentialReciprocal`].
    pub fn exponent(&self) -> f64 {
        self.exponent
    }

    /// Builds the dictionary from `entries`, Lucene's `build`.
    ///
    /// # Errors
    ///
    /// Propagates any indexing failure.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = InputEntry>,
    {
        self.inner.build(entries)
    }

    /// Adds a suggestion, Lucene's `add`.
    ///
    /// # Errors
    ///
    /// Propagates any indexing failure.
    pub fn add(
        &mut self,
        text: &str,
        contexts: Option<&BTreeSet<String>>,
        weight: i64,
        payload: Option<&[u8]>,
    ) -> Result<()> {
        self.inner.add(text, contexts, weight, payload)
    }

    /// Replaces the suggestion whose text is exactly `text`, Lucene's `update`.
    ///
    /// # Errors
    ///
    /// Propagates any indexing failure.
    pub fn update(
        &mut self,
        text: &str,
        contexts: Option<&BTreeSet<String>>,
        weight: i64,
        payload: Option<&[u8]>,
    ) -> Result<()> {
        self.inner.update(text, contexts, weight, payload)
    }

    /// Commits pending changes, Lucene's `commit`.
    ///
    /// # Errors
    ///
    /// Propagates a commit failure.
    pub fn commit(&mut self) -> Result<()> {
        self.inner.commit()
    }

    /// Reopens the searcher so pending changes become visible.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`](crate::error::Error::IllegalArgument)
    /// when the suggester was never built.
    pub fn refresh(&mut self) -> Result<()> {
        self.inner.refresh()
    }

    /// The number of suggestions indexed, Lucene's `getCount`.
    pub fn get_count(&self) -> usize {
        self.inner.get_count()
    }

    /// Closes the index writer, Lucene's `close`.
    ///
    /// # Errors
    ///
    /// Propagates a failure to commit or release the write lock.
    pub fn close(&mut self) -> Result<()> {
        self.inner.close()
    }

    /// Lookup without contexts, Lucene's `lookup(key, num, allTermsRequired, doHighlight)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`](crate::error::Error::IllegalArgument)
    /// when the suggester was never built.
    pub fn lookup_with(
        &self,
        key: &str,
        contexts: Option<&BTreeSet<String>>,
        num: usize,
        all_terms_required: bool,
        do_highlight: bool,
    ) -> Result<Vec<InfixLookupResult>> {
        self.inner
            .lookup_with(key, contexts, num, all_terms_required, do_highlight)
    }

    /// Lookup with an explicit occurrence for each context.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`](crate::error::Error::IllegalArgument)
    /// when the suggester was never built.
    pub fn lookup_advanced(
        &self,
        key: &str,
        context_info: Option<&std::collections::BTreeMap<String, crate::search::Occur>>,
        num: usize,
        all_terms_required: bool,
        do_highlight: bool,
    ) -> Result<Vec<InfixLookupResult>> {
        self.inner
            .lookup_advanced(key, context_info, num, all_terms_required, do_highlight)
    }

    // PART2
}

/// One blended result, ordered the way Lucene's `LOOKUP_COMP` orders them.
///
/// Declared so the derived ordering compares value, then key, then payload, as
/// Lucene's comparator does; `end` carries the rest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct BlendResult {
    /// The blended score.
    value: i64,
    /// The suggestion's surface form.
    key: String,
    /// The suggestion's payload, if it has one.
    payload: Option<Vec<u8>>,
    /// The highlighted form, if highlighting was requested.
    highlight_key: Option<String>,
}

/// The blend, as an [`InfixHook`] over [`AnalyzingInfixSuggester`].
///
/// It widens the text field type to store term vectors with positions, asks for
/// more candidates, and re-ranks them by the blended score.
#[derive(Clone, Copy, Debug)]
struct BlendHook {
    blender_type: BlenderType,
    num_factor: usize,
    exponent: f64,
}

impl BlendHook {
    /// The coefficient of the first matching term's `position`.
    ///
    /// A suggestion with no matching term leaves `position` at
    /// [`i32::MAX`], which Lucene does too: the coefficient is then whatever the
    /// formula yields for that position.
    fn calculate_coefficient(&self, position: i32) -> f64 {
        let position = f64::from(position);
        match self.blender_type {
            BlenderType::PositionLinear => 1.0 - LINEAR_COEF * position,
            BlenderType::PositionReciprocal => 1.0 / (position + 1.0),
            BlenderType::PositionExponentialReciprocal => {
                1.0 / (position + 1.0).powf(self.exponent)
            }
            BlenderType::Custom => 1.0,
        }
    }

    /// The position of the earliest matching term in `doc`, Lucene's
    /// `createCoefficient`.
    ///
    /// A query term matches a document term when it is the same token, or, for
    /// the unfinished token, when the document term starts with it.
    fn coefficient(
        &self,
        reader: &IndexReader,
        doc: i32,
        matched_tokens: &BTreeSet<String>,
        prefix_token: Option<&str>,
    ) -> f64 {
        let mut position = i32::MAX;
        if let Some(vector) = reader.term_vector(doc, TEXT_FIELD_NAME) {
            for term in &vector.terms {
                let matches = matched_tokens.contains(&term.term)
                    || prefix_token.is_some_and(|prefix| term.term.starts_with(prefix));
                // The first occurrence of the term wins.
                if matches
                    && let Some(&first) = term.positions.first()
                    && first < position
                {
                    position = first;
                }
            }
        }
        self.calculate_coefficient(position)
    }
}

impl InfixHook for BlendHook {
    fn text_field_type(&self, base: FieldType) -> FieldType {
        // The blend needs every match's position, so the text fields keep
        // frequencies and positions and store term vectors.
        base.set_index_options(IndexOptions::DocsAndFreqsAndPositions)
            .set_store_term_vectors(true)
    }

    fn search_count(&self, num: usize) -> usize {
        num.saturating_mul(self.num_factor)
    }

    fn create_results(
        &self,
        context: &HitContext<'_>,
        base: &dyn Fn() -> Result<Vec<InfixLookupResult>>,
    ) -> Result<Vec<InfixLookupResult>> {
        let base_results = base()?;
        // Lucene divides the multiplied count back to the requested one.
        let actual_num = context.num / self.num_factor;
        let reader = context.searcher.reader();
        let mut results: BTreeSet<BlendResult> = BTreeSet::new();

        for (index, &doc) in context.hits.iter().enumerate() {
            let result = &base_results[index];
            let coefficient = if result.key.starts_with(context.key) {
                // A hit that starts with the key keeps its weight.
                1.0
            } else {
                self.coefficient(reader, doc, context.matched_tokens, context.prefix_token)
            };

            // Lucene lifts a zero weight to one, and any weight whose magnitude
            // is below ten to ten times itself, so the blend is not dominated by
            // the weight's scale.
            let mut weight = result.weight;
            if weight == 0 {
                weight = 1;
            }
            let boundary = 1.0 / LINEAR_COEF;
            if (weight as f64) < boundary && (weight as f64) > -boundary {
                weight = (weight as f64 * boundary) as i64;
            }
            let value = (weight as f64 * coefficient) as i64;

            let entry = BlendResult {
                value,
                key: result.key.clone(),
                payload: result.payload.clone(),
                highlight_key: result.highlight_key.clone(),
            };
            if results.len() >= actual_num {
                match results.first() {
                    Some(first) if first.value < entry.value => {
                        results.pop_first();
                    }
                    _ => continue,
                }
            }
            results.insert(entry);
        }

        // Lucene returns the set's descending iteration order.
        Ok(results
            .into_iter()
            .rev()
            .map(|entry| InfixLookupResult {
                key: entry.key,
                highlight_key: entry.highlight_key,
                weight: entry.value,
                payload: entry.payload,
                contexts: None,
            })
            .collect())
    }

    fn clone_box(&self) -> Box<dyn InfixHook> {
        Box::new(*self)
    }
}

impl Lookup for BlendedInfixSuggester {
    fn count(&self) -> usize {
        self.get_count()
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        self.inner
            .lookup_with(key, None, num, self.all_terms_required(), self.highlight())
            .map(|results| {
                results
                    .into_iter()
                    .map(|result| LookupResult {
                        key: result.key,
                        weight: result.weight,
                    })
                    .collect()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::SimpleAnalyzer;
    use crate::store::RamDirectory;

    /// The dictionary the blended oracle cases blend by position.
    const DICTIONARY: &[(&str, i64)] = &[
        ("a jar of instant coffee", 1),
        ("instant coffee", 2),
        ("instant noodles", 3),
        ("coffee instant", 4),
        ("instant", 5),
    ];

    /// An `(blended score, key)` pair, for order-sensitive comparison.
    fn pairs(results: &[InfixLookupResult]) -> Vec<(i64, String)> {
        results
            .iter()
            .map(|result| (result.weight, result.key.clone()))
            .collect()
    }

    /// Builds a blended suggester over `DICTIONARY`.
    fn blended(
        blender_type: BlenderType,
        num_factor: usize,
        exponent: Option<f64>,
    ) -> BlendedInfixSuggester {
        let mut suggester = BlendedInfixSuggester::full(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            4,
            blender_type,
            num_factor,
            exponent,
            false,
            true,
            true,
        );
        suggester
            .build(
                DICTIONARY
                    .iter()
                    .map(|(text, weight)| InputEntry::new(*text, *weight)),
            )
            .unwrap();
        suggester
    }

    #[test]
    fn linear_blend_lifts_early_matches() {
        let suggester = blended(BlenderType::PositionLinear, 10, None);
        let results = suggester
            .lookup_with("instant", None, 10, true, true)
            .unwrap();
        // Weights below ten are multiplied by ten; a suggestion that starts
        // with the key keeps its weight, otherwise the position costs ten per
        // word before the match.
        assert_eq!(
            pairs(&results),
            vec![
                (50, "instant".to_string()),
                (36, "coffee instant".to_string()),
                (30, "instant noodles".to_string()),
                (20, "instant coffee".to_string()),
                (7, "a jar of instant coffee".to_string()),
            ]
        );
    }

    #[test]
    fn reciprocal_and_exponential_blends_differ_from_linear() {
        let reciprocal = blended(BlenderType::PositionReciprocal, 10, None);
        assert_eq!(
            pairs(
                &reciprocal
                    .lookup_with("instant", None, 10, true, false)
                    .unwrap()
            ),
            vec![
                (50, "instant".to_string()),
                (30, "instant noodles".to_string()),
                // A tie is broken by the key, descending.
                (20, "instant coffee".to_string()),
                (20, "coffee instant".to_string()),
                (2, "a jar of instant coffee".to_string()),
            ]
        );
        let exponential = blended(BlenderType::PositionExponentialReciprocal, 10, Some(2.0));
        assert_eq!(
            pairs(
                &exponential
                    .lookup_with("instant", None, 10, true, false)
                    .unwrap()
            ),
            vec![
                (50, "instant".to_string()),
                (30, "instant noodles".to_string()),
                (20, "instant coffee".to_string()),
                (10, "coffee instant".to_string()),
                (0, "a jar of instant coffee".to_string()),
            ]
        );
    }

    #[test]
    fn a_custom_blender_ignores_the_position() {
        let suggester = blended(BlenderType::Custom, 10, None);
        assert_eq!(
            pairs(
                &suggester
                    .lookup_with("instant", None, 10, true, false)
                    .unwrap()
            ),
            vec![
                (50, "instant".to_string()),
                (40, "coffee instant".to_string()),
                (30, "instant noodles".to_string()),
                (20, "instant coffee".to_string()),
                (10, "a jar of instant coffee".to_string()),
            ]
        );
    }

    #[test]
    fn coefficient_formulas() {
        let coefficient = |blender_type, exponent, position| {
            BlendHook {
                blender_type,
                num_factor: 10,
                exponent,
            }
            .calculate_coefficient(position)
        };
        // Linear: 1 - 0.10 * position.
        assert!((coefficient(BlenderType::PositionLinear, 2.0, 0) - 1.0).abs() < 1e-12);
        assert!((coefficient(BlenderType::PositionLinear, 2.0, 3) - 0.7).abs() < 1e-12);
        // Reciprocal: 1 / (position + 1).
        assert_eq!(coefficient(BlenderType::PositionReciprocal, 2.0, 0), 1.0);
        assert_eq!(coefficient(BlenderType::PositionReciprocal, 2.0, 1), 0.5);
        assert_eq!(coefficient(BlenderType::PositionReciprocal, 2.0, 3), 0.25);
        // Exponential reciprocal: 1 / (position + 1) ^ exponent.
        assert_eq!(
            coefficient(BlenderType::PositionExponentialReciprocal, 2.0, 1),
            0.25
        );
        assert_eq!(
            coefficient(BlenderType::PositionExponentialReciprocal, 2.0, 3),
            0.0625
        );
        // Custom: always one.
        assert_eq!(coefficient(BlenderType::Custom, 2.0, 7), 1.0);
    }

    #[test]
    fn the_over_fetch_factor_truncates_the_results() {
        let suggester = blended(BlenderType::PositionLinear, 10, None);
        // Ten candidates are searched, one is returned.
        let results = suggester
            .lookup_with("instant", None, 1, true, false)
            .unwrap();
        assert_eq!(pairs(&results), vec![(50, "instant".to_string())]);
        // Three candidates are returned from thirty searched.
        let results = suggester
            .lookup_with("instant", None, 3, true, false)
            .unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].weight, 50);
        assert_eq!(results[2].key, "instant noodles");
    }

    #[test]
    fn a_zero_weight_is_lifted_to_one() {
        let mut suggester = BlendedInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
        );
        suggester
            .build(vec![
                InputEntry::new("instant", 0),
                InputEntry::new("instant coffee", 2),
                InputEntry::new("a jar of instant coffee", 1),
            ])
            .unwrap();
        let results = suggester
            .lookup_with("instant", None, 10, true, false)
            .unwrap();
        // The zero weight became one, then ten, ranking below the two.
        assert_eq!(
            pairs(&results),
            vec![
                (20, "instant coffee".to_string()),
                (10, "instant".to_string()),
                (7, "a jar of instant coffee".to_string()),
            ]
        );
    }

    #[test]
    fn blended_results_keep_payloads_but_drop_contexts() {
        let mut suggester = BlendedInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
        );
        let entry = |text: &str, weight: i64, payload: &str, contexts: &[&str]| InputEntry {
            term: text.to_string(),
            weight,
            payload: Some(payload.as_bytes().to_vec()),
            contexts: Some(contexts.iter().map(|c| (*c).to_string()).collect()),
        };
        suggester
            .build(vec![
                entry("instant", 5, "aa", &["drink"]),
                entry("instant coffee", 2, "bb", &["drink"]),
                entry("coffee instant", 4, "cc", &["food"]),
            ])
            .unwrap();
        let results = suggester
            .lookup_with("instant", None, 3, true, true)
            .unwrap();
        assert_eq!(
            results
                .iter()
                .map(|result| (result.weight, result.key.clone(), result.payload.clone()))
                .collect::<Vec<_>>(),
            vec![
                (50, "instant".to_string(), Some(b"aa".to_vec())),
                (36, "coffee instant".to_string(), Some(b"cc".to_vec())),
                (20, "instant coffee".to_string(), Some(b"bb".to_vec())),
            ]
        );
        // Contexts are always absent, as Lucene's blended results carry none.
        assert!(results.iter().all(|result| result.contexts.is_none()));
    }

    #[test]
    fn the_lookup_trait_uses_the_blend() {
        let suggester = blended(BlenderType::PositionLinear, 10, None);
        let results = Lookup::lookup(&suggester, "instant", 2).unwrap();
        assert_eq!(
            results,
            vec![
                LookupResult {
                    key: "instant".to_string(),
                    weight: 50,
                },
                LookupResult {
                    key: "coffee instant".to_string(),
                    weight: 36,
                },
            ]
        );
    }
}
