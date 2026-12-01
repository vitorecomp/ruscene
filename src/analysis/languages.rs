//! The full analyzers of the language packages whose pieces live in
//! [`super::normalization`], [`super::stemmers`] and [`super::indic`].
//!
//! Each one mirrors the `createComponents` chain of its Lucene analyzer:
//! standard tokenization, lowercasing, decimal-digit folding, the script's
//! normalizer and stemmer, and the language's default stop word list.

use std::collections::BTreeSet;

use super::analyzer::Analyzer;
use super::indic::IndicNormalizationFilter;
use super::normalization::{
    ArabicNormalizationFilter, BengaliNormalizationFilter, HindiNormalizationFilter,
    PersianNormalizationFilter, SoraniNormalizationFilter,
};
use super::standard_analyzer::StandardAnalyzer;
use super::stemmers::{
    ArabicStemFilter, BengaliStemFilter, HindiStemFilter, PersianStemFilter, SoraniStemFilter,
};
use super::token_filter::{
    DecimalDigitFilter, LowerCaseFilter, SetKeywordMarkerFilter, StopFilter, TokenFilter,
};
use super::tokenizer::Token;

/// The Arabic default stop word list.
const ARABIC_STOPWORDS: &str = include_str!("stopwords/ar.txt");
/// The Persian default stop word list.
const PERSIAN_STOPWORDS: &str = include_str!("stopwords/fa.txt");
/// The Sorani default stop word list.
const SORANI_STOPWORDS: &str = include_str!("stopwords/ckb.txt");
/// The Hindi default stop word list.
const HINDI_STOPWORDS: &str = include_str!("stopwords/hi.txt");
/// The Bengali default stop word list.
const BENGALI_STOPWORDS: &str = include_str!("stopwords/bn.txt");

/// Parses a stop word list, Lucene's `WordlistLoader.getWordSet`.
///
/// Lines beginning with `#` are comments; every other line is split on
/// whitespace and each word is kept.
fn parse_wordlist(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        for word in line.split_whitespace() {
            words.push(word.to_string());
        }
    }
    words
}

/// An analyzer made of a standard tokenizer, a stop word set and a stem
/// exclusion set.
///
/// The five language analyzers differ only in the normalizer and stemmer they
/// insert, so they share this state and the [`standard_chain`] builder below.
#[derive(Clone, Debug)]
struct LanguageState {
    stop: StopFilter,
    stem_exclusions: BTreeSet<String>,
}

impl LanguageState {
    fn new(default: &str) -> Self {
        LanguageState {
            stop: StopFilter::new(parse_wordlist(default)),
            stem_exclusions: BTreeSet::new(),
        }
    }

    fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        LanguageState {
            stop: StopFilter::new(stopwords),
            stem_exclusions: BTreeSet::new(),
        }
    }

    fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        LanguageState {
            stop: StopFilter::new(stopwords),
            stem_exclusions: exclusions.into_iter().map(Into::into).collect(),
        }
    }

    /// Runs the common prefix: tokenize, lowercase, fold decimal digits and mark
    /// any stem exclusions.
    fn prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = DecimalDigitFilter::new().filter(tokens);
        if self.stem_exclusions.is_empty() {
            tokens
        } else {
            SetKeywordMarkerFilter::new(self.stem_exclusions.iter().cloned()).filter(tokens)
        }
    }

    fn stop_filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        self.stop.filter(tokens)
    }
}

/// The default Arabic stop words.
pub fn arabic_stopwords() -> Vec<String> {
    parse_wordlist(ARABIC_STOPWORDS)
}

/// The default Persian stop words.
pub fn persian_stopwords() -> Vec<String> {
    parse_wordlist(PERSIAN_STOPWORDS)
}

/// The default Sorani stop words.
pub fn sorani_stopwords() -> Vec<String> {
    parse_wordlist(SORANI_STOPWORDS)
}

/// The default Hindi stop words.
pub fn hindi_stopwords() -> Vec<String> {
    parse_wordlist(HINDI_STOPWORDS)
}

