//! Lucene's `BeiderMorseFilter`, which indexes every Beider–Morse interpretation
//! of a token.
//!
//! The engine returns one encoding that packs alternatives in parentheses and
//! joins them with pipes and hyphens, such as
//! `(ortlaj|ortlej)-(dortlaj|dortlej)`. The filter keeps every alternative —
//! the pieces that are not parentheses, pipes or hyphens — as its own token, all
//! at the original token's position.

use super::bm::{LanguageSet, PhoneticEngine};
use crate::analysis::token_filter::TokenFilter;
use crate::analysis::tokenizer::Token;

/// Indexes every Beider–Morse interpretation of a token, Lucene's
/// `BeiderMorseFilter`.
#[derive(Debug)]
pub struct BeiderMorseFilter {
    engine: PhoneticEngine,
    /// The languages to encode for, or `None` to guess, Lucene's optional
    /// `LanguageSet`.
    languages: Option<LanguageSet>,
}

impl BeiderMorseFilter {
    /// Creates a filter that guesses each token's language, Lucene's
    /// `BeiderMorseFilter(TokenStream, PhoneticEngine)`.
    pub fn new(engine: PhoneticEngine) -> BeiderMorseFilter {
        BeiderMorseFilter {
            engine,
            languages: None,
        }
    }

    /// Creates a filter that encodes for `languages`, or guesses when it is
    /// `None`, Lucene's `BeiderMorseFilter(TokenStream, PhoneticEngine,
    /// LanguageSet)`.
    pub fn with_languages(
        engine: PhoneticEngine,
        languages: Option<LanguageSet>,
    ) -> BeiderMorseFilter {
        BeiderMorseFilter { engine, languages }
    }

    /// The engine in use.
    pub fn engine(&self) -> &PhoneticEngine {
        &self.engine
    }

    /// The languages in use, or `None` when they are guessed.
    pub fn languages(&self) -> Option<&LanguageSet> {
        self.languages.as_ref()
    }

    /// The alternatives packed into `encoded`, Lucene's `[^()|-]+` pattern.
    fn alternatives(encoded: &str) -> Vec<&str> {
        encoded
            .split(['(', ')', '|', '-'])
            .filter(|piece| !piece.is_empty())
            .collect()
    }
}

impl TokenFilter for BeiderMorseFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut out = Vec::with_capacity(tokens.len());
        for token in tokens {
            let encoded = match &self.languages {
                Some(languages) => self.engine.encode_with(&token.term, languages),
                None => self.engine.encode(&token.term),
            };
            let Ok(encoded) = encoded else {
                out.push(token);
                continue;
            };
            let alternatives = BeiderMorseFilter::alternatives(&encoded);
            if alternatives.is_empty() {
                out.push(token);
                continue;
            }
            // Lucene replaces the token with the first alternative and emits
            // the rest at the same position, so every alternative lands at the
            // original token's position and the original term is dropped.
            for alternative in alternatives {
                let mut synonym = token.clone();
                synonym.term = alternative.to_string();
                out.push(synonym);
            }
        }
        out
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(BeiderMorseFilter {
            engine: PhoneticEngine::with_max_phonemes(
                self.engine.name_type(),
                self.engine.rule_type(),
                self.engine.is_concat(),
                self.engine.max_phonemes(),
            )
            .expect("the engine's settings are valid"),
            languages: self.languages.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::phonetic::bm::{NameType, RuleType};

    fn token(term: &str, position: i32) -> Token {
        Token {
            term: term.to_string(),
            position,
            ..Token::default()
        }
    }

    fn engine(name_type: NameType, rule_type: RuleType) -> PhoneticEngine {
        PhoneticEngine::new(name_type, rule_type, true).unwrap()
    }

    #[test]
    fn every_alternative_becomes_a_token_at_the_same_position() {
        let filter = BeiderMorseFilter::new(engine(NameType::Generic, RuleType::Exact));
        let filtered = filter.filter(vec![token("d'ortley", 0)]);
        let terms: Vec<&str> = filtered.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["ortlaj", "ortlej", "dortlaj", "dortlej"]);
        assert!(filtered.iter().all(|token| token.position == 0));
    }

    #[test]
    fn a_single_alternative_replaces_the_token() {
        let filter = BeiderMorseFilter::new(engine(NameType::Generic, RuleType::Approx));
        let filtered = filter.filter(vec![token("Smith", 4)]);
        let terms: Vec<&str> = filtered.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["zmit"]);
        assert_eq!(filtered[0].position, 4);
    }

    #[test]
    fn explicit_languages_are_used() {
        let filter = BeiderMorseFilter::with_languages(
            engine(NameType::Generic, RuleType::Exact),
            Some(LanguageSet::of("french")),
        );
        let filtered = filter.filter(vec![token("Renault", 0)]);
        let terms: Vec<&str> = filtered.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["renau", "renault", "reno", "renolt"]);
    }

    #[test]
    fn an_empty_token_passes_through() {
        let filter = BeiderMorseFilter::new(engine(NameType::Generic, RuleType::Approx));
        let filtered = filter.filter(vec![token("", 0)]);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].term, "");
    }
}
