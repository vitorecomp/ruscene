//! Turning a word into its Beider–Morse phonemes, Commons Codec's
//! `PhoneticEngine`.
//!
//! Encoding is a two-stage rewrite: first the input is spelled with the
//! pronunciation rules of a guessed source language, then that spelling is
//! rewritten through a language-independent table so that the same name spelled
//! in different European languages converges on one encoding.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::lang::Lang;
use super::languages::LanguageSet;
use super::name_type::NameType;
use super::rule::{Phoneme, PhonemeExpr, Rule};
use super::rule_type::RuleType;
use crate::error::{Error, Result};

/// The number of phonemes an engine computes unless told otherwise, Commons
/// Codec's `DEFAULT_MAX_PHONEMES`.
pub const DEFAULT_MAX_PHONEMES: usize = 20;

/// The Ashkenazi name prefixes, in the order Commons Codec's `HashSet`
/// iterates them.
const ASHKENAZI_PREFIXES: &[&str] = &["de", "bar", "van", "von", "ben", "da"];
/// The Sephardic name prefixes, in the order Commons Codec's `HashSet`
/// iterates them.
const SEPHARDIC_PREFIXES: &[&str] = &[
    "de", "van", "di", "el", "dos", "del", "al", "do", "dal", "della", "du", "des", "von", "dela",
    "de la", "da",
];
/// The generic name prefixes, in the order Commons Codec's `HashSet` iterates
/// them.
const GENERIC_PREFIXES: &[&str] = &[
    "de", "van", "di", "dos", "del", "do", "dal", "della", "du", "des", "von", "dela", "de la",
    "da",
];

/// The prefixes of `name_type`, Commons Codec's `NAME_PREFIXES`.
fn name_prefixes(name_type: NameType) -> &'static [&'static str] {
    match name_type {
        NameType::Ashkenazi => ASHKENAZI_PREFIXES,
        NameType::Generic => GENERIC_PREFIXES,
        NameType::Sephardic => SEPHARDIC_PREFIXES,
    }
}

/// A phoneme ordered by its text alone, Commons Codec's `Phoneme.COMPARATOR`.
///
/// Commons Codec sorts finished phonemes in a `TreeMap` whose comparator
/// ignores the language set, so two phonemes spelling the same text are one
/// entry whose languages are merged.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ByText(Phoneme);

impl Ord for ByText {
    fn cmp(&self, other: &ByText) -> Ordering {
        self.0
            .text()
            .encode_utf16()
            .cmp(other.0.text().encode_utf16())
    }
}

impl PartialOrd for ByText {
    fn partial_cmp(&self, other: &ByText) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The phonemes built up so far, Commons Codec's `PhonemeBuilder`.
#[derive(Clone, Debug)]
struct PhonemeBuilder {
    phonemes: Vec<Phoneme>,
}

impl PhonemeBuilder {
    /// A builder holding one empty phoneme valid for `languages`, Commons
    /// Codec's `PhonemeBuilder.empty`.
    fn empty(languages: LanguageSet) -> PhonemeBuilder {
        PhonemeBuilder {
            phonemes: vec![Phoneme::new("", languages)],
        }
    }

    /// Appends `str` to every phoneme.
    fn append(&mut self, str: &str) {
        for phoneme in &mut self.phonemes {
            phoneme.append(str);
        }
    }

    /// Applies `expr`, joining compatible phonemes and dropping incompatible
    /// ones, Commons Codec's `PhonemeBuilder.apply`.
    ///
    /// At most `max_phonemes` phonemes survive, in insertion order.
    fn apply(&mut self, expr: &PhonemeExpr, max_phonemes: usize) {
        let mut joined = Vec::new();
        'outer: for left in &self.phonemes {
            for right in expr.phonemes() {
                let languages = left.languages().restrict_to(right.languages());
                if !languages.is_empty() {
                    joined.push(Phoneme::joined_with(left, right, languages));
                    if joined.len() >= max_phonemes {
                        break 'outer;
                    }
                }
            }
        }
        self.phonemes = joined;
    }

