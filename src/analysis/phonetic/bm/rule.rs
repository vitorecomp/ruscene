//! Phoneme rules, Commons Codec's `Rule`.
//!
//! A rule has a literal pattern, a left and right context (each a small regular
//! expression), an output phoneme and the set of languages it applies to. The
//! tables are `{name_type}_{rule_type}_{language}.txt`, four whitespace
//! separated quoted columns per row, and may pull in another table with
//! `#include`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use super::languages::{ANY, LanguageSet, Languages};
use super::name_type::NameType;
use super::resources::resource;
use super::rule_type::RuleType;
use crate::error::{Error, Result};
use crate::util::regex::Regex;

/// One phoneme: some text and the languages it is valid for, Commons Codec's
/// `Rule.Phoneme`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phoneme {
    text: String,
    languages: LanguageSet,
}

impl Phoneme {
    /// Creates a phoneme from `text` and the `languages` it is valid for.
    pub fn new(text: &str, languages: LanguageSet) -> Phoneme {
        Phoneme {
            text: text.to_string(),
            languages,
        }
    }

    /// The concatenation of two phonemes, keeping the left one's languages,
    /// Commons Codec's `Phoneme(Phoneme, Phoneme)`.
    pub fn joined(left: &Phoneme, right: &Phoneme) -> Phoneme {
        let mut text = left.text.clone();
        text.push_str(&right.text);
        Phoneme {
            text,
            languages: left.languages.clone(),
        }
    }

    /// The concatenation of two phonemes under `languages`, Commons Codec's
    /// `Phoneme(Phoneme, Phoneme, LanguageSet)`.
    pub fn joined_with(left: &Phoneme, right: &Phoneme, languages: LanguageSet) -> Phoneme {
        let mut text = left.text.clone();
        text.push_str(&right.text);
        Phoneme { text, languages }
    }

    /// Appends `str` in place, Commons Codec's `append`.
    pub fn append(&mut self, str: &str) {
        self.text.push_str(str);
    }

    /// The phoneme's text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The languages the phoneme is valid for.
    pub fn languages(&self) -> &LanguageSet {
        &self.languages
    }

    /// A copy of this phoneme whose languages union with `lang`, Commons
    /// Codec's `mergeWithLanguage`.
    pub fn merge_with_language(&self, lang: &LanguageSet) -> Phoneme {
        Phoneme {
            text: self.text.clone(),
            languages: self.languages.merge(lang),
        }
    }
}

/// A set of alternative phonemes, Commons Codec's `Rule.PhonemeExpr`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhonemeExpr {
    /// A single phoneme.
    One(Phoneme),
    /// A bracketed list of alternatives.
    Many(Vec<Phoneme>),
}

impl PhonemeExpr {
    /// The phonemes in the expression.
    pub fn phonemes(&self) -> &[Phoneme] {
        match self {
            PhonemeExpr::One(phoneme) => std::slice::from_ref(phoneme),
            PhonemeExpr::Many(phonemes) => phonemes,
        }
    }
}

/// A minimal regular-expression interface for a rule's contexts, Commons
/// Codec's `Rule.RPattern`.
///
/// Commons Codec compiles contexts by hand where it can and only falls back to
/// a full regular expression otherwise. That matters: the hand-written cases
/// treat `$`-anchored contexts as literal suffixes, so this port reproduces the
/// same cases rather than always running a regular expression.
#[derive(Clone, Debug)]
pub enum RPattern {
    /// Matches every string.
    All,
    /// Matches exactly this text.
    Exact(Vec<char>),
    /// Matches these leading characters.
    StartsWith(Vec<char>),
    /// Matches these trailing characters.
    EndsWith(Vec<char>),
    /// Matches a one-character string whose character is (or is not) one of
    /// these.
    ClassExact {
        /// The characters in the class.
        chars: BTreeSet<char>,
        /// Whether a match means the character is in the class.
        should_match: bool,
    },
    /// Matches a non-empty string whose first character is (or is not) one of
    /// these.
    ClassFirst {
        /// The characters in the class.
        chars: BTreeSet<char>,
        /// Whether a match means the character is in the class.
        should_match: bool,
    },
    /// Matches a non-empty string whose last character is (or is not) one of
    /// these.
    ClassLast {
        /// The characters in the class.
        chars: BTreeSet<char>,
        /// Whether a match means the character is in the class.
        should_match: bool,
    },
    /// Falls back to a full regular expression, matched anywhere in the input.
    Regex(Regex),
}

