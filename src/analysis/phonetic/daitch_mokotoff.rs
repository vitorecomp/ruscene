//! The Daitch–Mokotoff Soundex encoder and filter, Apache Commons Codec's
//! `DaitchMokotoffSoundex` and Lucene's `DaitchMokotoffSoundexFilter`.
//!
//! Daitch–Mokotoff is a refinement of Soundex tuned for Slavic and Yiddish
//! surnames: codes are six digits, the first letter is coded, and a name can
//! have several valid codes when its letters are ambiguous. The
//! [`DaitchMokotoffSoundex`] encoder returns all of them joined by `|`, and
//! [`DaitchMokotoffSoundexFilter`] indexes each as a synonym.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::Encoder;
use crate::analysis::token_filter::TokenFilter;
use crate::analysis::tokenizer::Token;
use crate::error::Result;

/// The code length of a Daitch–Mokotoff value, Commons Codec's `MAX_LENGTH`.
const MAX_LENGTH: usize = 6;

/// The replacement and folding rules, Commons Codec's `dmrules.txt`.
const DMRULES: &str = include_str!("dmrules.txt");

/// One replacement rule, Commons Codec's `Rule`.
///
/// A rule matches a pattern at the current position and supplies three
/// replacement sets: at the start of a word, before a vowel, and otherwise.
#[derive(Clone, Debug)]
struct Rule {
    pattern: String,
    replacement_at_start: Vec<String>,
    replacement_before_vowel: Vec<String>,
    replacement_default: Vec<String>,
}

impl Rule {
    fn new(
        pattern: &str,
        replacement_at_start: &str,
        replacement_before_vowel: &str,
        replacement_default: &str,
    ) -> Self {
        Rule {
            pattern: pattern.to_string(),
            replacement_at_start: split_replacements(replacement_at_start),
            replacement_before_vowel: split_replacements(replacement_before_vowel),
            replacement_default: split_replacements(replacement_default),
        }
    }

    fn pattern_length(&self) -> usize {
        self.pattern.chars().count()
    }

    /// The replacements to use for `context`, Commons Codec's `getReplacements`.
    fn replacements(&self, context: &[char], at_start: bool) -> &[String] {
        if at_start {
            return &self.replacement_at_start;
        }
        let next_index = self.pattern_length();
        let next_is_vowel = context
            .get(next_index)
            .is_some_and(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u'));
        if next_is_vowel {
            &self.replacement_before_vowel
        } else {
            &self.replacement_default
        }
    }

    /// Whether `context` begins with the pattern, Commons Codec's `matches`.
    fn matches(&self, context: &[char]) -> bool {
        self.pattern.chars().eq(context.iter().copied())
            || (self.pattern_length() <= context.len()
                && self
                    .pattern
                    .chars()
                    .eq(context[..self.pattern_length()].iter().copied()))
    }
}

/// Splits a `|`-separated replacement string, Commons Codec's `String.split`.
fn split_replacements(value: &str) -> Vec<String> {
    let parts: Vec<String> = value.split('|').map(str::to_string).collect();
    if parts.is_empty() {
        vec![String::new()]
    } else {
        parts
    }
}

/// The parsed rules and foldings, Commons Codec's static `RULES` and `FOLDINGS`.
#[derive(Debug)]
struct DmRules {
    rules: HashMap<char, Vec<Rule>>,
    foldings: HashMap<char, char>,
}

/// Returns the rules, parsing them once on first use.
fn rules() -> &'static DmRules {
    static RULES: OnceLock<DmRules> = OnceLock::new();
    RULES.get_or_init(|| parse_rules(DMRULES))
}