    /// The phonemes joined with `|`, Commons Codec's `makeString`.
    fn make_string(&self) -> String {
        self.phonemes
            .iter()
            .map(Phoneme::text)
            .collect::<Vec<&str>>()
            .join("|")
    }
}

/// Applies one round of `rules` at `i`, Commons Codec's `RulesApplication`.
///
/// Returns the index to continue from and whether a rule matched at all. The
/// first rule whose pattern sits at `i` with matching contexts wins; if none
/// does, one character is dropped from the phonetic spelling.
fn apply_rules(
    rules: &BTreeMap<String, Vec<Rule>>,
    input: &[char],
    builder: &mut PhonemeBuilder,
    i: usize,
    max_phonemes: usize,
) -> (usize, bool) {
    let key = input.get(i).map(|ch| ch.to_string()).unwrap_or_default();
    let mut pattern_length = 1;
    let mut found = false;

    if let Some(rule_list) = rules.get(&key) {
        for rule in rule_list {
            pattern_length = rule.pattern().chars().count();
            if rule.pattern_and_context_matches(input, i) {
                builder.apply(rule.phoneme(), max_phonemes);
                found = true;
                break;
            }
        }
    }
    if !found {
        pattern_length = 1;
    }
    (i + pattern_length, found)
}

/// Converts words into potential phonetic representations, Commons Codec's
/// `PhoneticEngine`.
#[derive(Debug)]
pub struct PhoneticEngine {
    lang: &'static Lang,
    name_type: NameType,
    rule_type: RuleType,
    concat: bool,
    max_phonemes: usize,
}

impl PhoneticEngine {
    /// Creates an engine that keeps up to [`DEFAULT_MAX_PHONEMES`] phonemes.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for [`RuleType::Rules`], which is
    /// internal to the engine, Commons Codec's `IllegalArgumentException`.
    pub fn new(name_type: NameType, rule_type: RuleType, concat: bool) -> Result<PhoneticEngine> {
        PhoneticEngine::with_max_phonemes(name_type, rule_type, concat, DEFAULT_MAX_PHONEMES)
    }

    /// Creates an engine that keeps up to `max_phonemes` phonemes.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for [`RuleType::Rules`], Commons
    /// Codec's `IllegalArgumentException`.
    pub fn with_max_phonemes(
        name_type: NameType,
        rule_type: RuleType,
        concat: bool,
        max_phonemes: usize,
    ) -> Result<PhoneticEngine> {
        if rule_type == RuleType::Rules {
            return Err(Error::illegal_argument(format!(
                "ruleType must not be {}",
                RuleType::Rules.short_name()
            )));
        }
        Ok(PhoneticEngine {
            lang: Lang::instance(name_type),
            name_type,
            rule_type,
            concat,
            max_phonemes,
        })
    }

    /// The name type in use.
    pub fn name_type(&self) -> NameType {
        self.name_type
    }

    /// The rule type in use.
    pub fn rule_type(&self) -> RuleType {
        self.rule_type
    }

    /// Whether several encodings are concatenated rather than only the first.
    pub fn is_concat(&self) -> bool {
        self.concat
    }

    /// The maximum number of phonemes the engine computes.
    pub fn max_phonemes(&self) -> usize {
        self.max_phonemes
    }

