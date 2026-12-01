//! The fuzzy analyzing suggester, Lucene's
//! `org.apache.lucene.search.suggest.analyzing.FuzzySuggester`.
//!
//! It is an [`AnalyzingSuggester`] whose lookup widens the query before
//! matching: instead of intersecting the FST with the query's analyzed form, it
//! intersects it with everything within a small edit distance of that form. The
//! dictionary is built exactly as the base suggester builds it — the only
//! difference is the lookup side, which is what the [`LookupHook`] extension
//! points exist for.
//!
//! The distance is measured in bytes, not code points, unless
//! [`unicode_aware`](FuzzySuggester::unicode_aware) is set, in which case the
//! query automaton is rewritten from code points to their UTF-8 encodings
//! before matching. At most [`MAX_SUPPORTED_EDITS`] edits are considered, as in
//! Lucene.

use crate::analysis::{Analyzer, TokenStreamToAutomaton};
use crate::error::{Error, Result};
use crate::suggest::{InputEntry, Lookup, LookupResult};
use crate::util::automaton::operations::{determinize, make_string, union_all};
use crate::util::automaton::{
    Automaton, MAX_CODE_POINT, MAX_DETERMINIZED_STATES, MAX_SUPPORTED_EDITS, Utf32ToUtf8,
    get_finite_strings, levenshtein_automaton,
};
use crate::util::fst::Fst;

use super::analyzing_suggester::{
    AnalyzingSuggester, EXACT_FIRST, LookupHook, PRESERVE_SEP, WeightSurface,
};
use super::fst_util::{Path, intersect_prefix_paths};

/// The default minimum analyzed length a query must reach before any edits are
/// allowed.
pub const DEFAULT_MIN_FUZZY_LENGTH: usize = 3;

/// The default number of leading labels that may not be edited.
pub const DEFAULT_NON_FUZZY_PREFIX: usize = 1;

/// The default maximum number of edits.
pub const DEFAULT_MAX_EDITS: u8 = 1;

/// The default transposition handling, passed to the Levenshtein automaton.
pub const DEFAULT_TRANSPOSITIONS: bool = true;

/// The default for whether the edit distance is measured in code points rather
/// than bytes.
pub const DEFAULT_UNICODE_AWARE: bool = false;

/// The lookup parameters a fuzzy suggester overrides, Lucene's subclass fields.
#[derive(Clone, Copy, Debug)]
struct FuzzyHook {
    max_edits: u8,
    transpositions: bool,
    non_fuzzy_prefix: usize,
    min_fuzzy_length: usize,
    unicode_aware: bool,
}

impl FuzzyHook {
    /// Widens the query automaton into everything within the edit budget,
    /// Lucene's `toLevenshteinAutomata`.
    ///
    /// The query's analyzed forms are enumerated; a form short enough to be
    /// within either threshold survives verbatim, and every longer one keeps its
    /// uneditable prefix and replaces the rest with a Levenshtein automaton. The
    /// alternatives are unioned, so a query that analyzed into several forms
    /// still matches any of their neighbourhoods.
    ///
    /// # Errors
    ///
    /// Propagates the enumeration, construction and union state-cap errors.
    fn to_levenshtein_automaton(self, automaton: &Automaton) -> Result<Automaton> {
        let mut alternatives: Vec<Automaton> = Vec::new();
        for string in get_finite_strings(automaton, usize::MAX)? {
            if string.len() <= self.non_fuzzy_prefix || string.len() < self.min_fuzzy_length {
                alternatives.push(make_string(&string));
                continue;
            }
            // Bytes carry codes up to 255; code points go all the way up.
            let alpha_max = if self.unicode_aware {
                MAX_CODE_POINT
            } else {
                255
            };
            alternatives.push(levenshtein_automaton(
                &string[self.non_fuzzy_prefix..],
                alpha_max,
                self.transpositions,
                self.max_edits,
                &string[..self.non_fuzzy_prefix],
            )?);
        }

        if alternatives.is_empty() {
            // The automaton accepts nothing, so nothing can match.
            return Ok(Automaton::new());
        }
        if alternatives.len() == 1 {
            return Ok(alternatives.pop().expect("one alternative"));
        }
        let union = union_all(&alternatives)?;
        determinize(&union, MAX_DETERMINIZED_STATES)
    }
}

impl LookupHook for FuzzyHook {
    fn convert_automaton(&self, automaton: Automaton) -> Result<Automaton> {
        if self.unicode_aware {
            let converted = Utf32ToUtf8::new().convert(&automaton);
            determinize(&converted, MAX_DETERMINIZED_STATES)
        } else {
            Ok(automaton)
        }
    }

