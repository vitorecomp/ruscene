//! Token filters: post-processing steps over a token stream.
//!
//! Lucene chains a tokenizer and several `TokenFilter`s into an analyzer. This
//! port keeps tokens in a `Vec`, so a [`TokenFilter`] is a function over that
//! vector. Filters that drop tokens (like [`StopFilter`]) leave position gaps
//! intact so phrase queries still see the original spacing.

use std::collections::BTreeSet;
use std::fmt;

use super::tokenizer::Token;

/// Transforms a token stream after tokenization.
pub trait TokenFilter: fmt::Debug + Send + Sync {
    /// Applies the filter, returning the surviving (possibly rewritten) tokens.
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token>;

    /// Duplicates this filter.
    fn clone_box(&self) -> Box<dyn TokenFilter>;
}

impl Clone for Box<dyn TokenFilter> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Lowercases every token's term.
#[derive(Clone, Copy, Debug, Default)]
pub struct LowerCaseFilter;

impl LowerCaseFilter {
    /// Creates a lowercasing filter.
    pub const fn new() -> Self {
        LowerCaseFilter
    }
}

impl TokenFilter for LowerCaseFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = token.term.to_lowercase();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Removes tokens that are in a stop word set.
#[derive(Clone, Debug, Default)]
pub struct StopFilter {
    words: BTreeSet<String>,
}

impl StopFilter {
    /// Creates a filter removing every word in `words`.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        StopFilter {
            words: words.into_iter().map(Into::into).collect(),
        }
    }

    /// The standard English stop word set, matching Lucene's `StopAnalyzer`.
    pub fn english() -> Self {
        const ENGLISH: [&str; 33] = [
            "a", "an", "and", "are", "as", "at", "be", "but", "by", "for", "if", "in", "into",
            "is", "it", "no", "not", "of", "on", "or", "such", "that", "the", "their", "then",
            "there", "these", "they", "this", "to", "was", "will", "with",
        ];
        StopFilter::new(ENGLISH)
    }

    /// Whether `word` is a stop word.
    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(word)
    }
}

impl TokenFilter for StopFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .filter(|token| !self.words.contains(&token.term))
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Stems every token's term with the Porter algorithm.
///
/// Lucene's `PorterStemFilter`; expects lowercased English tokens.
#[derive(Clone, Copy, Debug, Default)]
pub struct PorterStemFilter;

impl PorterStemFilter {
    /// Creates a Porter stemming filter.
    pub const fn new() -> Self {
        PorterStemFilter
    }
}

impl TokenFilter for PorterStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = super::porter_stemmer::stem(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Drops tokens whose term is shorter than `min` or longer than `max` bytes.
#[derive(Clone, Copy, Debug)]
pub struct LengthFilter {
    min: usize,
    max: usize,
}

impl LengthFilter {
    /// Creates a length filter over `[min, max]` term lengths.
    pub const fn new(min: usize, max: usize) -> Self {
        LengthFilter { min, max }
    }
}

impl TokenFilter for LengthFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .filter(|token| token.term.len() >= self.min && token.term.len() <= self.max)
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(term: &str, position: i32) -> Token {
        Token {
            term: term.to_string(),
            position,
            start_offset: 0,
            end_offset: 0,
        }
    }

    #[test]
    fn lowercase_rewrites_terms() {
        let tokens = LowerCaseFilter::new().filter(vec![token("Fox", 0), token("DOG", 1)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox", "dog"]);
    }

    #[test]
    fn stop_filter_removes_words_but_keeps_positions() {
        let filter = StopFilter::english();
        let tokens = filter.filter(vec![token("the", 0), token("fox", 1), token("a", 2)]);

        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox"]);
        // The surviving token keeps its original position, leaving a gap.
        assert_eq!(tokens[0].position, 1);
        assert!(filter.contains("the"));
        assert!(!filter.contains("fox"));
    }

    #[test]
    fn porter_filter_stems_terms() {
        let tokens = PorterStemFilter::new().filter(vec![
            token("running", 0),
            token("caresses", 1),
            token("happy", 2),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["run", "caress", "happi"]);
    }

    #[test]
    fn length_filter_bounds_terms() {
        let tokens = LengthFilter::new(2, 3).filter(vec![
            token("a", 0),
            token("ab", 1),
            token("abc", 2),
            token("abcd", 3),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["ab", "abc"]);
    }
}
