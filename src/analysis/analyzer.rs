//! The [`Analyzer`] contract, Lucene's `org.apache.lucene.analysis.Analyzer`.
//!
//! An analyzer turns field text into a sequence of [`Token`]s. This port keeps
//! the interface owned and eager (`Vec<Token>`); Lucene streams tokens through
//! `TokenStream`, but the produced terms are the same and can be swapped for a
//! streaming interface later.
//!
//! Three analyzers are provided:
//!
//! * [`StandardAnalyzer`] — the default; alphanumeric runs, lowercased.
//! * [`KeywordAnalyzer`] — the whole value as a single, unmodified token.
//! * [`WhitespaceAnalyzer`] — split on whitespace, preserving case.
//!
//! [`PerFieldAnalyzerWrapper`] selects an analyzer per field name.

use std::collections::BTreeMap;
use std::fmt;

use super::standard_analyzer::StandardAnalyzer;
use super::token_filter::{StopFilter, TokenFilter};
use super::tokenizer::{Token, Tokenizer};

/// Turns text into indexed tokens.
pub trait Analyzer: fmt::Debug + Send + Sync {
    /// Analyzes `text` from `field` into tokens.
    ///
    /// `field` lets an analyzer behave differently per field, as Lucene's
    /// `PerFieldAnalyzerWrapper` does.
    fn analyze(&self, field: &str, text: &str) -> Vec<Token>;

    /// Analyzes `text` from `field`, returning just the term strings.
    fn terms(&self, field: &str, text: &str) -> Vec<String> {
        self.analyze(field, text)
            .into_iter()
            .map(|token| token.term)
            .collect()
    }

    /// Analyzes `text` from `field` and reports the positions the stream
    /// skipped after its last token, Lucene's `end()`-time
    /// `PositionIncrementAttribute`.
    ///
    /// A filter that drops the stream's trailing tokens leaves this non-zero.
    /// The analyzing suggesters read it to decide whether the text past the
    /// last token becomes a trailing hole — Lucene only adds one when the
    /// stream did *not* end on skipped positions.
    fn analyze_with_end(&self, field: &str, text: &str) -> (Vec<Token>, i32) {
        (self.analyze(field, text), 0)
    }

    /// Duplicates this analyzer, sharing no mutable state.
    fn clone_box(&self) -> Box<dyn Analyzer>;
}

impl Clone for Box<dyn Analyzer> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl Analyzer for StandardAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        self.tokenize(text)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(*self)
    }
}

/// Emits the entire value as a single, unmodified term.
///
/// Lucene's `KeywordAnalyzer`; handy for identifier fields.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeywordAnalyzer;

impl KeywordAnalyzer {
    /// Creates a keyword analyzer.
    pub const fn new() -> Self {
        KeywordAnalyzer
    }
}

impl Analyzer for KeywordAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        if text.is_empty() {
            return Vec::new();
        }
        vec![Token {
            term: text.to_string(),
            position: 0,
            start_offset: 0,
            end_offset: text.len(),
            ..Token::default()
        }]
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(*self)
    }
}

/// Splits text on whitespace, preserving case.
///
/// Lucene's `WhitespaceAnalyzer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WhitespaceAnalyzer;

impl WhitespaceAnalyzer {
    /// Creates a whitespace analyzer.
    pub const fn new() -> Self {
        WhitespaceAnalyzer
    }
}

impl Analyzer for WhitespaceAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut start: Option<usize> = None;

        for (offset, ch) in text.char_indices() {
            if ch.is_whitespace() {
                if let Some(begin) = start.take() {
                    tokens.push(Token {
                        term: text[begin..offset].to_string(),
                        position,
                        start_offset: begin,
                        end_offset: offset,
                        ..Token::default()
                    });
                    position += 1;
                }
            } else if start.is_none() {
                start = Some(offset);
            }
        }
        if let Some(begin) = start {
            tokens.push(Token {
                term: text[begin..].to_string(),
                position,
                start_offset: begin,
                end_offset: text.len(),
                ..Token::default()
            });
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(*self)
    }
}