    fn full_prefix_paths(
        &self,
        _prefix_paths: Vec<Path<WeightSurface>>,
        lookup_automaton: &Automaton,
        fst: &Fst<WeightSurface>,
    ) -> Result<Vec<Path<WeightSurface>>> {
        // The exact query's paths are discarded: a fuzzy lookup starts from the
        // widened automaton's paths instead.
        let levenshtein = self.to_levenshtein_automaton(lookup_automaton)?;
        let levenshtein = self.convert_automaton(levenshtein)?;
        Ok(intersect_prefix_paths(&levenshtein, fst))
    }

    fn token_stream_to_automaton(
        &self,
        mut base: TokenStreamToAutomaton,
    ) -> TokenStreamToAutomaton {
        base.set_unicode_arcs(self.unicode_aware);
        base
    }

    fn clone_box(&self) -> Box<dyn LookupHook> {
        Box::new(*self)
    }
}

/// A fuzzy [`AnalyzingSuggester`].
///
/// Built exactly like the base suggester; the fuzzy parameters change only how
/// a query is matched.
pub struct FuzzySuggester {
    suggester: AnalyzingSuggester,
    max_edits: u8,
    transpositions: bool,
    non_fuzzy_prefix: usize,
    min_fuzzy_length: usize,
    unicode_aware: bool,
}

impl std::fmt::Debug for FuzzySuggester {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FuzzySuggester")
            .field("suggester", &self.suggester)
            .field("max_edits", &self.max_edits)
            .field("transpositions", &self.transpositions)
            .field("non_fuzzy_prefix", &self.non_fuzzy_prefix)
            .field("min_fuzzy_length", &self.min_fuzzy_length)
            .field("unicode_aware", &self.unicode_aware)
            .finish()
    }
}

impl FuzzySuggester {
    /// Creates a suggester analyzing both sides with `analyzer`, Lucene's
    /// one-analyzer constructor.
    pub fn new(analyzer: Box<dyn Analyzer>) -> Self {
        Self::with_analyzers(analyzer.clone_box(), analyzer)
    }

    /// Creates a suggester with separate indexing and query analyzers, all
    /// other options at their defaults.
    pub fn with_analyzers(
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
    ) -> Self {
        Self::with_options(
            index_analyzer,
            query_analyzer,
            EXACT_FIRST | PRESERVE_SEP,
            256,
            -1,
            true,
            DEFAULT_MAX_EDITS,
            DEFAULT_TRANSPOSITIONS,
            DEFAULT_NON_FUZZY_PREFIX,
            DEFAULT_MIN_FUZZY_LENGTH,
            DEFAULT_UNICODE_AWARE,
        )
        .expect("the default fuzzy options are valid")
    }

    /// Creates a suggester with every option set explicitly, Lucene's full
    /// constructor.
    ///
    /// `non_fuzzy_prefix` and `min_fuzzy_length` are counts, so Lucene's
    /// rejection of negative values cannot arise here.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the base options are invalid or
    /// when `max_edits` is above [`MAX_SUPPORTED_EDITS`].
    #[allow(clippy::too_many_arguments)]
    pub fn with_options(
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        options: u32,
        max_surface_forms_per_analyzed_form: usize,
        max_graph_expansions: i32,
        preserve_position_increments: bool,
        max_edits: u8,
        transpositions: bool,
        non_fuzzy_prefix: usize,
        min_fuzzy_length: usize,
        unicode_aware: bool,
    ) -> Result<Self> {
        if max_edits > MAX_SUPPORTED_EDITS {
            return Err(Error::illegal_argument(format!(
                "maxEdits must be between 0 and {MAX_SUPPORTED_EDITS} (got {max_edits})"
            )));
        }

        let mut suggester = AnalyzingSuggester::with_options(
            index_analyzer,
            query_analyzer,
            options,
            max_surface_forms_per_analyzed_form,
            max_graph_expansions,
            preserve_position_increments,
        )?;
        suggester.set_hook(Box::new(FuzzyHook {
            max_edits,
            transpositions,
            non_fuzzy_prefix,
            min_fuzzy_length,
            unicode_aware,
        }));

        Ok(FuzzySuggester {
            suggester,
            max_edits,
            transpositions,
            non_fuzzy_prefix,
            min_fuzzy_length,
            unicode_aware,
        })
    }

