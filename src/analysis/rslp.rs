//! The RSLP stemming engine, Lucene's `org.apache.lucene.analysis.pt.RSLPStemmerBase`.
//!
//! RSLP — "Removedor de Sufixos da Língua Portuguesa" — describes a stemmer as
//! a sequence of *steps*, each an ordered list of *rules* that strip a suffix
//! and optionally append a replacement. Lucene's Galician and Portuguese
//! stemmers are nothing but a choice of steps read from a `.rslp` data file, so
//! this module implements the engine once and lets both languages share it.
//!
//! The data files ([`GALICIAN`] and [`PORTUGUESE`]) are bundled verbatim from
//! Lucene's `resources/org/apache/lucene/analysis/{gl,pt}` directories.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use super::token_filter::TokenFilter;
use super::tokenizer::Token;
use crate::error::{Error, Result};

/// The Galician RSLP step description, Lucene's `gl/galician.rslp`.
pub const GALICIAN: &str = include_str!("rslp/galician.rslp");

/// The Portuguese RSLP step description, Lucene's `pt/portuguese.rslp`.
pub const PORTUGUESE: &str = include_str!("rslp/portuguese.rslp");

/// How a rule's exception list is matched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Exceptions {
    /// The rule accepts every word that ends with its suffix.
    #[default]
    None,
    /// Whole-word exceptions: a word equal to one of these is rejected, and the
    /// description file's step flag is `1` — Lucene's `RuleWithSetExceptions`.
    Words(BTreeSet<Vec<char>>),
    /// Suffix exceptions: a word ending with one of these is rejected, and the
    /// description file's step flag is `0` — Lucene's
    /// `RuleWithSuffixExceptions`.
    Suffixes(Vec<Vec<char>>),
}

impl Exceptions {
    /// Whether `word` is exempt from the rule.
    fn exempts(&self, word: &[char]) -> bool {
        match self {
            Exceptions::None => false,
            Exceptions::Words(words) => words.contains(word),
            Exceptions::Suffixes(suffixes) => suffixes.iter().any(|suffix| word.ends_with(suffix)),
        }
    }
}

/// One RSLP rule: strip `suffix`, leaving at least `min` characters, then append
/// `replacement`.
#[derive(Clone, Debug)]
pub struct Rule {
    suffix: Vec<char>,
    replacement: Vec<char>,
    min: usize,
    exceptions: Exceptions,
}

impl Rule {
    /// Creates a rule with no exceptions.
    pub fn new(suffix: &str, min: usize, replacement: &str) -> Self {
        Rule {
            suffix: suffix.chars().collect(),
            replacement: replacement.chars().collect(),
            min,
            exceptions: Exceptions::None,
        }
    }

    /// Whether `word` matches this rule.
    pub fn matches(&self, word: &[char]) -> bool {
        word.len() >= self.min + self.suffix.len()
            && word.ends_with(&self.suffix)
            && !self.exceptions.exempts(word)
    }

    /// Applies this rule to `word`, returning the new length.
    pub fn replace(&self, word: &mut Vec<char>) -> usize {
        word.truncate(word.len() - self.suffix.len());
        word.extend_from_slice(&self.replacement);
        word.len()
    }
}

/// One RSLP step: an ordered list of rules, guarded by a minimum word length
/// and an optional set of conditional suffixes.
#[derive(Clone, Debug)]
pub struct Step {
    name: String,
    rules: Vec<Rule>,
    min: usize,
    conditions: Option<Vec<Vec<char>>>,
}

impl Step {
    /// The step's name in the description file, e.g. `Plural`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The shortest word this step will look at.
    ///
    /// A description file may declare `0`, in which case the value is derived
    /// from the rules, exactly as Lucene does.
    pub const fn min(&self) -> usize {
        self.min
    }

    /// How many rules the step holds.
    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    /// The conditional suffixes a word must end with to enter this step.
    pub fn conditions(&self) -> Option<&[Vec<char>]> {
        self.conditions.as_deref()
    }