    /// The language-guessing rules in use.
    pub fn lang(&self) -> &'static Lang {
        self.lang
    }

    /// Encodes `input`, guessing its language first, Commons Codec's
    /// `encode(String)`.
    ///
    /// # Errors
    ///
    /// Returns an error when no rule table exists for the guessed language.
    pub fn encode(&self, input: &str) -> Result<String> {
        let language_set = self.lang.guess_languages(input);
        self.encode_with(input, &language_set)
    }

    /// Encodes `input` as coming from `language_set`, Commons Codec's
    /// `encode(String, LanguageSet)`.
    ///
    /// # Errors
    ///
    /// Returns an error when no rule table exists for the language.
    pub fn encode_with(&self, input: &str, language_set: &LanguageSet) -> Result<String> {
        let rules = Rule::instance_map_for_set(self.name_type, RuleType::Rules, language_set)?;
        let final_rules1 = Rule::instance_map(self.name_type, self.rule_type, "common")?;
        let final_rules2 =
            Rule::instance_map_for_set(self.name_type, self.rule_type, language_set)?;

        let input = input.to_lowercase().replace('-', " ");
        let input = input.trim();

        if self.name_type == NameType::Generic {
            if let Some(remainder) = input.strip_prefix("d'") {
                let combined = format!("d{remainder}");
                return Ok(format!(
                    "({})-({})",
                    self.encode(remainder)?,
                    self.encode(&combined)?
                ));
            }
            for prefix in name_prefixes(self.name_type) {
                let with_space = format!("{prefix} ");
                if let Some(remainder) = input.strip_prefix(with_space.as_str()) {
                    let combined = format!("{prefix}{remainder}");
                    return Ok(format!(
                        "({})-({})",
                        self.encode(remainder)?,
                        self.encode(&combined)?
                    ));
                }
            }
        }

        let words = split_words(input);
        let words2: Vec<&str> = match self.name_type {
            NameType::Sephardic => {
                let mut words2: Vec<&str> = words
                    .iter()
                    .map(|word| word.rsplit('\'').next().unwrap_or(*word))
                    .collect();
                words2.retain(|word| !name_prefixes(self.name_type).contains(word));
                words2
            }
            NameType::Ashkenazi => {
                let mut words2 = words.clone();
                words2.retain(|word| !name_prefixes(self.name_type).contains(word));
                words2
            }
            NameType::Generic => words.clone(),
        };

        let input: String = if self.concat {
            words2.join(" ")
        } else if words2.len() == 1 {
            words.first().copied().unwrap_or("").to_string()
        } else if !words2.is_empty() {
            let mut result = String::new();
            for word in &words2 {
                result.push('-');
                result.push_str(&self.encode(word)?);
            }
            return Ok(result[1..].to_string());
        } else {
            input.to_string()
        };

        let chars: Vec<char> = input.chars().collect();
        let mut builder = PhonemeBuilder::empty(language_set.clone());
        let mut i = 0;
        while i < chars.len() {
            let (next, _found) = apply_rules(rules, &chars, &mut builder, i, self.max_phonemes);
            i = next;
        }

        let builder = self.apply_final_rules(builder, final_rules1);
        let builder = self.apply_final_rules(builder, final_rules2);
        Ok(builder.make_string())
    }

    /// Rewrites every phoneme through `final_rules`, Commons Codec's
    /// `applyFinalRules`.
    ///
    /// The results are ordered by their text, and phonemes that spell the same
    /// text are merged into one entry carrying the union of their languages.
    fn apply_final_rules(
        &self,
        builder: PhonemeBuilder,
        final_rules: &BTreeMap<String, Vec<Rule>>,
    ) -> PhonemeBuilder {
        if final_rules.is_empty() {
            return builder;
        }

        let mut phonemes: BTreeSet<ByText> = BTreeSet::new();
        for phoneme in &builder.phonemes {
            let mut sub_builder = PhonemeBuilder::empty(phoneme.languages().clone());
            let text: Vec<char> = phoneme.text().chars().collect();
            let mut i = 0;
            while i < text.len() {
                let (next, found) =
                    apply_rules(final_rules, &text, &mut sub_builder, i, self.max_phonemes);
                if !found {
                    sub_builder.append(&text[i].to_string());
                }
                i = next;
            }

            for new_phoneme in sub_builder.phonemes {
                let probe = ByText(new_phoneme.clone());
                match phonemes.take(&probe) {
                    Some(existing) => {
                        let merged = existing.0.merge_with_language(new_phoneme.languages());
                        phonemes.insert(ByText(merged));
                    }
                    None => {
                        phonemes.insert(probe);
                    }
                }
            }
        }

        PhonemeBuilder {
            phonemes: phonemes.into_iter().map(|entry| entry.0).collect(),
        }
    }
}