/// Dispatches to a per-field analyzer, with a fallback default.
///
/// Lucene's `PerFieldAnalyzerWrapper`.
pub struct PerFieldAnalyzerWrapper {
    default: Box<dyn Analyzer>,
    per_field: BTreeMap<String, Box<dyn Analyzer>>,
}

impl PerFieldAnalyzerWrapper {
    /// Creates a wrapper using `default` for fields without an override.
    pub fn new(default: Box<dyn Analyzer>) -> Self {
        PerFieldAnalyzerWrapper {
            default,
            per_field: BTreeMap::new(),
        }
    }

    /// Registers `analyzer` for `field`, returning the wrapper for chaining.
    pub fn with_field(mut self, field: impl Into<String>, analyzer: Box<dyn Analyzer>) -> Self {
        self.per_field.insert(field.into(), analyzer);
        self
    }
}

impl fmt::Debug for PerFieldAnalyzerWrapper {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PerFieldAnalyzerWrapper")
            .field("default", &self.default)
            .field("fields", &self.per_field.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl Analyzer for PerFieldAnalyzerWrapper {
    fn analyze(&self, field: &str, text: &str) -> Vec<Token> {
        match self.per_field.get(field) {
            Some(analyzer) => analyzer.analyze(field, text),
            None => self.default.analyze(field, text),
        }
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(PerFieldAnalyzerWrapper {
            default: self.default.clone(),
            per_field: self
                .per_field
                .iter()
                .map(|(field, analyzer)| (field.clone(), analyzer.clone()))
                .collect(),
        })
    }
}

/// An analyzer that runs another analyzer and then a [`TokenFilter`].
///
/// The Rust equivalent of assembling `TokenStreamComponents` and wrapping the
/// stream in filters.
#[derive(Debug)]
pub struct FilteringAnalyzer {
    inner: Box<dyn Analyzer>,
    filter: Box<dyn TokenFilter>,
}

impl FilteringAnalyzer {
    /// Wraps `inner` with `filter`.
    pub fn new(inner: Box<dyn Analyzer>, filter: Box<dyn TokenFilter>) -> Self {
        FilteringAnalyzer { inner, filter }
    }
}

impl Analyzer for FilteringAnalyzer {
    fn analyze(&self, field: &str, text: &str) -> Vec<Token> {
        self.filter.filter(self.inner.analyze(field, text))
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(FilteringAnalyzer {
            inner: self.inner.clone(),
            filter: self.filter.clone(),
        })
    }
}

/// Splits text into runs of letters and lowercases them.
///
/// Lucene's `SimpleAnalyzer`: a `LetterTokenizer` followed by a lowercase
/// filter. Digits and punctuation separate tokens and are dropped.
#[derive(Clone, Copy, Debug, Default)]
pub struct SimpleAnalyzer;

impl SimpleAnalyzer {
    /// Creates a simple analyzer.
    pub const fn new() -> Self {
        SimpleAnalyzer
    }

    /// Splits `text` into lowercased runs of alphabetic characters.
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut start: Option<usize> = None;

        for (offset, ch) in text.char_indices() {
            if ch.is_alphabetic() {
                if start.is_none() {
                    start = Some(offset);
                }
            } else if let Some(begin) = start.take() {
                tokens.push(simple_token(text, begin, offset, position));
                position += 1;
            }
        }
        if let Some(begin) = start {
            tokens.push(simple_token(text, begin, text.len(), position));
        }
        tokens
    }
}

fn simple_token(text: &str, start: usize, end: usize, position: i32) -> Token {
    Token {
        term: text[start..end].to_lowercase(),
        position,
        start_offset: start,
        end_offset: end,
        ..Token::default()
    }
}

impl Analyzer for SimpleAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        self.tokenize(text)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(*self)
    }
}

/// Truncates a delegate analyzer's output to a maximum number of tokens.
///
/// Lucene's `LimitTokenCountAnalyzer`. It wraps another [`Analyzer`] and keeps
/// only the first `max_token_count` tokens, which is the analyzer-level
/// counterpart of [`LimitTokenCountFilter`](super::token_filter::LimitTokenCountFilter).
///
/// Lucene's `consumeAllTokens` flag decides whether the wrapped stream is
/// drained after enough tokens are seen; the eager model already produced every
/// token, so it changes nothing here and is kept only for parity and for
/// [`consumes_all_tokens`](Self::consumes_all_tokens).
#[derive(Debug)]
pub struct LimitTokenCountAnalyzer {
    delegate: Box<dyn Analyzer>,
    max_token_count: usize,
    consume_all_tokens: bool,
}