/// Parses the rules resource, Commons Codec's `parseRules`.
fn parse_rules(text: &str) -> DmRules {
    let mut rules: HashMap<char, Vec<Rule>> = HashMap::new();
    let mut foldings: HashMap<char, char> = HashMap::new();

    let mut in_multiline_comment = false;
    for raw_line in text.lines() {
        if in_multiline_comment {
            if raw_line.trim_end().ends_with("*/") {
                in_multiline_comment = false;
            }
            continue;
        }
        if raw_line.starts_with("/*") {
            in_multiline_comment = !raw_line.trim_end().ends_with("*/");
            continue;
        }
        let line = match raw_line.find("//") {
            Some(index) => &raw_line[..index],
            None => raw_line,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.contains('=') {
            // A folding: one character equated to one ASCII character.
            let parts: Vec<&str> = line.split('=').collect();
            if parts.len() == 2 && parts[0].chars().count() == 1 && parts[1].chars().count() == 1 {
                foldings.insert(
                    parts[0].chars().next().expect("one char"),
                    parts[1].chars().next().expect("one char"),
                );
            }
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() != 4 {
            continue;
        }
        let rule = Rule::new(
            &strip_quotes(parts[0]),
            &strip_quotes(parts[1]),
            &strip_quotes(parts[2]),
            &strip_quotes(parts[3]),
        );
        let key = rule.pattern.chars().next().expect("non-empty pattern");
        rules.entry(key).or_default().push(rule);
    }

    // Longer patterns win; `sort_by` is stable, so equal lengths keep file order.
    for list in rules.values_mut() {
        list.sort_by_key(|rule| std::cmp::Reverse(rule.pattern_length()));
    }

    DmRules { rules, foldings }
}

/// Removes surrounding double quotes, Commons Codec's `stripQuotes`.
fn strip_quotes(value: &str) -> String {
    let mut value = value;
    if value.starts_with('"') {
        value = &value[1..];
    }
    if value.ends_with('"') {
        value = &value[..value.len() - 1];
    }
    value.to_string()
}

/// One in-progress encoding, Commons Codec's `Branch`.
#[derive(Clone, Debug)]
struct Branch {
    builder: String,
    last_replacement: Option<String>,
}

impl Branch {
    fn new() -> Self {
        Branch {
            builder: String::new(),
            last_replacement: None,
        }
    }

    /// A copy of this branch, Commons Codec's `createBranch`.
    fn create_branch(&self) -> Self {
        Branch {
            builder: self.builder.clone(),
            last_replacement: self.last_replacement.clone(),
        }
    }

    /// Appends `replacement`, skipping a redundant one, Commons Codec's
    /// `processNextReplacement`.
    fn process_next_replacement(&mut self, replacement: &str, force: bool) {
        let append = self.last_replacement.is_none()
            || !self
                .last_replacement
                .as_deref()
                .is_some_and(|last| last.ends_with(replacement))
            || force;
        if append && self.builder.len() < MAX_LENGTH {
            self.builder.push_str(replacement);
            if self.builder.len() > MAX_LENGTH {
                self.builder.truncate(MAX_LENGTH);
            }
        }
        self.last_replacement = Some(replacement.to_string());
    }

    /// Pads the code to [`MAX_LENGTH`], Commons Codec's `finish`.
    fn finish(&mut self) {
        while self.builder.len() < MAX_LENGTH {
            self.builder.push('0');
        }
    }
}

/// Encodes surnames into their Daitch–Mokotoff code, Commons Codec's
/// `DaitchMokotoffSoundex`.
///
/// [`soundex`](Self::soundex) keeps every branch, joined by `|`;
/// [`encode`](Self::encode) returns only the first. With folding enabled —
/// Commons Codec's default — accented letters are folded to ASCII first.
#[derive(Clone, Copy, Debug)]
pub struct DaitchMokotoffSoundex {
    folding: bool,
}

impl Default for DaitchMokotoffSoundex {
    fn default() -> Self {
        DaitchMokotoffSoundex::new()
    }
}

impl DaitchMokotoffSoundex {
    /// Creates an encoder with ASCII folding enabled, Commons Codec's
    /// no-argument constructor.
    pub const fn new() -> Self {
        DaitchMokotoffSoundex { folding: true }
    }

    /// Creates an encoder, choosing whether to fold accented letters.
    pub const fn with_folding(folding: bool) -> Self {
        DaitchMokotoffSoundex { folding }
    }

    /// Whether accented letters are folded to ASCII.
    pub const fn folding(&self) -> bool {
        self.folding
    }

    /// The Daitch–Mokotoff codes for `source`, joined by `|`, Commons Codec's
    /// `soundex`.
    pub fn soundex(&self, source: &str) -> String {
        self.soundex_branches(source, true).join("|")
    }

    /// The first Daitch–Mokotoff code for `source`, Commons Codec's `encode`.
    pub fn encode(&self, source: &str) -> String {
        self.soundex_branches(source, false)
            .into_iter()
            .next()
            .unwrap_or_default()
    }

    /// Lowercases `input`, drops whitespace and folds accents, Commons Codec's
    /// `cleanup`.
    fn cleanup(&self, input: &str) -> Vec<char> {
        let mut out = Vec::with_capacity(input.chars().count());
        for ch in input.chars() {
            if ch.is_whitespace() {
                continue;
            }
            let lowered = ch.to_lowercase().next().unwrap_or(ch);
            let folded = if self.folding {
                rules().foldings.get(&lowered).copied().unwrap_or(lowered)
            } else {
                lowered
            };
            out.push(folded);
        }
        out
    }

    /// Runs the algorithm, branching or not, Commons Codec's
    /// `soundex(String, boolean)`.
    fn soundex_branches(&self, source: &str, branching: bool) -> Vec<String> {
        let input = self.cleanup(source);
        let mut current = vec![Branch::new()];
        let mut last_char = '\0';
        let mut index = 0;

        while index < input.len() {
            let ch = input[index];
            if ch.is_whitespace() {
                index += 1;
                continue;
            }
            let context = &input[index..];
            let Some(rule_list) = rules().rules.get(&ch) else {
                index += 1;
                continue;
            };

            let mut advance = 1;
            for rule in rule_list {
                if !rule.matches(context) {
                    continue;
                }
                let replacements = rule.replacements(context, last_char == '\0');
                let branching_required = replacements.len() > 1 && branching;
                let force = last_char == 'm' && ch == 'n' || last_char == 'n' && ch == 'm';

                if branching {
                    let mut next = Vec::new();
                    for branch in &current {
                        for replacement in replacements {
                            let mut next_branch = if branching_required {
                                branch.create_branch()
                            } else {
                                branch.clone()
                            };
                            next_branch.process_next_replacement(replacement, force);
                            push_unique(&mut next, next_branch);
                        }
                    }
                    current = next;
                } else {
                    let replacement = &replacements[0];
                    for branch in &mut current {
                        branch.process_next_replacement(replacement, force);
                    }
                }

                advance = rule.pattern_length();
                break;
            }

            index += advance;
            last_char = ch;
        }

        current
            .iter_mut()
            .map(|branch| {
                branch.finish();
                branch.builder.clone()
            })
            .collect()
    }
}

/// Appends `branch` unless an equal branch is already present, Commons Codec's
/// `LinkedHashSet.add`.
fn push_unique(branches: &mut Vec<Branch>, branch: Branch) {
    if !branches
        .iter()
        .any(|existing| existing.builder == branch.builder)
    {
        branches.push(branch);
    }
}

impl Encoder for DaitchMokotoffSoundex {
    fn encode(&self, value: &str) -> Result<String> {
        Ok(DaitchMokotoffSoundex::encode(self, value))
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(*self)
    }
}

/// Adds each Daitch–Mokotoff code of a token as a synonym, or replaces the
/// token with its first code, Lucene's `DaitchMokotoffSoundexFilter`.
///
/// A token whose encoding has several branches contributes one token per
/// branch, all at the token's position. With `inject` set — Lucene's default —
/// the original token is kept before the codes; otherwise the first code
/// replaces it.
#[derive(Clone, Debug)]
pub struct DaitchMokotoffSoundexFilter {
    encoder: DaitchMokotoffSoundex,
    inject: bool,
}

impl DaitchMokotoffSoundexFilter {
    /// Creates a filter over the default (folding) encoder.
    pub fn new(inject: bool) -> Self {
        DaitchMokotoffSoundexFilter {
            encoder: DaitchMokotoffSoundex::new(),
            inject,
        }
    }

    /// Whether the original token is kept alongside the codes.
    pub fn inject(&self) -> bool {
        self.inject
    }

    /// Sets whether the original token is kept alongside the codes.
    pub fn set_inject(&mut self, inject: bool) {
        self.inject = inject;
    }

    /// The encoder in use.
    pub fn encoder(&self) -> &DaitchMokotoffSoundex {
        &self.encoder
    }
}

impl TokenFilter for DaitchMokotoffSoundexFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut out = Vec::with_capacity(tokens.len());
        for token in tokens {
            if token.term.is_empty() {
                out.push(token);
                continue;
            }
            let encoded = self.encoder.soundex(&token.term);
            let alternatives: Vec<&str> =
                encoded.split('|').filter(|part| !part.is_empty()).collect();
            if alternatives.is_empty() {
                out.push(token);
                continue;
            }
            // Lucene emits the original first when injecting, then every code;
            // otherwise the first code replaces it. All variants share the
            // token's position.
            if self.inject {
                out.push(token.clone());
            }
            for alternative in alternatives {
                let mut synonym = token.clone();
                synonym.term = alternative.to_string();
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

    // Expected codes verified against Apache Commons Codec 1.17.1 by
    // `tools/phonetic/java_oracle.sh`.
    #[test]
    fn encodes_single_branch_names() {
        let dm = DaitchMokotoffSoundex::new();
        assert_eq!(dm.encode("Robert"), "979300");
        assert_eq!(dm.encode("Smith"), "463000");
        assert_eq!(dm.encode("Tymczak"), "364500");
        assert_eq!(dm.encode("Ashcraft"), "049730");
        assert_eq!(dm.encode("Jackson"), "154600");
        assert_eq!(dm.encode("Muller"), "689000");
        assert_eq!(dm.encode("Ivanov"), "076700");
        assert_eq!(dm.encode("Nowak"), "675000");
        assert_eq!(dm.encode("Zlotnik"), "483650");
    }

    #[test]
    fn keeps_every_branch() {
        let dm = DaitchMokotoffSoundex::new();
        assert_eq!(dm.soundex("LIPSHITZ"), "874400");
        assert_eq!(dm.soundex("SZCZEBRZESZYN"), "274460|279446");
        assert_eq!(dm.soundex("Wojciechowski"), "744745|745745|754745|755745");
        // `encode` keeps only the first branch.
        assert_eq!(dm.encode("SZCZEBRZESZYN"), "274460");
    }

    #[test]
    fn folds_accents_and_pads() {
        let folding = DaitchMokotoffSoundex::new();
        let plain = DaitchMokotoffSoundex::with_folding(false);
        assert!(folding.folding());
        assert!(!plain.folding());
        assert_eq!(folding.soundex("Müller"), "689000");
        assert_eq!(plain.soundex("Müller"), "689000");
        assert_eq!(folding.encode(""), "000000");
    }

    #[test]
    fn is_usable_as_an_encoder() {
        let dm = DaitchMokotoffSoundex::new();
        let boxed: Box<dyn Encoder> = Box::new(dm);
        assert_eq!(boxed.encode("Robert").unwrap(), "979300");
        assert_eq!(boxed.clone().encode("Smith").unwrap(), "463000");
    }

    fn token(term: &str, position: i32) -> Token {
        Token {
            term: term.to_string(),
            position,
            ..Token::default()
        }
    }

    #[test]
    fn filter_injects_every_code_after_the_original() {
        let filter = DaitchMokotoffSoundexFilter::new(true);
        let filtered = filter.filter(vec![token("Wojciechowski", 0)]);
        let terms: Vec<&str> = filtered.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(
            terms,
            ["Wojciechowski", "744745", "745745", "754745", "755745"]
        );
        assert!(filtered.iter().all(|token| token.position == 0));
    }

    #[test]
    fn filter_replaces_without_injecting() {
        let filter = DaitchMokotoffSoundexFilter::new(false);
        let filtered = filter.filter(vec![token("SZCZEBRZESZYN", 3)]);
        let terms: Vec<&str> = filtered.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["274460", "279446"]);
        assert!(filtered.iter().all(|token| token.position == 3));
    }

    #[test]
    fn filter_passes_empty_tokens_through() {
        let filter = DaitchMokotoffSoundexFilter::new(true);
        let filtered = filter.filter(vec![token("", 0)]);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].term, "");
    }
}
