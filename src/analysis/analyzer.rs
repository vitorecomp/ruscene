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
use super::tokenizer::Token;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
