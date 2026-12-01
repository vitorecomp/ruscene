//! Phonetic encoding, Lucene's `analysis.phonetic`.
//!
//! Lucene's phonetic module is a thin filter over the encoders in Apache
//! Commons Codec and over the technique's own package, so this port carries
//! both. [`Encoder`] is Commons Codec's interface, with implementations for
//! [`Soundex`], [`RefinedSoundex`], [`Caverphone2`], [`ColognePhonetic`],
//! [`Nysiis`], [`Metaphone`] and [`DoubleMetaphone`]; [`PhoneticFilter`] applies
//! any one of them to a token stream, and [`encoder_by_name`] resolves the
//! short names Lucene's `PhoneticFilterFactory` accepts.
//!
//! Three further filters are Lucene's own rather than thin wrappers, because
//! their encoders return more than one code per word:
//! [`DoubleMetaphoneFilter`] indexes the primary and alternate pronunciations,
//! [`DaitchMokotoffSoundexFilter`] indexes every Daitch–Mokotoff branch, and
//! [`BeiderMorseFilter`] indexes every Beider–Morse interpretation from
//! [`bm`], the port of Commons Codec's Beider–Morse package.

pub mod beider_morse_filter;
pub mod bm;
pub mod caverphone2;
pub mod cologne_phonetic;
pub mod daitch_mokotoff;
pub mod double_metaphone;
pub mod double_metaphone_filter;
pub mod metaphone;
pub mod nysiis;
pub mod refined_soundex;
pub mod soundex;
pub mod soundex_utils;

pub use beider_morse_filter::BeiderMorseFilter;
pub use bm::{
    ANY, BeiderMorseEncoder, DEFAULT_MAX_PHONEMES, Lang, LanguageSet, Languages, NameType, Phoneme,
    PhonemeExpr, PhoneticEngine, RPattern, Rule, RuleType,
};
pub use caverphone2::Caverphone2;
pub use cologne_phonetic::ColognePhonetic;
pub use daitch_mokotoff::{DaitchMokotoffSoundex, DaitchMokotoffSoundexFilter};
pub use double_metaphone::DoubleMetaphone;
pub use double_metaphone_filter::DoubleMetaphoneFilter;
pub use metaphone::Metaphone;
pub use nysiis::Nysiis;
pub use refined_soundex::RefinedSoundex;
pub use soundex::Soundex;

use std::fmt;

use crate::error::{Error, Result};

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Encodes a word into its phonetic code, Commons Codec's `Encoder`.
///
/// A `PhoneticFilter` never fails on an unmappable word — it falls back to the
/// original text — so an implementation reports the failure through the
/// returned [`Result`] rather than panicking.
pub trait Encoder: fmt::Debug + Send + Sync {
    /// Encodes `value`.
    ///
    /// # Errors
    ///
    /// Returns an error when the value cannot be mapped, as Soundex does for a
    /// letter its table does not cover.
    fn encode(&self, value: &str) -> Result<String>;

    /// Duplicates this encoder.
    fn clone_box(&self) -> Box<dyn Encoder>;
}

impl Clone for Box<dyn Encoder> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Resolves one of Lucene's `PhoneticFilterFactory` encoder names.
///
/// The name is matched case-insensitively. `"Caverphone"` resolves to the
/// current Caverphone 2.0 encoder, exactly as Lucene's registry does.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] for an unknown name.
pub fn encoder_by_name(name: &str) -> Result<Box<dyn Encoder>> {
    match name.to_ascii_uppercase().as_str() {
        "SOUNDEX" => Ok(Box::new(Soundex::us_english())),
        "REFINEDSOUNDEX" => Ok(Box::new(RefinedSoundex::us_english())),
        "CAVERPHONE" => Ok(Box::new(Caverphone2::new())),
        "COLOGNEPHONETIC" => Ok(Box::new(ColognePhonetic::new())),
        "NYSIIS" => Ok(Box::new(Nysiis::new())),
        "METAPHONE" => Ok(Box::new(Metaphone::new())),
        "DOUBLEMETAPHONE" => Ok(Box::new(DoubleMetaphone::new())),
        other => Err(Error::illegal_argument(format!(
            "unknown phonetic encoder '{other}': expected one of Soundex, \
             RefinedSoundex, Caverphone, ColognePhonetic, Nysiis, Metaphone or \
             DoubleMetaphone"
        ))),
    }
}

/// Replaces each token with its phonetic code, or adds the code as a synonym,
/// Lucene's `PhoneticFilter`.
///
/// With [`inject`](Self::inject) set — Lucene's default — the original token is
/// kept and the code is appended at the same position, as a synonym. Otherwise
/// the token's term is replaced by the code. Zero-length tokens pass through,
/// and a token whose code is empty or identical to the term keeps its term, the
/// same fallback Lucene uses when its encoder throws.
#[derive(Clone, Debug)]
pub struct PhoneticFilter {
    encoder: Box<dyn Encoder>,
    inject: bool,
}

