//! Apache Commons Codec's Beider–Morse phonetic package, `bm`.
//!
//! Beider–Morse is the most elaborate of the phonetic encoders Lucene's
//! phonetic module wraps. It guesses a name's likely source language from a
//! table of regular-expression rules, rewrites the name with that language's
//! pronunciation rules, and then re-rewrites the result through a
//! language-independent table so that the same name spelled in different
//! European languages converges on one encoding.
//!
//! The rule tables are Apache Commons Codec's own `bm/*.txt` resources, carried
//! verbatim under `data/` and embedded by `build.rs`; [`resources`] looks them
//! up by name. [`PhoneticEngine`] drives the whole process and
//! [`BeiderMorseEncoder`](super::BeiderMorseEncoder) is the configuration
//! facade around it.

pub mod encoder;
pub mod engine;
pub mod lang;
pub mod languages;
pub mod name_type;
pub mod resources;
pub mod rule;
pub mod rule_type;

pub use encoder::BeiderMorseEncoder;
pub use engine::{DEFAULT_MAX_PHONEMES, PhoneticEngine};
pub use lang::Lang;
pub use languages::{ANY, LanguageSet, Languages};
pub use name_type::NameType;
pub use rule::{Phoneme, PhonemeExpr, RPattern, Rule};
pub use rule_type::RuleType;