impl RPattern {
    /// Whether `input` matches, Commons Codec's `RPattern.isMatch`.
    pub fn is_match(&self, input: &[char]) -> bool {
        match self {
            RPattern::All => true,
            RPattern::Exact(content) => input == content.as_slice(),
            RPattern::StartsWith(prefix) => input.starts_with(prefix),
            RPattern::EndsWith(suffix) => input.ends_with(suffix),
            RPattern::ClassExact {
                chars,
                should_match,
            } => input.len() == 1 && chars.contains(&input[0]) == *should_match,
            RPattern::ClassFirst {
                chars,
                should_match,
            } => !input.is_empty() && chars.contains(&input[0]) == *should_match,
            RPattern::ClassLast {
                chars,
                should_match,
            } => {
                !input.is_empty()
                    && chars.contains(input.last().expect("non-empty")) == *should_match
            }
            RPattern::Regex(regex) => regex.find(&input.iter().collect::<String>()),
        }
    }
}

/// Compiles a context into an [`RPattern`], Commons Codec's `Rule.pattern`.
///
/// The hand-written cases mirror Commons Codec exactly; anything else falls
/// back to [`Regex::new_anchored`], panic-free because the tables are embedded
/// at build time.
fn compile_context(regex: &str) -> RPattern {
    let starts_with = regex.starts_with('^');
    let ends_with = regex.ends_with('$');
    let content = {
        let start = usize::from(starts_with);
        let end = regex.len() - usize::from(ends_with);
        &regex[start..end]
    };
    let boxes = content.contains('[');

    if !boxes {
        if starts_with && ends_with {
            return RPattern::Exact(content.chars().collect());
        }
        if (starts_with || ends_with) && content.is_empty() {
            return RPattern::All;
        }
        if starts_with {
            return RPattern::StartsWith(content.chars().collect());
        }
        if ends_with {
            return RPattern::EndsWith(content.chars().collect());
        }
    } else {
        let starts_with_box = content.starts_with('[');
        let ends_with_box = content.ends_with(']');
        if starts_with_box && ends_with_box && !content[1..content.len() - 1].contains('[') {
            let mut box_content = &content[1..content.len() - 1];
            let negate = box_content.starts_with('^');
            if negate {
                box_content = &box_content[1..];
            }
            let chars: BTreeSet<char> = box_content.chars().collect();
            let should_match = !negate;
            if starts_with && ends_with {
                return RPattern::ClassExact {
                    chars,
                    should_match,
                };
            }
            if starts_with {
                return RPattern::ClassFirst {
                    chars,
                    should_match,
                };
            }
            if ends_with {
                return RPattern::ClassLast {
                    chars,
                    should_match,
                };
            }
        }
    }

    RPattern::Regex(
        Regex::new_anchored(regex).unwrap_or_else(|error| panic!("bad rule context: {error}")),
    )
}

/// One phoneme rule, Commons Codec's `Rule`.
#[derive(Clone, Debug)]
pub struct Rule {
    l_context: RPattern,
    r_context: RPattern,
    pattern: String,
    pattern_chars: Vec<char>,
    phoneme: PhonemeExpr,
}

impl Rule {
    /// Creates a rule, Commons Codec's `Rule(String, String, String,
    /// PhonemeExpr)`.
    pub fn new(pattern: &str, l_context: &str, r_context: &str, phoneme: PhonemeExpr) -> Rule {
        Rule {
            l_context: compile_context(&format!("{l_context}$")),
            r_context: compile_context(&format!("^{r_context}")),
            pattern: pattern.to_string(),
            pattern_chars: pattern.chars().collect(),
            phoneme,
        }
    }

    /// The literal pattern the rule matches.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// The output phoneme.
    pub fn phoneme(&self) -> &PhonemeExpr {
        &self.phoneme
    }

    /// The left context.
    pub fn l_context(&self) -> &RPattern {
        &self.l_context
    }

    /// The right context.
    pub fn r_context(&self) -> &RPattern {
        &self.r_context
    }

    /// Whether the pattern and both contexts match starting at `i`, Commons
    /// Codec's `patternAndContextMatches`.
    pub fn pattern_and_context_matches(&self, input: &[char], i: usize) -> bool {
        let end = i + self.pattern_chars.len();
        if end > input.len() {
            return false;
        }
        if input[i..end] != self.pattern_chars[..] {
            return false;
        }
        if !self.r_context.is_match(&input[end..]) {
            return false;
        }
        self.l_context.is_match(&input[..i])
    }