impl PhoneticFilter {
    /// Creates a filter applying `encoder`.
    pub fn new(encoder: Box<dyn Encoder>, inject: bool) -> Self {
        PhoneticFilter { encoder, inject }
    }

    /// Creates a filtering (non-injecting) filter for `encoder`.
    pub fn replacing(encoder: Box<dyn Encoder>) -> Self {
        PhoneticFilter::new(encoder, false)
    }

    /// Whether the code is added alongside the original token.
    pub fn inject(&self) -> bool {
        self.inject
    }

    /// Sets whether the code is added alongside the original token.
    pub fn set_inject(&mut self, inject: bool) {
        self.inject = inject;
    }

    /// The encoder in use.
    pub fn encoder(&self) -> &dyn Encoder {
        &*self.encoder
    }

    /// The code for `term`, or `None` when it is empty or unchanged.
    fn code(&self, term: &str) -> Option<String> {
        let code = self.encoder.encode(term).ok()?;
        (!code.is_empty() && code != term).then_some(code)
    }
}

impl TokenFilter for PhoneticFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut filtered = Vec::with_capacity(tokens.len());
        for token in tokens {
            if token.term.is_empty() {
                filtered.push(token);
                continue;
            }
            let Some(code) = self.code(&token.term) else {
                filtered.push(token);
                continue;
            };
            if self.inject {
                // Lucene returns the phonetic alternative first, then the
                // buffered original, both at the same position.
                let mut synonym = token.clone();
                synonym.term = code;
                filtered.push(synonym);
                filtered.push(token);
            } else {
                let mut replaced = token;
                replaced.term = code;
                filtered.push(replaced);
            }
        }
        filtered
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::token_filter::LowerCaseFilter;

    fn token(term: &str, position: i32) -> Token {
        Token {
            term: term.to_string(),
            position,
            ..Token::default()
        }
    }

    #[test]
    fn resolves_the_known_names_case_insensitively() {
        assert!(encoder_by_name("Soundex").is_ok());
        assert!(encoder_by_name("soundex").is_ok());
        assert!(encoder_by_name("RefinedSoundex").is_ok());
        assert!(encoder_by_name("refinedsoundex").is_ok());
        assert!(encoder_by_name("Caverphone").is_ok());
        assert!(encoder_by_name("caverphone").is_ok());
        assert!(encoder_by_name("ColognePhonetic").is_ok());
        assert!(encoder_by_name("colognephonetic").is_ok());
        assert!(encoder_by_name("Nysiis").is_ok());
        assert!(encoder_by_name("nysiis").is_ok());
        assert!(encoder_by_name("Metaphone").is_ok());
        assert!(encoder_by_name("metaphone").is_ok());
        assert!(encoder_by_name("DoubleMetaphone").is_ok());
        assert!(encoder_by_name("doublemetaphone").is_ok());
        assert!(matches!(
            encoder_by_name("Nope").unwrap_err(),
            Error::IllegalArgument(_)
        ));
    }

    #[test]
    fn replacing_rewrites_the_term() {
        let filter = PhoneticFilter::replacing(encoder_by_name("Soundex").unwrap());
        let filtered = filter.filter(vec![token("Robert", 0), token("Smith", 1)]);
        let terms: Vec<&str> = filtered.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["R163", "S530"]);
    }

    #[test]
    fn injecting_returns_the_code_then_the_original() {
        let filter = PhoneticFilter::new(encoder_by_name("Soundex").unwrap(), true);
        let filtered = filter.filter(vec![token("Robert", 0), token("Smith", 1)]);
        let terms: Vec<&str> = filtered.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["R163", "Robert", "S530", "Smith"]);
        // The original shares the code's position.
        assert_eq!(filtered[0].position, 0);
        assert_eq!(filtered[1].position, 0);
        assert_eq!(filtered[3].position, 1);
    }

    #[test]
    fn a_token_unchanged_by_the_encoder_keeps_its_term() {
        let filter = PhoneticFilter::replacing(encoder_by_name("Soundex").unwrap());
        // An empty token always passes through.
        let filtered = filter.filter(vec![token("", 0)]);
        assert_eq!(filtered[0].term, "");

        // "A000" cleans to "A", whose code is "A000" — identical to the term, so
        // the term is kept rather than replaced by itself.
        let unchanged = filter.filter(vec![token("A000", 0)]);
        assert_eq!(unchanged[0].term, "A000");
    }

    #[test]
    fn composes_with_other_filters() {
        let lower = LowerCaseFilter;
        let filter = PhoneticFilter::replacing(encoder_by_name("RefinedSoundex").unwrap());
        let tokens = filter.filter(lower.filter(vec![token("Braz", 0)]));
        assert_eq!(tokens[0].term, "B1905");
    }

    #[test]
    fn is_usable_as_a_boxed_filter() {
        let filter: Box<dyn TokenFilter> = Box::new(PhoneticFilter::new(
            encoder_by_name("Soundex").unwrap(),
            true,
        ));
        let clone = filter.clone();
        assert_eq!(clone.filter(vec![token("Ashcraft", 0)]).len(), 2);
    }
}