    /// Applies the step to `word`, returning the new length.
    ///
    /// The first matching rule wins; a word shorter than [`min`](Step::min) or
    /// missing every conditional suffix is returned untouched.
    pub fn apply(&self, word: &mut Vec<char>) -> usize {
        if word.len() < self.min {
            return word.len();
        }
        if let Some(conditions) = &self.conditions
            && !conditions.iter().any(|suffix| word.ends_with(suffix))
        {
            return word.len();
        }
        for rule in &self.rules {
            if rule.matches(word) {
                return rule.replace(word);
            }
        }
        word.len()
    }
}

/// Parses an RSLP step description into its named steps.
pub fn parse(text: &str) -> Result<BTreeMap<String, Step>> {
    let mut steps = BTreeMap::new();
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'));

    while let Some(header) = lines.next() {
        let step = parse_step(header, &mut lines)?;
        steps.insert(step.name.clone(), step);
    }
    Ok(steps)
}

/// Parses one step, starting at its header line and consuming its rules.
fn parse_step<'a>(header: &str, lines: &mut impl Iterator<Item = &'a str>) -> Result<Step> {
    // A step header opens the step itself, so only its leading brace is
    // stripped; the trailing brace on the line closes the condition list.
    let header = header
        .strip_prefix('{')
        .and_then(|inner| inner.strip_suffix(','))
        .ok_or_else(|| {
            Error::corrupt(format!(
                "RSLP step header must start with '{{' and end with ',': {header:?}"
            ))
        })?;
    let fields = split_fields(header);
    if fields.len() != 4 {
        return Err(Error::corrupt(format!(
            "RSLP step header needs 4 fields: {header:?}"
        )));
    }
    let name = parse_quoted(&fields[0])?;
    let min = parse_usize(&fields[1])?;
    let type_flag = parse_usize(&fields[2])?;
    let conditions = parse_list(&fields[3])?
        .into_iter()
        .map(|suffix| suffix.chars().collect())
        .collect::<Vec<Vec<char>>>();
    let conditions = (!conditions.is_empty()).then_some(conditions);

    let mut rules = Vec::new();
    loop {
        let line = lines
            .next()
            .ok_or_else(|| Error::corrupt(format!("RSLP step {name:?} has no closing rule")))?;
        let last = line.ends_with("};");
        let rule_text = if last {
            &line[..line.len() - 2]
        } else if let Some(text) = line.strip_suffix(',') {
            text
        } else {
            return Err(Error::corrupt(format!(
                "RSLP rule must end with ',' or '}};': {line:?}"
            )));
        };
        rules.push(parse_rule(rule_text, type_flag)?);
        if last {
            break;
        }
    }

    // Lucene derives a step's minimum word length from its rules when the file
    // declares none.
    let min = if min == 0 {
        rules
            .iter()
            .map(|rule| rule.min + rule.suffix.len())
            .min()
            .unwrap_or(0)
    } else {
        min
    };

    Ok(Step {
        name,
        rules,
        min,
        conditions,
    })
}

/// Parses one rule line, whose outer braces have already been verified.
fn parse_rule(text: &str, type_flag: usize) -> Result<Rule> {
    let fields = split_fields(outer_braces(text, "rule")?);
    if !(2..=4).contains(&fields.len()) {
        return Err(Error::corrupt(format!(
            "RSLP rule needs 2 to 4 fields: {text:?}"
        )));
    }
    let suffix = parse_quoted(&fields[0])?;
    let min = parse_usize(&fields[1])?;
    let replacement = match fields.get(2) {
        Some(field) => parse_quoted(field)?,
        None => String::new(),
    };
    let mut rule = Rule::new(&suffix, min, &replacement);
    if let Some(field) = fields.get(3) {
        let exceptions = parse_list(field)?;
        rule.exceptions = if type_flag == 1 {
            Exceptions::Words(
                exceptions
                    .into_iter()
                    .map(|word| word.chars().collect())
                    .collect(),
            )
        } else {
            Exceptions::Suffixes(
                exceptions
                    .into_iter()
                    .map(|word| word.chars().collect())
                    .collect(),
            )
        };
    }
    Ok(rule)
}

