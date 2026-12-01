//! Guessing a name's source language, Commons Codec's `Lang`.
//!
//! The rules come from `{name_type}_lang.txt`: each row is a Java-dialect
//! regular expression, a `+`-separated list of languages, and whether a match
//! rules those languages in or out.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::languages::{ANY, LanguageSet, Languages};
use super::name_type::NameType;
use super::resources::resource;
use crate::util::regex::Regex;

/// One language-guessing rule, Commons Codec's `Lang.LangRule`.
#[derive(Debug)]
struct LangRule {
    /// The pattern, matched anywhere in the lower-cased input.
    pattern: Regex,
    /// The languages the rule names.
    languages: BTreeSet<String>,
    /// Whether a match accepts or rejects those languages.
    accept_on_match: bool,
}

impl LangRule {
    /// Whether the rule's pattern occurs in `text`, Commons Codec's
    /// `LangRule.matches`.
    fn matches(&self, text: &str) -> bool {
        self.pattern.find(text)
    }
}

/// The language-guessing rules for one name type, Commons Codec's `Lang`.
#[derive(Debug)]
pub struct Lang {
    languages: &'static Languages,
    rules: Vec<LangRule>,
}

impl Lang {
    /// The rules for `name_type`, loaded once from its resource.
    pub fn instance(name_type: NameType) -> &'static Lang {
        static ASH: OnceLock<Lang> = OnceLock::new();
        static GEN: OnceLock<Lang> = OnceLock::new();
        static SEP: OnceLock<Lang> = OnceLock::new();
        let (cell, type_) = match name_type {
            NameType::Ashkenazi => (&ASH, NameType::Ashkenazi),
            NameType::Generic => (&GEN, NameType::Generic),
            NameType::Sephardic => (&SEP, NameType::Sephardic),
        };
        cell.get_or_init(|| Lang::from_resource(type_))
    }

    /// Loads the rules for `name_type`, Commons Codec's
    /// `loadFromResource(String, Languages)`.
    fn from_resource(name_type: NameType) -> Lang {
        let languages = Languages::get_instance(name_type);
        let name = format!("{}_lang.txt", name_type.short_name());
        let text =
            resource(&name).unwrap_or_else(|| panic!("missing Beider-Morse resource {name}"));
        Lang::parse(text, languages, &name)
    }

    /// Parses a language-guessing table, Commons Codec's
    /// `Lang.loadFromResource`.
    ///
    /// Panics on a malformed table: the tables are embedded at build time, so a
    /// malformed one is a broken build rather than bad user input.
    fn parse(text: &str, languages: &'static Languages, location: &str) -> Lang {
        let mut rules = Vec::new();
        let mut in_extended_comment = false;
        for raw_line in text.lines() {
            let mut line = raw_line;
            if in_extended_comment {
                if line.ends_with("*/") {
                    in_extended_comment = false;
                }
                continue;
            }
            if line.starts_with("/*") {
                in_extended_comment = true;
                continue;
            }
            if let Some(index) = line.find("//") {
                line = &line[..index];
            }
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() != 3 {
                panic!("malformed line '{raw_line}' in language resource '{location}'");
            }
            let pattern = Regex::new_anchored(parts[0])
                .unwrap_or_else(|error| panic!("bad pattern in '{location}': {error}"));
            let langs = parts[1].split('+').map(str::to_string).collect();
            rules.push(LangRule {
                pattern,
                languages: langs,
                accept_on_match: parts[2] == "true",
            });
        }
        Lang { languages, rules }
    }

    /// The single language `text` most likely comes from, or [`ANY`] when the
    /// guess is not unique, Commons Codec's `guessLanguage`.
    pub fn guess_language(&self, text: &str) -> String {
        let languages = self.guess_languages(text);
        if languages.is_singleton() {
            languages
                .get_any()
                .expect("a singleton set has one language")
                .to_string()
        } else {
            ANY.to_string()
        }
    }

    /// The languages `input` might come from, Commons Codec's
    /// `guessLanguages`.
    pub fn guess_languages(&self, input: &str) -> LanguageSet {
        let text = input.to_lowercase();
        let mut langs = self.languages.languages().clone();
        for rule in &self.rules {
            if rule.matches(&text) {
                if rule.accept_on_match {
                    langs.retain(|language| rule.languages.contains(language));
                } else {
                    langs.retain(|language| !rule.languages.contains(language));
                }
            }
        }
        if langs.is_empty() {
            LanguageSet::Any
        } else {
            LanguageSet::from_languages(langs)
        }
    }
}