/// Splits the trimmed input on whitespace, Java's `split("\\s+")`.
///
/// Java yields one empty word for an empty string, which this reproduces so the
/// later branches line up.
fn split_words(input: &str) -> Vec<&str> {
    if input.is_empty() {
        vec![""]
    } else {
        input.split_whitespace().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(name_type: NameType, rule_type: RuleType) -> PhoneticEngine {
        PhoneticEngine::new(name_type, rule_type, true).unwrap()
    }

    #[test]
    fn rejects_the_internal_rule_type() {
        assert!(matches!(
            PhoneticEngine::new(NameType::Generic, RuleType::Rules, true).unwrap_err(),
            Error::IllegalArgument(_)
        ));
    }

    #[test]
    fn guesses_a_language() {
        let lang = Lang::instance(NameType::Generic);
        // "ault$" is French.
        assert_eq!(lang.guess_language("Renault"), "french");
        // "witz" is German.
        assert_eq!(lang.guess_language("Moskowitz"), "german");
        // Cyrillic input is Cyrillic.
        assert_eq!(lang.guess_language("Иванов"), "cyrillic");
    }

    #[test]
    fn encodes_a_generic_approximate_name() {
        // Verified against Commons Codec 1.17.1 by
        // `tools/beider_morse/java_oracle.sh`.
        let encoded = engine(NameType::Generic, RuleType::Approx)
            .encode("Renault")
            .unwrap();
        assert_eq!(encoded, "rinD|rinDlt|rina|rinalt|rino|rinolt|rinu|rinult");
    }

    #[test]
    fn encodes_a_generic_exact_name() {
        let encoded = engine(NameType::Generic, RuleType::Exact)
            .encode("Renault")
            .unwrap();
        assert_eq!(encoded, "renau|renault|reno|renolt");
    }

    #[test]
    fn encodes_an_ashkenazi_name() {
        let encoded = engine(NameType::Ashkenazi, RuleType::Approx)
            .encode("Renault")
            .unwrap();
        assert_eq!(encoded, "rYnDlt|rYnalt|rYnult|rinDlt|rinalt|rinolt|rinult");
    }

    #[test]
    fn encodes_a_sephardic_name() {
        let encoded = engine(NameType::Sephardic, RuleType::Approx)
            .encode("Renault")
            .unwrap();
        assert_eq!(encoded, "rinDlt");
    }

    #[test]
    fn splits_a_generic_name_prefix() {
        let encoded = engine(NameType::Generic, RuleType::Exact)
            .encode("d'ortley")
            .unwrap();
        assert_eq!(encoded, "(ortlaj|ortlej)-(dortlaj|dortlej)");
    }

    #[test]
    fn concatenating_limits_the_phoneme_count() {
        let engine =
            PhoneticEngine::with_max_phonemes(NameType::Generic, RuleType::Approx, true, 2)
                .unwrap();
        assert_eq!(engine.max_phonemes(), 2);
        assert_eq!(engine.encode("Renault").unwrap(), "rino|rinolt");
    }

    #[test]
    fn concatenating_treats_a_hyphenated_name_as_one_word() {
        let encoded = engine(NameType::Generic, RuleType::Approx)
            .encode("Müller-Lüdenscheidt")
            .unwrap();
        assert!(!encoded.contains('-'), "{encoded}");
    }

    #[test]
    fn separate_encodings_are_joined_with_a_hyphen() {
        let engine = PhoneticEngine::new(NameType::Generic, RuleType::Approx, false).unwrap();
        assert_eq!(
            engine.encode("Smith-Jones").unwrap(),
            "zmit-ioni|ioniS|ionis|iunis|xonis|zoni|zoniS|zonis"
        );
    }

    #[test]
    fn an_empty_input_has_an_empty_encoding() {
        let encoded = engine(NameType::Generic, RuleType::Approx)
            .encode("")
            .unwrap();
        assert_eq!(encoded, "");
    }

    #[test]
    fn an_explicit_language_set_is_honoured() {
        let engine = engine(NameType::Generic, RuleType::Exact);
        let encoded = engine
            .encode_with("Renault", &LanguageSet::of("french"))
            .unwrap();
        assert_eq!(encoded, "renau|renault|reno|renolt");
    }

    #[test]
    fn the_any_language_table_is_used_for_a_broad_set() {
        let engine = engine(NameType::Generic, RuleType::Approx);
        let encoded = engine
            .encode_with("smith", &LanguageSet::of("any"))
            .unwrap();
        assert!(!encoded.is_empty());
    }
}