/// Strips the outer `{`/`}` of a step header or rule, checking they are there.
fn outer_braces<'a>(text: &'a str, what: &str) -> Result<&'a str> {
    text.strip_prefix('{')
        .and_then(|inner| inner.strip_suffix('}'))
        .ok_or_else(|| Error::corrupt(format!("RSLP {what} is not braced: {text:?}")))
}

/// Splits a braced body on the commas outside quotes and nested braces.
fn split_fields(inner: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quoted = false;
    for ch in inner.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                current.push(ch);
            }
            '{' if !quoted => {
                depth += 1;
                current.push(ch);
            }
            '}' if !quoted => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if !quoted && depth == 0 => {
                fields.push(current.trim().to_string());
                current = String::new();
            }
            _ => current.push(ch),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

/// Parses a quoted string field.
fn parse_quoted(field: &str) -> Result<String> {
    field
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .map(str::to_string)
        .ok_or_else(|| Error::corrupt(format!("RSLP field is not quoted: {field:?}")))
}

/// Parses a `{...}` list of quoted strings, Lucene's `parseList`.
fn parse_list(field: &str) -> Result<Vec<String>> {
    let inner = outer_braces(field, "list")?;
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    split_fields(inner)
        .iter()
        .map(|item| parse_quoted(item))
        .collect()
}

/// Parses an unsigned integer field.
fn parse_usize(field: &str) -> Result<usize> {
    field
        .parse()
        .map_err(|_| Error::corrupt(format!("RSLP field is not a number: {field:?}")))
}

/// Folds the accented characters of an RSLP stem, Lucene's accent-removal tail.
fn fold_accents(word: &mut [char], table: &[(char, char)]) {
    for ch in word.iter_mut() {
        if let Some((_, replacement)) = table.iter().find(|(from, _)| from == ch) {
            *ch = *replacement;
        }
    }
}

/// The GSAL (Galician) accent set, Lucene's `GalicianStemmer` tail.
const GALICIAN_ACCENTS: [(char, char); 6] = [
    ('\u{e1}', 'a'), // á
    ('\u{e9}', 'e'), // é
    ('\u{ea}', 'e'), // ê
    ('\u{ed}', 'i'), // í
    ('\u{f3}', 'o'), // ó
    ('\u{fa}', 'u'), // ú
];

/// The RSLP (Portuguese) accent set, Lucene's `PortugueseStemmer` tail.
const PORTUGUESE_ACCENTS: [(char, char); 27] = [
    ('\u{e0}', 'a'), // à
    ('\u{e1}', 'a'), // á
    ('\u{e2}', 'a'), // â
    ('\u{e3}', 'a'), // ã
    ('\u{e4}', 'a'), // ä
    ('\u{e5}', 'a'), // å
    ('\u{e7}', 'c'), // ç
    ('\u{e8}', 'e'), // è
    ('\u{e9}', 'e'), // é
    ('\u{ea}', 'e'), // ê
    ('\u{eb}', 'e'), // ë
    ('\u{ec}', 'i'), // ì
    ('\u{ed}', 'i'), // í
    ('\u{ee}', 'i'), // î
    ('\u{ef}', 'i'), // ï
    ('\u{f1}', 'n'), // ñ
    ('\u{f2}', 'o'), // ò
    ('\u{f3}', 'o'), // ó
    ('\u{f4}', 'o'), // ô
    ('\u{f5}', 'o'), // õ
    ('\u{f6}', 'o'), // ö
    ('\u{f9}', 'u'), // ù
    ('\u{fa}', 'u'), // ú
    ('\u{fb}', 'u'), // û
    ('\u{fc}', 'u'), // ü
    ('\u{fd}', 'y'), // ý
    ('\u{ff}', 'y'), // ÿ
];

/// The Galician RSLP stemmer, Lucene's `org.apache.lucene.analysis.gl.GalicianStemmer`.
///
/// The algorithm is just an ordering of the steps in the bundled Galician
/// description, followed by the RSLG accent removal.
pub struct GalicianStemmer;