impl LimitTokenCountAnalyzer {
    /// Wraps `delegate`, keeping at most `max_token_count` tokens.
    pub fn new(delegate: Box<dyn Analyzer>, max_token_count: usize) -> Self {
        LimitTokenCountAnalyzer {
            delegate,
            max_token_count,
            consume_all_tokens: false,
        }
    }

    /// Wraps `delegate` with an explicit `consume_all_tokens` flag.
    pub fn with_consume_all_tokens(
        delegate: Box<dyn Analyzer>,
        max_token_count: usize,
        consume_all_tokens: bool,
    ) -> Self {
        LimitTokenCountAnalyzer {
            delegate,
            max_token_count,
            consume_all_tokens,
        }
    }

    /// The wrapped analyzer.
    pub fn delegate(&self) -> &dyn Analyzer {
        self.delegate.as_ref()
    }

    /// The maximum number of tokens kept.
    pub fn max_token_count(&self) -> usize {
        self.max_token_count
    }

    /// Whether the wrapped stream is drained after the limit is reached.
    pub fn consumes_all_tokens(&self) -> bool {
        self.consume_all_tokens
    }
}

impl Analyzer for LimitTokenCountAnalyzer {
    fn analyze(&self, field: &str, text: &str) -> Vec<Token> {
        let mut tokens = self.delegate.analyze(field, text);
        tokens.truncate(self.max_token_count);
        tokens
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(LimitTokenCountAnalyzer {
            delegate: self.delegate.clone(),
            max_token_count: self.max_token_count,
            consume_all_tokens: self.consume_all_tokens,
        })
    }
}

/// [`SimpleAnalyzer`] with stop words removed.
///
/// Lucene's `StopAnalyzer`.
#[derive(Clone, Debug)]
pub struct StopAnalyzer {
    stop: StopFilter,
}

impl Default for StopAnalyzer {
    fn default() -> Self {
        StopAnalyzer::english()
    }
}

impl StopAnalyzer {
    /// Creates an analyzer with the standard English stop word set.
    pub fn english() -> Self {
        StopAnalyzer {
            stop: StopFilter::english(),
        }
    }

    /// Creates an analyzer that removes `words`.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        StopAnalyzer {
            stop: StopFilter::new(words),
        }
    }
}

impl Analyzer for StopAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        self.stop.filter(SimpleAnalyzer::new().tokenize(text))
    }

    fn analyze_with_end(&self, _field: &str, text: &str) -> (Vec<Token>, i32) {
        self.stop
            .filter_with_end(SimpleAnalyzer::new().tokenize(text))
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The default English analyzer: lowercase, stop words, then Porter stemming.
///
/// Lucene's `EnglishAnalyzer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnglishAnalyzer;

impl EnglishAnalyzer {
    /// Creates an English analyzer.
    pub const fn new() -> Self {
        EnglishAnalyzer
    }
}

impl Analyzer for EnglishAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = StopFilter::english().filter(tokens);
        super::token_filter::PorterStemFilter::new().filter(tokens)
    }

    fn analyze_with_end(&self, _field: &str, text: &str) -> (Vec<Token>, i32) {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let (tokens, end) = StopFilter::english().filter_with_end(tokens);
        (
            super::token_filter::PorterStemFilter::new().filter(tokens),
            end,
        )
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(*self)
    }
}

/// An analyzer built from a [`Tokenizer`] plus a chain of [`TokenFilter`]s.
///
/// Lucene's `CustomAnalyzer`/`TokenizerChain`: the tokenizer produces the first
/// draft of tokens and each filter reshapes them in order.
pub struct TokenizerAnalyzer {
    tokenizer: Box<dyn Tokenizer>,
    filters: Vec<Box<dyn TokenFilter>>,
}

