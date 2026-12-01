//! Lucene's `DoubleMetaphoneFilter`, which indexes both Double Metaphone codes.
//!
//! Unlike [`PhoneticFilter`](super::PhoneticFilter) — a thin wrapper over one
//! Commons Codec encoder — this filter is part of Lucene and understands Double
//! Metaphone's two outputs: the primary code and the alternate pronunciation.
//! Both are added at the token's position, the original first when
//! [`inject`](DoubleMetaphoneFilter::inject) is set.

use super::DoubleMetaphone;
use crate::analysis::token_filter::TokenFilter;
use crate::analysis::tokenizer::Token;
use crate::error::{Error, Result};

/// Adds a word's primary and alternate Double Metaphone codes as synonyms, or
/// replaces the word with them, Lucene's `DoubleMetaphoneFilter`.
#[derive(Clone, Debug)]
pub struct DoubleMetaphoneFilter {
    encoder: DoubleMetaphone,
    inject: bool,
}

impl DoubleMetaphoneFilter {
    /// Creates a filter with codes capped at `max_code_length` characters.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `max_code_length` is zero, the
    /// check Lucene makes in its constructor.
    pub fn new(max_code_length: usize, inject: bool) -> Result<Self> {
        if max_code_length < 1 {
            return Err(Error::illegal_argument("maxCodeLength must be >=1"));
        }
        Ok(DoubleMetaphoneFilter {
            encoder: DoubleMetaphone::with_max_code_len(max_code_length),
            inject,
        })
    }

    /// Creates a filter with the four-character default code length.
    pub fn with_default_length(inject: bool) -> Self {
        DoubleMetaphoneFilter {
            encoder: DoubleMetaphone::new(),
            inject,
        }
    }

    /// Whether the original word is kept before the codes.
    pub fn inject(&self) -> bool {
        self.inject
    }

    /// Sets whether the original word is kept before the codes.
    pub fn set_inject(&mut self, inject: bool) {
        self.inject = inject;
    }

    /// The encoder in use.
    pub fn encoder(&self) -> &DoubleMetaphone {
        &self.encoder
    }

    /// The codes to emit for `term`, in order, Lucene's `incrementToken`.
    ///
    /// The alternate code is only offered when the primary differs from the
    /// original term — Lucene guards it that way — and never when the two codes
    /// are equal.
    fn codes(&self, term: &str) -> Vec<String> {
        let primary = self.encoder.double_metaphone(term);
        let alternate = self.encoder.double_metaphone_with(term, true);
        let primary_applies = primary
            .as_deref()
            .is_some_and(|code| !code.is_empty() && code != term);
        if !primary_applies {
            return Vec::new();
        }
        let mut codes = vec![primary.clone().unwrap_or_default()];
        if alternate
            .as_deref()
            .is_some_and(|code| !code.is_empty() && Some(code) != primary.as_deref())
        {
            codes.push(alternate.unwrap_or_default());
        }
        codes
    }
}

impl TokenFilter for DoubleMetaphoneFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut out = Vec::with_capacity(tokens.len());
        for token in tokens {
            if token.term.is_empty() {
                out.push(token);
                continue;
            }
            let codes = self.codes(&token.term);
            if codes.is_empty() {
                out.push(token);
                continue;
            }
            if self.inject {
                out.push(token.clone());
            }
            for code in codes {
                let mut synonym = token.clone();
                synonym.term = code;
                out.push(synonym);
            }
        }
        out
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(term: &str, position: i32) -> Token {
        Token {
            term: term.to_string(),
            position,
            ..Token::default()
        }
    }

    fn terms(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|token| token.term.as_str()).collect()
    }

    #[test]
    fn rejects_a_zero_length() {
        assert!(matches!(
            DoubleMetaphoneFilter::new(0, false).unwrap_err(),
            Error::IllegalArgument(_)
        ));
        assert!(DoubleMetaphoneFilter::new(1, false).is_ok());
    }

    #[test]
    fn injecting_keeps_the_word_then_both_codes() {
        let filter = DoubleMetaphoneFilter::with_default_length(true);
        let filtered = filter.filter(vec![token("Smith", 0)]);
        assert_eq!(terms(&filtered), ["Smith", "SM0", "XMT"]);
        assert!(filtered.iter().all(|token| token.position == 0));
    }

    #[test]
    fn replacing_drops_the_word() {
        let filter = DoubleMetaphoneFilter::with_default_length(false);
        let filtered = filter.filter(vec![token("Smith", 2)]);
        assert_eq!(terms(&filtered), ["SM0", "XMT"]);
        assert!(filtered.iter().all(|token| token.position == 2));
    }

    #[test]
    fn a_single_code_is_emitted_alone() {
        let filter = DoubleMetaphoneFilter::with_default_length(true);
        // "MacDonald" has one code: the alternate matches the primary.
        let filtered = filter.filter(vec![token("MacDonald", 0)]);
        assert_eq!(terms(&filtered), ["MacDonald", "MKTN"]);
    }

    #[test]
    fn an_unchanged_word_is_kept() {
        let filter = DoubleMetaphoneFilter::with_default_length(false);
        // "A" encodes to itself, so nothing is emitted for it.
        let filtered = filter.filter(vec![token("A", 1)]);
        assert_eq!(terms(&filtered), ["A"]);
    }

    #[test]
    fn empty_tokens_pass_through() {
        let filter = DoubleMetaphoneFilter::with_default_length(true);
        let filtered = filter.filter(vec![token("", 0)]);
        assert_eq!(terms(&filtered), [""]);
    }

    #[test]
    fn the_code_length_caps_the_output() {
        let filter = DoubleMetaphoneFilter::new(2, false).unwrap();
        assert_eq!(filter.encoder().max_code_len(), 2);
        let filtered = filter.filter(vec![token("Smith", 0)]);
        assert_eq!(terms(&filtered), ["SM", "XM"]);
    }
}