impl GalicianStemmer {
    /// The parsed `galician.rslp` steps, parsed once.
    fn steps() -> &'static BTreeMap<String, Step> {
        static STEPS: OnceLock<BTreeMap<String, Step>> = OnceLock::new();
        STEPS.get_or_init(|| parse(GALICIAN).expect("the bundled Galician description parses"))
    }

    /// Stems `word` in place.
    pub fn stem(word: &mut Vec<char>) {
        let steps = Self::steps();
        let step = |name: &str| -> &Step {
            steps
                .get(name)
                .expect("the Galician description declares every step")
        };

        step("Plural").apply(word);
        step("Unification").apply(word);
        step("Adverb").apply(word);
        // `Augmentative` repeats until it stops changing the word.
        loop {
            let before = word.len();
            step("Augmentative").apply(word);
            if word.len() == before {
                break;
            }
        }
        // `Noun` and `Verb` are alternatives: the verb step only fires when the
        // noun step removed nothing.
        let before_noun = word.len();
        step("Noun").apply(word);
        if word.len() == before_noun {
            step("Verb").apply(word);
        }
        step("Vowel").apply(word);
        fold_accents(word, &GALICIAN_ACCENTS);
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        Self::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// The Portuguese RSLP stemmer, Lucene's
/// `org.apache.lucene.analysis.pt.PortugueseStemmer` (the Orengo stemmer).
pub struct PortugueseStemmer;

impl PortugueseStemmer {
    /// The parsed `portuguese.rslp` steps, parsed once.
    fn steps() -> &'static BTreeMap<String, Step> {
        static STEPS: OnceLock<BTreeMap<String, Step>> = OnceLock::new();
        STEPS.get_or_init(|| parse(PORTUGUESE).expect("the bundled Portuguese description parses"))
    }

    /// Stems `word` in place.
    pub fn stem(word: &mut Vec<char>) {
        let steps = Self::steps();
        let step = |name: &str| -> &Step {
            steps
                .get(name)
                .expect("the Portuguese description declares every step")
        };

        step("Plural").apply(word);
        step("Adverb").apply(word);
        step("Feminine").apply(word);
        step("Augmentative").apply(word);
        // `Noun`, `Verb` and `Vowel` are a fallback chain: each fires only when
        // every step before it removed nothing.
        let before_noun = word.len();
        step("Noun").apply(word);
        if word.len() == before_noun {
            let before_verb = word.len();
            step("Verb").apply(word);
            if word.len() == before_verb {
                step("Vowel").apply(word);
            }
        }
        fold_accents(word, &PORTUGUESE_ACCENTS);
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        Self::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Stems every token with [`GalicianStemmer`], Lucene's `GalicianStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct GalicianStemFilter;

impl GalicianStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        GalicianStemFilter
    }
}

impl TokenFilter for GalicianStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = GalicianStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Stems every token with [`PortugueseStemmer`], Lucene's `PortugueseStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PortugueseStemFilter;

impl PortugueseStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        PortugueseStemFilter
    }
}

impl TokenFilter for PortugueseStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = PortugueseStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The minimal Portuguese stemmer, Lucene's
/// `org.apache.lucene.analysis.pt.PortugueseMinimalStemmer`.
///
/// It is just the "Plural" step of the Portuguese RSLP description — the
/// "RSLP-S" algorithm of Orengo et al. — with no accent folding.
pub struct PortugueseMinimalStemmer;

impl PortugueseMinimalStemmer {
    /// The parsed `portuguese.rslp` steps, parsed once.
    fn steps() -> &'static BTreeMap<String, Step> {
        static STEPS: OnceLock<BTreeMap<String, Step>> = OnceLock::new();
        STEPS.get_or_init(|| parse(PORTUGUESE).expect("the bundled Portuguese description parses"))
    }

    /// Stems `word` in place with the "Plural" step.
    pub fn stem(word: &mut Vec<char>) {
        let steps = Self::steps();
        let step = steps
            .get("Plural")
            .expect("the Portuguese description declares the Plural step");
        step.apply(word);
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        Self::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Stems every token with [`PortugueseMinimalStemmer`], Lucene's
/// `PortugueseMinimalStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PortugueseMinimalStemFilter;

impl PortugueseMinimalStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        PortugueseMinimalStemFilter
    }
}

