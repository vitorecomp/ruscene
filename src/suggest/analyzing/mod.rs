//! Analyzing suggesters, Lucene's `org.apache.lucene.search.suggest.analyzing`.
//!
//! These suggesters analyze the dictionary's surface forms with the index's
//! analyzer, so a query typed as text finds the same suggestions whether the
//! user typed case, punctuation or extra words — the comparisons happen on the
//! analyzed form while the suggestions come back as the original surface form.
//!
//! [`fst_util`] holds the automaton/FST intersection the lookup side is built
//! on, [`analyzing_suggester`] the first of the suggesters that uses it, and
//! [`fuzzy_suggester`] the one that widens the query to a small edit ball.

pub mod analyzing_suggester;
pub mod blended_infix_suggester;
pub mod free_text_suggester;
pub mod fst_util;
pub mod fuzzy_suggester;
pub mod infix_suggester;
pub mod suggest_stop_filter;

pub use analyzing_suggester::{
    AnalyzingSuggester, EXACT_FIRST, LookupHook, PRESERVE_SEP, WeightSurface, replace_sep,
};
pub use blended_infix_suggester::{
    BlendedInfixSuggester, BlenderType, DEFAULT_EXPONENT, DEFAULT_NUM_FACTOR, LINEAR_COEF,
};
pub use free_text_suggester::{ALPHA, DEFAULT_GRAMS, DEFAULT_SEPARATOR, FreeTextSuggester};
pub use fst_util::{Path, intersect_prefix_paths};
pub use fuzzy_suggester::{
    DEFAULT_MAX_EDITS, DEFAULT_MIN_FUZZY_LENGTH, DEFAULT_NON_FUZZY_PREFIX, DEFAULT_TRANSPOSITIONS,
    DEFAULT_UNICODE_AWARE, FuzzySuggester,
};
pub use infix_suggester::{
    AnalyzingInfixSuggester, CONTEXTS_FIELD_NAME, DEFAULT_ALL_TERMS_REQUIRED,
    DEFAULT_CLOSE_INDEX_WRITER_ON_BUILD, DEFAULT_HIGHLIGHT, DEFAULT_MIN_PREFIX_CHARS,
    EXACT_TEXT_FIELD_NAME, HitContext, InfixHook, InfixLookupResult, PAYLOADS_FIELD_NAME,
    TEXT_FIELD_NAME, TEXTGRAMS_FIELD_NAME, WEIGHT_FIELD_NAME,
};
pub use suggest_stop_filter::SuggestStopFilter;
