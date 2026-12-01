//! The configurable facade over [`PhoneticEngine`], Commons Codec's
//! `BeiderMorseEncoder`.
//!
//! Changing a setting rebuilds the engine, exactly as Commons Codec does, so an
//! encoder is a small mutable configuration object rather than a cheap value.

use super::engine::PhoneticEngine;
use super::name_type::NameType;
use super::rule_type::RuleType;
use crate::analysis::phonetic::Encoder;
use crate::error::Result;

/// Encodes strings into their Beider–Morse phonetic encoding, Commons Codec's
/// `BeiderMorseEncoder`.
///
/// The defaults are [`NameType::Generic`], [`RuleType::Approx`] and
/// concatenation on, Commons Codec's own defaults.
#[derive(Debug)]
pub struct BeiderMorseEncoder {
    engine: PhoneticEngine,
}

impl Default for BeiderMorseEncoder {
    fn default() -> Self {
        BeiderMorseEncoder::new()
    }
}

impl BeiderMorseEncoder {
    /// Creates an encoder with Commons Codec's default settings.
    ///
    /// Panics only if the default [`PhoneticEngine`] settings were invalid,
    /// which they are not.
    pub fn new() -> BeiderMorseEncoder {
        BeiderMorseEncoder {
            engine: PhoneticEngine::new(NameType::Generic, RuleType::Approx, true)
                .expect("the default settings are valid"),
        }
    }

    /// Wraps an already-configured engine.
    pub fn with_engine(engine: PhoneticEngine) -> BeiderMorseEncoder {
        BeiderMorseEncoder { engine }
    }

    /// The engine in use.
    pub fn engine(&self) -> &PhoneticEngine {
        &self.engine
    }

    /// The name type in use.
    pub fn name_type(&self) -> NameType {
        self.engine.name_type()
    }

    /// Sets the name type, rebuilding the engine.
    pub fn set_name_type(&mut self, name_type: NameType) -> Result<()> {
        self.rebuild(
            name_type,
            self.engine.rule_type(),
            self.engine.is_concat(),
            self.engine.max_phonemes(),
        )
    }

    /// The rule type in use.
    pub fn rule_type(&self) -> RuleType {
        self.engine.rule_type()
    }

    /// Sets the rule type, rebuilding the engine.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] for [`RuleType::Rules`].
    pub fn set_rule_type(&mut self, rule_type: RuleType) -> Result<()> {
        self.rebuild(
            self.engine.name_type(),
            rule_type,
            self.engine.is_concat(),
            self.engine.max_phonemes(),
        )
    }

    /// Whether several encodings are concatenated.
    pub fn is_concat(&self) -> bool {
        self.engine.is_concat()
    }

    /// Sets whether several encodings are concatenated, rebuilding the engine.
    pub fn set_concat(&mut self, concat: bool) -> Result<()> {
        self.rebuild(
            self.engine.name_type(),
            self.engine.rule_type(),
            concat,
            self.engine.max_phonemes(),
        )
    }

    /// The maximum number of phonemes considered.
    pub fn max_phonemes(&self) -> usize {
        self.engine.max_phonemes()
    }

    /// Sets the maximum number of phonemes, rebuilding the engine.
    pub fn set_max_phonemes(&mut self, max_phonemes: usize) -> Result<()> {
        self.rebuild(
            self.engine.name_type(),
            self.engine.rule_type(),
            self.engine.is_concat(),
            max_phonemes,
        )
    }

    /// Encodes `source`, Commons Codec's `encode(String)`.
    ///
    /// # Errors
    ///
    /// Returns an error when no rule table exists for the guessed language.
    pub fn encode(&self, source: &str) -> Result<String> {
        self.engine.encode(source)
    }

    /// Replaces the engine with one built from `name_type`, `rule_type`,
    /// `concat` and `max_phonemes`.
    fn rebuild(
        &mut self,
        name_type: NameType,
        rule_type: RuleType,
        concat: bool,
        max_phonemes: usize,
    ) -> Result<()> {
        self.engine =
            PhoneticEngine::with_max_phonemes(name_type, rule_type, concat, max_phonemes)?;
        Ok(())
    }
}

impl Encoder for BeiderMorseEncoder {
    fn encode(&self, value: &str) -> Result<String> {
        BeiderMorseEncoder::encode(self, value)
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(BeiderMorseEncoder {
            engine: PhoneticEngine::with_max_phonemes(
                self.engine.name_type(),
                self.engine.rule_type(),
                self.engine.is_concat(),
                self.engine.max_phonemes(),
            )
            .expect("the engine's settings are valid"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_commons_codec() {
        let encoder = BeiderMorseEncoder::new();
        assert_eq!(encoder.name_type(), NameType::Generic);
        assert_eq!(encoder.rule_type(), RuleType::Approx);
        assert!(encoder.is_concat());
        assert_eq!(encoder.max_phonemes(), 20);
        assert_eq!(
            encoder.encode("Renault").unwrap(),
            "rinD|rinDlt|rina|rinalt|rino|rinolt|rinu|rinult"
        );
    }

    #[test]
    fn rebuilding_changes_the_encoding() {
        let mut encoder = BeiderMorseEncoder::new();
        encoder.set_rule_type(RuleType::Exact).unwrap();
        assert_eq!(encoder.rule_type(), RuleType::Exact);
        assert_eq!(
            encoder.encode("Renault").unwrap(),
            "renau|renault|reno|renolt"
        );

        encoder.set_name_type(NameType::Sephardic).unwrap();
        encoder.set_rule_type(RuleType::Approx).unwrap();
        assert_eq!(encoder.name_type(), NameType::Sephardic);
        assert_eq!(encoder.encode("Renault").unwrap(), "rinDlt");

        encoder.set_max_phonemes(2).unwrap();
        assert_eq!(encoder.encode("Renault").unwrap(), "rinDlt");
    }

    #[test]
    fn the_internal_rule_type_is_rejected() {
        let mut encoder = BeiderMorseEncoder::new();
        assert!(encoder.set_rule_type(RuleType::Rules).is_err());
    }

    #[test]
    fn behaves_as_a_generic_encoder() {
        let encoder: Box<dyn Encoder> = Box::new(BeiderMorseEncoder::new());
        let clone = encoder.clone();
        assert_eq!(clone.encode("Smith").unwrap(), "zmit");
    }
}