    /// The rules of one language, grouped by the first character of their
    /// pattern, Commons Codec's `getInstanceMap`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the language has no rule table,
    /// Commons Codec's `IllegalArgumentException`.
    pub fn instance_map(
        name_type: NameType,
        rule_type: RuleType,
        language: &str,
    ) -> Result<&'static BTreeMap<String, Vec<Rule>>> {
        RuleSet::get(name_type, rule_type)
            .by_language
            .get(language)
            .ok_or_else(|| {
                Error::illegal_argument(format!(
                    "No rules found for {}, {}, {}.",
                    name_type.short_name(),
                    rule_type.short_name(),
                    language
                ))
            })
    }

    /// The rules for a language set, Commons Codec's `getInstanceMap` overload.
    ///
    /// A set holding exactly one language uses that language's table; every
    /// other set uses the `any` table.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the chosen language has no table.
    pub fn instance_map_for_set(
        name_type: NameType,
        rule_type: RuleType,
        languages: &LanguageSet,
    ) -> Result<&'static BTreeMap<String, Vec<Rule>>> {
        let language = if languages.is_singleton() {
            languages
                .get_any()
                .expect("a singleton set has one language")
                .to_string()
        } else {
            ANY.to_string()
        };
        Rule::instance_map(name_type, rule_type, &language)
    }
}

/// Every rule table for one name type and rule type, Commons Codec's `RULES`.
#[derive(Debug)]
struct RuleSet {
    by_language: BTreeMap<String, BTreeMap<String, Vec<Rule>>>,
}

impl RuleSet {
    /// The tables for `name_type` and `rule_type`, loaded once.
    fn get(name_type: NameType, rule_type: RuleType) -> &'static RuleSet {
        static TABLES: OnceLock<Vec<Vec<RuleSet>>> = OnceLock::new();
        let tables = TABLES.get_or_init(|| {
            NameType::ALL
                .iter()
                .map(|&name_type| {
                    RuleType::ALL
                        .iter()
                        .map(|&rule_type| RuleSet::load(name_type, rule_type))
                        .collect()
                })
                .collect()
        });
        let name_index = NameType::ALL
            .iter()
            .position(|&candidate| candidate == name_type)
            .expect("every name type is listed");
        let rule_index = RuleType::ALL
            .iter()
            .position(|&candidate| candidate == rule_type)
            .expect("every rule type is listed");
        &tables[name_index][rule_index]
    }

    /// Loads every language's table for one name type and rule type.
    fn load(name_type: NameType, rule_type: RuleType) -> RuleSet {
        let mut by_language = BTreeMap::new();
        for language in Languages::get_instance(name_type).languages() {
            let name = rule_file_name(name_type, rule_type, language);
            let text =
                resource(&name).unwrap_or_else(|| panic!("missing Beider-Morse resource {name}"));
            by_language.insert(language.clone(), parse_rules(text, &name));
        }
        if rule_type != RuleType::Rules {
            let name = rule_file_name(name_type, rule_type, "common");
            let text =
                resource(&name).unwrap_or_else(|| panic!("missing Beider-Morse resource {name}"));
            by_language.insert("common".to_string(), parse_rules(text, &name));
        }
        RuleSet { by_language }
    }
}

/// The resource file name for a rule table, Commons Codec's
/// `createResourceName`.
fn rule_file_name(name_type: NameType, rule_type: RuleType, language: &str) -> String {
    format!(
        "{}_{}_{}.txt",
        name_type.short_name(),
        rule_type.short_name(),
        language
    )
}