/// The default Bengali stop words.
pub fn bengali_stopwords() -> Vec<String> {
    parse_wordlist(BENGALI_STOPWORDS)
}

/// The Arabic analyzer, Lucene's `ArabicAnalyzer`.
#[derive(Clone, Debug)]
pub struct ArabicAnalyzer {
    state: LanguageState,
}

impl Default for ArabicAnalyzer {
    fn default() -> Self {
        ArabicAnalyzer::new()
    }
}

impl ArabicAnalyzer {
    /// Creates an analyzer using the default Arabic stop words.
    pub fn new() -> Self {
        ArabicAnalyzer {
            state: LanguageState::new(ARABIC_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        ArabicAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        ArabicAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for ArabicAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        let tokens = self.state.stop_filter(tokens);
        let tokens = ArabicNormalizationFilter::new().filter(tokens);
        ArabicStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Persian analyzer, Lucene's `PersianAnalyzer`.
#[derive(Clone, Debug)]
pub struct PersianAnalyzer {
    state: LanguageState,
}

impl Default for PersianAnalyzer {
    fn default() -> Self {
        PersianAnalyzer::new()
    }
}

impl PersianAnalyzer {
    /// Creates an analyzer using the default Persian stop words.
    pub fn new() -> Self {
        PersianAnalyzer {
            state: LanguageState::new(PERSIAN_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        PersianAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        PersianAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for PersianAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        // Persian applies the Arabic normalizer first, then its own.
        let tokens = ArabicNormalizationFilter::new().filter(tokens);
        let tokens = PersianNormalizationFilter::new().filter(tokens);
        let tokens = self.state.stop_filter(tokens);
        PersianStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Sorani (Central Kurdish) analyzer, Lucene's `SoraniAnalyzer`.
#[derive(Clone, Debug)]
pub struct SoraniAnalyzer {
    state: LanguageState,
}

impl Default for SoraniAnalyzer {
    fn default() -> Self {
        SoraniAnalyzer::new()
    }
}

impl SoraniAnalyzer {
    /// Creates an analyzer using the default Sorani stop words.
    pub fn new() -> Self {
        SoraniAnalyzer {
            state: LanguageState::new(SORANI_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SoraniAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        SoraniAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for SoraniAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        // Sorani normalizes before lowercasing, matching its `createComponents`.
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = SoraniNormalizationFilter::new().filter(tokens);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = DecimalDigitFilter::new().filter(tokens);
        let tokens = if self.state.stem_exclusions.is_empty() {
            tokens
        } else {
            SetKeywordMarkerFilter::new(self.state.stem_exclusions.iter().cloned()).filter(tokens)
        };
        let tokens = self.state.stop_filter(tokens);
        SoraniStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Hindi analyzer, Lucene's `HindiAnalyzer`.
#[derive(Clone, Debug)]
pub struct HindiAnalyzer {
    state: LanguageState,
}

impl Default for HindiAnalyzer {
    fn default() -> Self {
        HindiAnalyzer::new()
    }
}

impl HindiAnalyzer {
    /// Creates an analyzer using the default Hindi stop words.
    pub fn new() -> Self {
        HindiAnalyzer {
            state: LanguageState::new(HINDI_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        HindiAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        HindiAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for HindiAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        let tokens = IndicNormalizationFilter::new().filter(tokens);
        let tokens = HindiNormalizationFilter::new().filter(tokens);
        let tokens = self.state.stop_filter(tokens);
        HindiStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Bengali analyzer, Lucene's `BengaliAnalyzer`.
#[derive(Clone, Debug)]
pub struct BengaliAnalyzer {
    state: LanguageState,
}

impl Default for BengaliAnalyzer {
    fn default() -> Self {
        BengaliAnalyzer::new()
    }
}

impl BengaliAnalyzer {
    /// Creates an analyzer using the default Bengali stop words.
    pub fn new() -> Self {
        BengaliAnalyzer {
            state: LanguageState::new(BENGALI_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        BengaliAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        BengaliAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for BengaliAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        let tokens = IndicNormalizationFilter::new().filter(tokens);
        let tokens = BengaliNormalizationFilter::new().filter(tokens);
        let tokens = self.state.stop_filter(tokens);
        BengaliStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(analyzer: &dyn Analyzer, text: &str) -> Vec<String> {
        analyzer.terms("f", text)
    }

    #[test]
    fn wordlist_skips_comments_and_splits_on_whitespace() {
        let words = parse_wordlist("# a comment\nfoo bar\nbaz\n\n# another\n");
        assert_eq!(words, ["foo", "bar", "baz"]);
        assert!(parse_wordlist("").is_empty());
    }

    #[test]
    fn default_stopwords_are_loaded() {
        assert!(arabic_stopwords().len() > 50);
        assert!(persian_stopwords().len() > 100);
        assert!(sorani_stopwords().len() > 20);
        assert!(hindi_stopwords().len() > 100);
        assert!(bengali_stopwords().len() > 50);
    }

    #[test]
    fn arabic_analyzer_normalizes_and_stems() {
        let analyzer = ArabicAnalyzer::new();
        // "والحسن" loses its article, normalizes and stems to "حسن".
        assert_eq!(
            terms(&analyzer, "\u{648}\u{627}\u{644}\u{62d}\u{633}\u{646}"),
            ["\u{62d}\u{633}\u{646}"]
        );
        // Not a stop word and no affixes.
        assert_eq!(
            terms(&analyzer, "\u{643}\u{62a}\u{627}\u{628}"),
            ["\u{643}\u{62a}\u{627}\u{628}"]
        );
    }

    #[test]
    fn persian_analyzer_normalizes_and_stems() {
        let analyzer = PersianAnalyzer::new();
        // Persian yeh and the yeh plural suffix fold away.
        assert_eq!(
            terms(
                &analyzer,
                "\u{634}\u{627}\u{62f}\u{645}\u{627}\u{646}\u{64a}"
            ),
            ["\u{634}\u{627}\u{62f}\u{645}\u{627}\u{646}"]
        );
    }

    #[test]
    fn sorani_analyzer_normalizes_and_stems() {
        let analyzer = SoraniAnalyzer::new();
        // The indefinite singular enclitic is removed after normalization.
        assert_eq!(
            terms(&analyzer, "\u{67e}\u{6cc}\u{627}\u{648}\u{6ce}\u{6a9}"),
            ["\u{67e}\u{6cc}\u{627}\u{648}"]
        );
    }

    #[test]
    fn hindi_analyzer_normalizes_and_stems() {
        let analyzer = HindiAnalyzer::new();
        assert_eq!(
            terms(&analyzer, "\u{932}\u{921}\u{915}\u{93e}"),
            ["\u{932}\u{921}\u{915}"]
        );
    }

    #[test]
    fn bengali_analyzer_normalizes_and_stems() {
        let analyzer = BengaliAnalyzer::new();
        assert_eq!(
            terms(&analyzer, "\u{995}\u{9b0}\u{9bf}"),
            ["\u{995}\u{9b0}"]
        );
    }

    #[test]
    fn stem_exclusions_are_protected() {
        // Excluding "মেয়েরা" keeps it from stemming (a bare analyzer would
        // reduce it to "মে"); an unlisted word still stems. Normalization runs
        // after the marker, so on its own it would not change this term.
        let excluded = "\u{9ae}\u{9c7}\u{9df}\u{9c7}\u{9b0}\u{9be}";
        let analyzer = BengaliAnalyzer::with_stopwords_and_exclusions(
            std::iter::empty::<String>(),
            [excluded],
        );
        assert_eq!(terms(&analyzer, excluded), [excluded]);
        assert_eq!(
            terms(&analyzer, "\u{995}\u{9b0}\u{9bf}"),
            ["\u{995}\u{9b0}"]
        );
    }
}