    /// Builds the dictionary from `entries`, Lucene's `build`.
    ///
    /// # Errors
    ///
    /// Propagates the base suggester's build errors.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = InputEntry>,
    {
        self.suggester.build(entries)
    }

    /// The maximum number of edits a query may differ by.
    pub fn max_edits(&self) -> u8 {
        self.max_edits
    }

    /// Whether an adjacent transposition counts as one edit.
    pub fn transpositions(&self) -> bool {
        self.transpositions
    }

    /// The number of leading labels no edit may touch.
    pub fn non_fuzzy_prefix(&self) -> usize {
        self.non_fuzzy_prefix
    }

    /// The shortest analyzed form that may be edited at all.
    pub fn min_fuzzy_length(&self) -> usize {
        self.min_fuzzy_length
    }

    /// Whether the edit distance is measured in code points instead of bytes.
    pub fn unicode_aware(&self) -> bool {
        self.unicode_aware
    }

    /// The base analyzing suggester the fuzzy lookup wraps.
    pub fn suggester(&self) -> &AnalyzingSuggester {
        &self.suggester
    }
}

impl Lookup for FuzzySuggester {
    fn count(&self) -> usize {
        self.suggester.count()
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        self.suggester.lookup(key, num)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::SimpleAnalyzer;

    /// A fuzzy suggester with the default parameters over `entries`.
    fn fuzzy(entries: &[(&str, i64)]) -> FuzzySuggester {
        fuzzy_with(entries, FuzzyParams::default())
    }

    /// The parameters a test varies, mirroring the oracle's.
    #[derive(Clone, Copy)]
    struct FuzzyParams {
        max_edits: u8,
        transpositions: bool,
        non_fuzzy_prefix: usize,
        min_fuzzy_length: usize,
        unicode_aware: bool,
    }

    impl Default for FuzzyParams {
        fn default() -> Self {
            FuzzyParams {
                max_edits: DEFAULT_MAX_EDITS,
                transpositions: DEFAULT_TRANSPOSITIONS,
                non_fuzzy_prefix: DEFAULT_NON_FUZZY_PREFIX,
                min_fuzzy_length: DEFAULT_MIN_FUZZY_LENGTH,
                unicode_aware: DEFAULT_UNICODE_AWARE,
            }
        }
    }

    fn fuzzy_with(entries: &[(&str, i64)], params: FuzzyParams) -> FuzzySuggester {
        let mut suggester = FuzzySuggester::with_options(
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            EXACT_FIRST | PRESERVE_SEP,
            256,
            -1,
            true,
            params.max_edits,
            params.transpositions,
            params.non_fuzzy_prefix,
            params.min_fuzzy_length,
            params.unicode_aware,
        )
        .expect("valid options");
        suggester
            .build(
                entries
                    .iter()
                    .map(|(term, weight)| InputEntry::new(*term, *weight)),
            )
            .expect("build");
        suggester
    }

    /// The suggested surface forms, best first.
    fn suggestions(suggester: &FuzzySuggester, query: &str) -> Vec<String> {
        suggester
            .lookup(query, 10)
            .expect("lookup")
            .into_iter()
            .map(|result| result.key)
            .collect()
    }

    #[test]
    fn a_one_edit_typo_finds_the_suggestion() {
        let suggester = fuzzy(&[("kitten", 10), ("hello", 5)]);
        // A substitution, an insertion and a deletion each cost one edit.
        assert_eq!(suggestions(&suggester, "kitteh"), ["kitten"]);
        assert_eq!(suggestions(&suggester, "kittten"), ["kitten"]);
        assert_eq!(suggestions(&suggester, "kittn"), ["kitten"]);
        // An unrelated word is still out of reach.
        assert!(suggestions(&suggester, "xyzzy").is_empty());
    }

    #[test]
    fn a_transposition_is_one_edit_only_when_enabled() {
        // `kitetn` swaps the two bytes after `kitt`. Counting a transposition as
        // one edit lets a prefix of `kitten` land in the ball; classic
        // Levenshtein needs two edits everywhere, so nothing matches.
        let transposing = fuzzy(&[("kitten", 10)]);
        assert_eq!(suggestions(&transposing, "kitetn"), ["kitten"]);

        let classic = fuzzy_with(
            &[("kitten", 10)],
            FuzzyParams {
                transpositions: false,
                ..Default::default()
            },
        );
        assert!(suggestions(&classic, "kitetn").is_empty());
    }

    #[test]
    fn two_edits_need_a_raised_budget() {
        // `kxttxn` differs from `kitten` in two places.
        let one = fuzzy(&[("kitten", 10)]);
        assert!(suggestions(&one, "kxttxn").is_empty());
        assert_eq!(one.max_edits(), 1);

        let two = fuzzy_with(
            &[("kitten", 10)],
            FuzzyParams {
                max_edits: 2,
                ..Default::default()
            },
        );
        assert_eq!(suggestions(&two, "kxttxn"), ["kitten"]);
        assert_eq!(two.max_edits(), 2);
    }

    #[test]
    fn the_uneditable_prefix_must_match() {
        // The typo is in the first byte, which the default prefix protects.
        let suggester = fuzzy(&[("kitten", 10)]);
        assert!(suggestions(&suggester, "sitten").is_empty());
        assert_eq!(suggester.non_fuzzy_prefix(), 1);

        let open = fuzzy_with(
            &[("kitten", 10)],
            FuzzyParams {
                non_fuzzy_prefix: 0,
                ..Default::default()
            },
        );
        assert_eq!(suggestions(&open, "sitten"), ["kitten"]);
    }

    #[test]
    fn a_query_below_the_threshold_matches_exactly() {
        let suggester = fuzzy(&[("kitten", 10)]);
        // Two bytes is below the default threshold of three, so the extra byte
        // cannot be edited away and the query has to match exactly.
        assert!(suggestions(&suggester, "ku").is_empty());
        assert_eq!(suggester.min_fuzzy_length(), 3);

        let widened = fuzzy_with(
            &[("kitten", 10)],
            FuzzyParams {
                min_fuzzy_length: 0,
                ..Default::default()
            },
        );
        assert_eq!(suggestions(&widened, "ku"), ["kitten"]);
    }

    #[test]
    fn unicode_aware_measures_code_points() {
        // Dropping `日` is one code-point edit but three byte edits: the byte
        // alphabet cannot reach it and the code-point one can. Both the prefix
        // protection and the fuzzy-length floor are lifted so the comparison is
        // purely about the alphabet: two code points are below the default
        // floor of three, and with it in place neither side would be edited.
        let bytes = fuzzy_with(
            &[("日本語", 10)],
            FuzzyParams {
                non_fuzzy_prefix: 0,
                min_fuzzy_length: 0,
                ..Default::default()
            },
        );
        assert!(suggestions(&bytes, "本語").is_empty());

        let code_points = fuzzy_with(
            &[("日本語", 10)],
            FuzzyParams {
                non_fuzzy_prefix: 0,
                min_fuzzy_length: 0,
                unicode_aware: true,
                ..Default::default()
            },
        );
        assert_eq!(suggestions(&code_points, "本語"), ["日本語"]);
        assert!(code_points.unicode_aware());
    }

    #[test]
    fn completions_are_ranked_by_weight() {
        // `kitte` is a prefix of both keys, so both are completions, and the
        // heavier one leads.
        let suggester = fuzzy(&[("kittea", 5), ("kitteb", 9)]);
        assert_eq!(suggestions(&suggester, "kitte"), ["kitteb", "kittea"]);
    }

    #[test]
    fn the_query_surface_form_leads_its_completions() {
        // With exact-first on, the query's own surface form is pulled out ahead
        // of the longer completion even though it weighs less.
        let suggester = fuzzy(&[("kitten", 5), ("kittens", 9)]);
        assert_eq!(suggestions(&suggester, "kitten"), ["kitten", "kittens"]);
    }

    #[test]
    fn too_many_edits_is_rejected() {
        let error = FuzzySuggester::with_options(
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            EXACT_FIRST | PRESERVE_SEP,
            256,
            -1,
            true,
            3,
            true,
            1,
            3,
            false,
        );
        assert!(error.is_err());
    }

    #[test]
    fn the_defaults_match_lucene() {
        let suggester = FuzzySuggester::new(Box::new(SimpleAnalyzer::new()));
        assert_eq!(suggester.transpositions(), DEFAULT_TRANSPOSITIONS);
        assert_eq!(suggester.min_fuzzy_length(), DEFAULT_MIN_FUZZY_LENGTH);
        assert_eq!(suggester.max_edits(), DEFAULT_MAX_EDITS);
        assert_eq!(suggester.non_fuzzy_prefix(), DEFAULT_NON_FUZZY_PREFIX);
        assert_eq!(suggester.unicode_aware(), DEFAULT_UNICODE_AWARE);
    }
}