impl TokenFilter for PortugueseMinimalStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = PortugueseMinimalStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(word: &str) -> Vec<char> {
        word.chars().collect()
    }

    fn stem_with(step: &Step, word: &str) -> String {
        let mut buffer = chars(word);
        step.apply(&mut buffer);
        buffer.into_iter().collect()
    }

    #[test]
    fn the_galician_description_parses() {
        let steps = parse(GALICIAN).unwrap();
        let names: Vec<&str> = steps.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "Adverb",
                "Augmentative",
                "Noun",
                "Plural",
                "Unification",
                "Verb",
                "Vowel"
            ]
        );

        let plural = &steps["Plural"];
        assert_eq!(plural.min(), 3, "declared in the file");
        assert_eq!(plural.conditions().unwrap().len(), 1);
        assert_eq!(plural.rule_count(), 20);
        assert_eq!(steps["Unification"].rule_count(), 27);
        assert_eq!(steps["Verb"].rule_count(), 164);
        // A `0` minimum is derived from the rules: the shortest
        // `min + suffix.len()` among them.
        assert!(steps["Unification"].min() > 0);
        assert!(steps["Vowel"].min() > 0);
    }

    #[test]
    fn the_portuguese_description_parses() {
        let steps = parse(PORTUGUESE).unwrap();
        let names: Vec<&str> = steps.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "Adverb",
                "Augmentative",
                "Feminine",
                "Noun",
                "Plural",
                "Verb",
                "Vowel"
            ]
        );

        let feminine = &steps["Feminine"];
        assert_eq!(feminine.conditions().unwrap(), &[chars("a"), chars("ã")]);
        assert_eq!(steps["Plural"].conditions().unwrap(), &[chars("s")]);
    }

    #[test]
    fn plural_rules_match_the_descriptions_own_examples() {
        let steps = parse(GALICIAN).unwrap();
        let plural = &steps["Plural"];

        assert_eq!(stem_with(plural, "bons"), "bon");
        assert_eq!(stem_with(plural, "xamós"), "xamón");
        assert_eq!(stem_with(plural, "cadrís"), "cadril");
        assert_eq!(stem_with(plural, "casas"), "casa");
        assert_eq!(stem_with(plural, "balões"), "balón");
        // Whole-word exceptions survive every rule of the step.
        assert_eq!(stem_with(plural, "país"), "país");
    }

    #[test]
    fn a_step_ignores_words_below_its_minimum() {
        let steps = parse(GALICIAN).unwrap();
        let plural = &steps["Plural"];
        // Shorter than the step's minimum of 3.
        assert_eq!(stem_with(plural, "es"), "es");

        // And a word that does not satisfy the conditional suffix never enters
        // the step, even when a rule would match.
        let mut word = chars("bon");
        assert_eq!(plural.apply(&mut word), 3);
        assert_eq!(word, chars("bon"));
    }

    #[test]
    fn rules_report_the_minimum_remaining_length() {
        let rule = Rule::new("es", 2, "");
        // Leaving two characters after the suffix needs four in total.
        assert!(!rule.matches(&chars("ies")));
        assert!(rule.matches(&chars("ries")));
        let mut word = chars("ries");
        assert_eq!(rule.replace(&mut word), 2);
        assert_eq!(word, chars("ri"));

        // A replacement may lengthen the word.
        let rule = Rule::new("óns", 1, "ón");
        let mut word = chars("luns");
        assert_eq!(rule.replace(&mut word), 3);
        assert_eq!(word, chars("lón"));
    }

    #[test]
    fn whole_word_exceptions_reject_an_exact_word() {
        let steps = parse(
            r#"{ "Plural", 3, 1, {"s"},
                 {"s",2,"",{"cais","mais"}},
                 {"ns",1,"n"}};"#,
        )
        .unwrap();
        let plural = &steps["Plural"];
        assert_eq!(stem_with(plural, "cais"), "cais");
        assert_eq!(stem_with(plural, "mais"), "mais");
        // A word merely *ending* with an exception still matches.
        assert_eq!(stem_with(plural, "casas"), "casa");
        // The next rule still fires for a word the first rule does not match.
        assert_eq!(stem_with(plural, "bons"), "bon");
    }

    #[test]
    fn suffix_exceptions_reject_a_suffix() {
        let steps = parse(
            r#"{ "Verb", 0, 0, {},
                 {"ar",2,"",{"izar"}}};"#,
        )
        .unwrap();
        let verb = &steps["Verb"];
        assert_eq!(stem_with(verb, "izar"), "izar");
        assert_eq!(stem_with(verb, "cantar"), "cant");
    }

    #[test]
    fn the_last_rule_of_a_step_closes_the_braces() {
        // The description's final rule carries the step's closing brace and the
        // terminating semicolon on the same line.
        let steps = parse(
            r#"{ "Adverb", 0, 0, {},
                 {"mente",4,"",{}},
                 {"i",3}};"#,
        )
        .unwrap();
        assert_eq!(steps["Adverb"].rule_count(), 2);
        assert_eq!(stem_with(&steps["Adverb"], "facilmente"), "facil");
    }

    #[test]
    fn malformed_descriptions_are_rejected() {
        assert!(parse("Plural, 3, 1, {s},").is_err());
        assert!(parse("{ \"Plural\", 3, 1, {\"s\"},").is_err());
        assert!(parse("{\"Plural\", 3, 1, {\"s\"},\n {\"s\",2},").is_err());
        assert!(parse("{\"Plural\", 3, 1, {\"s\"},\n {s,2}};").is_err());
    }

    fn token(term: &str) -> Token {
        Token {
            term: term.to_string(),
            ..Token::default()
        }
    }

    #[test]
    fn galician_stemmer_applies_the_step_order() {
        // `Plural` strips the plural, `Unification` normalizes the ending, and
        // the noun/verb alternative fires exactly once.
        assert_eq!(GalicianStemmer::stem_str("abafante"), "abaf");
        assert_eq!(GalicianStemmer::stem_str("abandona"), "abandon");
        assert_eq!(GalicianStemmer::stem_str("abertura"), "abert");
        assert_eq!(GalicianStemmer::stem_str("cancións"), "cant");
        assert_eq!(GalicianStemmer::stem_str("corazón"), "cor");

        // The RSLG accent removal strips the acute accents a stem can end with.
        assert_eq!(GalicianStemmer::stem_str("abrirá"), "abr");
        assert_eq!(GalicianStemmer::stem_str("admitirá"), "admit");

        // Short words survive untouched.
        assert_eq!(GalicianStemmer::stem_str("a"), "a");
        assert_eq!(GalicianStemmer::stem_str(""), "");
    }

    #[test]
    fn portuguese_stemmer_applies_the_step_order() {
        assert_eq!(PortugueseStemmer::stem_str("felizmente"), "feliz");
        assert_eq!(PortugueseStemmer::stem_str("canções"), "cancao");
        assert_eq!(PortugueseStemmer::stem_str("freqüência"), "frequ");
        // The RSLP accent removal folds `ç` and the diaeresis as well.
        assert_eq!(PortugueseStemmer::stem_str("agüenta"), "aguent");
        assert_eq!(PortugueseStemmer::stem_str(""), "");
    }

    #[test]
    fn the_filters_stem_but_respect_the_keyword_attribute() {
        let gl = GalicianStemFilter::new();
        let stems = gl.filter(vec![token("abertura"), token("abandona")]);
        assert_eq!(stems[0].term, "abert");
        assert_eq!(stems[1].term, "abandon");

        let pt = PortugueseStemFilter::new();
        let stems = pt.filter(vec![token("felizmente")]);
        assert_eq!(stems[0].term, "feliz");

        let marked = Token {
            keyword: true,
            ..token("abertura")
        };
        let kept = gl.filter(vec![marked]);
        assert_eq!(kept[0].term, "abertura", "a keyword token is not stemmed");

        // Both filters are cloneable through the trait object.
        let cloned: Box<dyn TokenFilter> = gl.clone_box();
        assert_eq!(cloned.filter(vec![token("abandona")])[0].term, "abandon");
    }
}