/// Parses a rule table, Commons Codec's `parseRules`.
fn parse_rules(text: &str, location: &str) -> BTreeMap<String, Vec<Rule>> {
    let mut lines: BTreeMap<String, Vec<Rule>> = BTreeMap::new();
    let mut in_multiline_comment = false;

    for raw_line in text.lines() {
        let mut line = raw_line;
        if in_multiline_comment {
            if line.ends_with("*/") {
                in_multiline_comment = false;
            }
            continue;
        }
        if line.starts_with("/*") {
            in_multiline_comment = true;
            continue;
        }
        if let Some(index) = line.find("//") {
            line = &line[..index];
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(include) = line.strip_prefix("#include") {
            let include = include.trim();
            if include.contains(' ') {
                panic!("malformed import statement '{raw_line}' in {location}");
            }
            let name = format!("{include}.txt");
            let included =
                resource(&name).unwrap_or_else(|| panic!("missing Beider-Morse resource {name}"));
            for (key, rules) in parse_rules(included, &format!("{location}->{include}")) {
                lines.insert(key, rules);
            }
            continue;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() != 4 {
            panic!(
                "malformed rule statement split into {} parts: {raw_line} in {location}",
                parts.len()
            );
        }
        let pattern = strip_quotes(parts[0]);
        let l_context = strip_quotes(parts[1]);
        let r_context = strip_quotes(parts[2]);
        let phoneme = parse_phoneme_expr(&strip_quotes(parts[3]));
        let rule = Rule::new(&pattern, &l_context, &r_context, phoneme);
        let key = pattern.chars().next().map(String::from).unwrap_or_default();
        lines.entry(key).or_default().push(rule);
    }

    lines
}

/// Splits on `separator`, dropping trailing empty pieces, Java's
/// `String.split`.
fn java_split(value: &str, separator: char) -> Vec<&str> {
    let mut parts: Vec<&str> = value.split(separator).collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts
}

/// Removes surrounding double quotes, Commons Codec's `stripQuotes`.
fn strip_quotes(value: &str) -> String {
    let value = value.strip_prefix('"').unwrap_or(value);
    value.strip_suffix('"').unwrap_or(value).to_string()
}

/// Parses one phoneme, Commons Codec's `parsePhoneme`.
fn parse_phoneme(ph: &str) -> Phoneme {
    if let Some(open) = ph.find('[') {
        let before = &ph[..open];
        let inner = ph
            .strip_suffix(']')
            .unwrap_or_else(|| panic!("phoneme expression contains a '[' but does not end in ']'"));
        let inner = &inner[open + 1..];
        let langs = java_split(inner, '+').into_iter().map(str::to_string);
        return Phoneme::new(before, LanguageSet::from_languages(langs));
    }
    Phoneme::new(ph, LanguageSet::Any)
}

/// Parses a phoneme expression, Commons Codec's `parsePhonemeExpr`.
fn parse_phoneme_expr(ph: &str) -> PhonemeExpr {
    if ph.starts_with('(') {
        let body = ph
            .strip_suffix(')')
            .unwrap_or_else(|| panic!("phoneme starts with '(' so must end with ')'"));
        let body = &body[1..];
        let mut phonemes: Vec<Phoneme> = java_split(body, '|')
            .into_iter()
            .map(parse_phoneme)
            .collect();
        if body.starts_with('|') || body.ends_with('|') {
            phonemes.push(Phoneme::new("", LanguageSet::Any));
        }
        return PhonemeExpr::Many(phonemes);
    }
    PhonemeExpr::One(parse_phoneme(ph))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_languages_out_of_a_phoneme() {
        let phoneme = parse_phoneme("x[russian+english]");
        assert_eq!(phoneme.text(), "x");
        assert!(phoneme.languages().contains("russian"));
        assert!(phoneme.languages().contains("english"));
        assert!(!phoneme.languages().contains("french"));
    }

    #[test]
    fn a_phoneme_without_languages_applies_anywhere() {
        let phoneme = parse_phoneme("S");
        assert_eq!(phoneme.text(), "S");
        assert!(phoneme.languages().contains("klingon"));
    }

    #[test]
    fn parses_bracketed_expressions() {
        let expr = parse_phoneme_expr("(tS|x)");
        let texts: Vec<&str> = expr.phonemes().iter().map(Phoneme::text).collect();
        assert_eq!(texts, ["tS", "x"]);
    }

    #[test]
    fn a_leading_or_trailing_pipe_adds_an_empty_alternative() {
        let expr = parse_phoneme_expr("(|a)");
        let texts: Vec<&str> = expr.phonemes().iter().map(Phoneme::text).collect();
        assert_eq!(texts, ["", "a", ""]);
    }

    #[test]
    fn context_matching_uses_the_pattern_position() {
        // "c" before "e" or "i" gives "s".
        let rule = Rule::new(
            "c",
            "",
            "[iey]",
            PhonemeExpr::One(Phoneme::new("s", LanguageSet::Any)),
        );
        let input: Vec<char> = "circle".chars().collect();
        assert!(rule.pattern_and_context_matches(&input, 0));
        let input: Vec<char> = "cat".chars().collect();
        assert!(!rule.pattern_and_context_matches(&input, 0));
    }

    #[test]
    fn anchored_contexts_are_matched_as_literal_suffixes() {
        // A `$` context matches the literal text before it, even when that text
        // is a regular-expression metacharacter such as '.', which is how
        // Commons Codec's hand-written fast paths behave.
        let anchored = compile_context(".$");
        assert!(anchored.is_match(&['a', '.']));
        assert!(!anchored.is_match(&['a', 'b']));
    }

    #[test]
    fn a_start_context_matches_the_beginning() {
        let rule = Rule::new(
            "gh",
            "^",
            "",
            PhonemeExpr::One(Phoneme::new("g", LanguageSet::Any)),
        );
        let input: Vec<char> = "ghost".chars().collect();
        assert!(rule.pattern_and_context_matches(&input, 0));
        let input: Vec<char> = "agh".chars().collect();
        assert!(!rule.pattern_and_context_matches(&input, 1));
    }

    #[test]
    fn java_split_drops_trailing_empties() {
        assert_eq!(java_split("a+b", '+'), ["a", "b"]);
        assert_eq!(java_split("a+", '+'), ["a"]);
        assert_eq!(java_split("+a", '+'), ["", "a"]);
    }

    #[test]
    fn tables_load_for_every_name_type_and_rule_type() {
        for name_type in NameType::ALL {
            for rule_type in RuleType::ALL {
                let table = RuleSet::get(name_type, rule_type);
                assert!(!table.by_language.is_empty());
                assert!(table.by_language.contains_key(ANY));
            }
        }
    }
}