impl TokenizerAnalyzer {
    /// Creates an analyzer running `tokenizer` first.
    pub fn new(tokenizer: impl Tokenizer + 'static) -> Self {
        TokenizerAnalyzer {
            tokenizer: Box::new(tokenizer),
            filters: Vec::new(),
        }
    }

    /// Appends `filter` to the chain, returning the analyzer for chaining.
    pub fn with_filter(mut self, filter: impl TokenFilter + 'static) -> Self {
        self.filters.push(Box::new(filter));
        self
    }
}

impl fmt::Debug for TokenizerAnalyzer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenizerAnalyzer")
            .field("tokenizer", &self.tokenizer)
            .field("filters", &self.filters)
            .finish()
    }
}

impl Analyzer for TokenizerAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let mut tokens = self.tokenizer.tokenize(text);
        for filter in &self.filters {
            tokens = filter.filter(tokens);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(TokenizerAnalyzer {
            tokenizer: self.tokenizer.clone(),
            filters: self.filters.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_chain_runs_filters_in_order() {
        let analyzer = TokenizerAnalyzer::new(super::super::tokenizer::WhitespaceTokenizer::new())
            .with_filter(super::super::token_filter::LowerCaseFilter::new())
            .with_filter(super::super::token_filter::LengthFilter::new(4, 10));
        assert_eq!(
            analyzer.terms("body", "The Quick Brown Fox"),
            ["quick", "brown"]
        );
    }

    #[test]
    fn keyword_keeps_the_whole_value() {
        let tokens = KeywordAnalyzer::new().analyze("tag", "Hello World");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].term, "Hello World");
    }

    #[test]
    fn whitespace_splits_without_lowercasing() {
        let terms = WhitespaceAnalyzer::new().terms("body", "The Quick  Fox");
        assert_eq!(terms, ["The", "Quick", "Fox"]);
    }

    #[test]
    fn per_field_wrapper_dispatches_by_name() {
        let wrapper = PerFieldAnalyzerWrapper::new(Box::new(StandardAnalyzer::new()))
            .with_field("tag", Box::new(KeywordAnalyzer::new()));

        assert_eq!(wrapper.terms("body", "The Quick"), ["the", "quick"]);
        assert_eq!(wrapper.terms("tag", "The Quick"), ["The Quick"]);
    }

    #[test]
    fn boxed_analyzers_clone() {
        let analyzer: Box<dyn Analyzer> = Box::new(StandardAnalyzer::new());
        let copy = analyzer.clone();
        assert_eq!(copy.terms("body", "Fox"), ["fox"]);
    }

    #[test]
    fn english_analyzer_stops_and_stems() {
        let analyzer = EnglishAnalyzer::new();
        assert_eq!(
            analyzer.terms("body", "The running dogs are jumping"),
            ["run", "dog", "jump"]
        );
    }

    #[test]
    fn limit_token_count_analyzer_truncates_its_delegate() {
        let analyzer = LimitTokenCountAnalyzer::new(Box::new(StandardAnalyzer::new()), 2);
        assert_eq!(
            analyzer.terms("body", "The Quick Brown Fox"),
            ["the", "quick"]
        );
        assert_eq!(analyzer.max_token_count(), 2);
        assert!(!analyzer.consumes_all_tokens());
        assert!(analyzer.delegate().analyze("body", "Fox").len() == 1);

        // A longer limit keeps everything; a zero limit keeps nothing.
        let three = LimitTokenCountAnalyzer::new(Box::new(StandardAnalyzer::new()), 3);
        assert_eq!(
            three.terms("body", "The Quick Brown Fox"),
            ["the", "quick", "brown"]
        );
        let none = LimitTokenCountAnalyzer::with_consume_all_tokens(
            Box::new(StandardAnalyzer::new()),
            0,
            true,
        );
        assert!(none.terms("body", "The Quick Brown Fox").is_empty());
        assert!(none.consumes_all_tokens());

        // Boxed analyzers clone their delegate and settings.
        let boxed: Box<dyn Analyzer> = Box::new(three);
        let copy = boxed.clone();
        assert_eq!(
            copy.terms("body", "The Quick Brown Fox"),
            ["the", "quick", "brown"]
        );
    }
}
