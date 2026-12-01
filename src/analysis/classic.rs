//! Lucene's `ClassicAnalyzer` family: the pre-3.1 `StandardAnalyzer`.
//!
//! [`ClassicTokenizer`] reproduces the hand-written scanner that Lucene's
//! `ClassicTokenizerImpl.jflex` compiles to: instead of UAX#29 text
//! segmentation it recognizes classic tokens such as `O'Reilly`, `U.S.A.`,
//! `AT&T`, `you@example.com`, `www.example.com` and `3.14`. [`ClassicFilter`]
//! then strips possessive `'s` and the dots of acronyms, and
//! [`ClassicAnalyzer`] lowercases and drops English stop words.
//!
//! Lucene ships two differently-named-but-similarly-spelled filters: this
//! module's type-aware [`ClassicFilter`] (which only rewrites tokens typed
//! `<APOSTROPHE>` or `<ACRONYM>`) and `analysis.miscellaneous.ClassicFilter`
//! (re-exported as [`crate::analysis::ClassicFilter`]). Because Rust has one
//! flat namespace, reach this one through its module path,
//! `analysis::classic::ClassicFilter`.

use crate::analysis::tokenizer::{Token, Tokenizer};
use crate::analysis::{Analyzer, LowerCaseFilter, StopFilter, TokenFilter};

/// A run of letters, Thai or digits, Lucene's `ALPHANUM` type.
pub const ALPHANUM: usize = 0;
/// An internal apostrophe such as `O'Reilly`, Lucene's `APOSTROPHE` type.
pub const APOSTROPHE: usize = 1;
/// A dotted acronym such as `U.S.A.`, Lucene's `ACRONYM` type.
pub const ACRONYM: usize = 2;
/// A company name such as `AT&T`, Lucene's `COMPANY` type.
pub const COMPANY: usize = 3;
/// An email address, Lucene's `EMAIL` type.
pub const EMAIL: usize = 4;
/// A hostname, Lucene's `HOST` type.
pub const HOST: usize = 5;
/// A number, serial or IP address, Lucene's `NUM` type.
pub const NUM: usize = 6;
/// A single Chinese or Japanese character, Lucene's `CJ` type.
pub const CJ: usize = 7;
/// A dotted alphanumeric run such as `1.2.3.`, Lucene's `ACRONYM_DEP` type.
pub const ACRONYM_DEP: usize = 8;

/// The type strings a [`ClassicTokenizer`] assigns, Lucene's `TOKEN_TYPES`.
pub const TOKEN_TYPES: [&str; 9] = [
    "<ALPHANUM>",
    "<APOSTROPHE>",
    "<ACRONYM>",
    "<COMPANY>",
    "<EMAIL>",
    "<HOST>",
    "<NUM>",
    "<CJ>",
    "<ACRONYM_DEP>",
];

/// The default maximum token length, Lucene's
/// `StandardAnalyzer.DEFAULT_MAX_TOKEN_LENGTH`.
pub const DEFAULT_MAX_TOKEN_LENGTH: usize = 255;

/// Whether `ch` is a Chinese or Japanese character, Lucene's `CJ`.
fn is_cj(ch: char) -> bool {
    matches!(ch as u32,
        0x3100..=0x312F
        | 0x3040..=0x309F
        | 0x30A0..=0x30FF
        | 0x31F0..=0x31FF
        | 0x3300..=0x337F
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF
        | 0xFF65..=0xFF9F)
}

/// A Thai character, which Lucene's `ALPHANUM` admits so `ThaiAnalyzer` works.
fn is_thai(ch: char) -> bool {
    matches!(ch as u32, 0x0E00..=0x0E59)
}

/// Whether `ch` can appear in an `ALPHANUM` run.
fn is_alphanum(ch: char) -> bool {
    is_letter(ch) || is_thai(ch) || ch.is_numeric()
}

/// A letter: any alphabetic character that is not Chinese or Japanese,
/// Lucene's `LETTER = !(![:letter:]|{CJ})`.
fn is_letter(ch: char) -> bool {
    ch.is_alphabetic() && !is_cj(ch)
}

/// The punctuation that may separate number segments, Lucene's `P`.
fn is_p(ch: char) -> bool {
    matches!(ch, '_' | '-' | '/' | '.' | ',')
}

/// The token kinds a scanner may return, in Lucene's rule order.
const RULE_ORDER: [usize; 9] = [
    ALPHANUM,
    APOSTROPHE,
    ACRONYM,
    COMPANY,
    EMAIL,
    HOST,
    NUM,
    CJ,
    ACRONYM_DEP,
];

/// A greedy run of `pred` starting at `start`, returning its end index.
fn run(text: &[char], start: usize, pred: fn(char) -> bool) -> Option<usize> {
    let mut end = start;
    while end < text.len() && pred(text[end]) {
        end += 1;
    }
    if end == start { None } else { Some(end) }
}

/// The longest classic token starting at `start`, with its kind.
///
/// Mirrors JFlex's longest-match rule: the longest match wins and ties go to
/// the earlier rule in `ClassicTokenizerImpl.jflex`.
pub fn longest_match(text: &[char], start: usize) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for kind in RULE_ORDER {
        if let Some(end) = match_rule(kind, text, start)
            && best.is_none_or(|(_, best_end)| end > best_end)
        {
            best = Some((kind, end));
        }
    }
    best
}

/// The end index of `kind`'s longest match at `start`, if any.
fn match_rule(kind: usize, text: &[char], start: usize) -> Option<usize> {
    match kind {
        ALPHANUM => run(text, start, is_alphanum),
        APOSTROPHE => match_apostrophe(text, start),
        ACRONYM => match_acronym(text, start),
        COMPANY => match_company(text, start),
        EMAIL => match_email(text, start),
        HOST => match_host(text, start),
        NUM => match_num(text, start),
        CJ => (start < text.len() && is_cj(text[start])).then_some(start + 1),
        ACRONYM_DEP => match_acronym_dep(text, start),
        _ => None,
    }
}

/// `{ALPHA} ("'" {ALPHA})+`, for example `O'Reilly's`.
fn match_apostrophe(text: &[char], start: usize) -> Option<usize> {
    let first = run(text, start, is_letter)?;
    let mut end = first;
    while end < text.len() && text[end] == '\'' {
        match run(text, end + 1, is_letter) {
            Some(next) => end = next,
            None => break,
        }
    }
    (end > first).then_some(end)
}

/// `{LETTER} "." ({LETTER} ".")+`, for example `U.S.A.`.
fn match_acronym(text: &[char], start: usize) -> Option<usize> {
    if start + 1 >= text.len() || !is_letter(text[start]) || text[start + 1] != '.' {
        return None;
    }
    let mut end = start + 2;
    let mut units = 0;
    while end + 1 < text.len() && is_letter(text[end]) && text[end + 1] == '.' {
        end += 2;
        units += 1;
    }
    (units >= 1).then_some(end)
}

/// `{ALPHANUM} "." ({ALPHANUM} ".")+`, for example `1.2.3.`.
fn match_acronym_dep(text: &[char], start: usize) -> Option<usize> {
    let first = run(text, start, is_alphanum)?;
    if first >= text.len() || text[first] != '.' {
        return None;
    }
    let mut end = first + 1;
    let mut units = 0;
    loop {
        match run(text, end, is_alphanum) {
            Some(run_end) if run_end < text.len() && text[run_end] == '.' => {
                end = run_end + 1;
                units += 1;
            }
            _ => break,
        }
    }
    (units >= 1).then_some(end)
}

/// `{ALPHA} ("&"|"@") {ALPHA}`, for example `AT&T` or `Excite@Home`.
fn match_company(text: &[char], start: usize) -> Option<usize> {
    let first = run(text, start, is_letter)?;
    if first >= text.len() || !matches!(text[first], '&' | '@') {
        return None;
    }
    run(text, first + 1, is_letter)
}

/// `{ALPHANUM} (("."|"-"|"_") {ALPHANUM})* "@" {ALPHANUM} (("."|"-") {ALPHANUM})+`.
fn match_email(text: &[char], start: usize) -> Option<usize> {
    let mut end = run(text, start, is_alphanum)?;
    loop {
        if end < text.len() && matches!(text[end], '.' | '-' | '_') {
            match run(text, end + 1, is_alphanum) {
                Some(next) => end = next,
                None => break,
            }
        } else {
            break;
        }
    }
    if end >= text.len() || text[end] != '@' {
        return None;
    }
    let mut end = run(text, end + 1, is_alphanum)?;
    let mut units = 0;
    loop {
        if end < text.len() && matches!(text[end], '.' | '-') {
            match run(text, end + 1, is_alphanum) {
                Some(next) => {
                    end = next;
                    units += 1;
                }
                None => break,
            }
        } else {
            break;
        }
    }
    (units >= 1).then_some(end)
}

/// `{ALPHANUM} ("." {ALPHANUM})+`, for example `www.example.com`.
fn match_host(text: &[char], start: usize) -> Option<usize> {
    let mut end = run(text, start, is_alphanum)?;
    let mut units = 0;
    while end < text.len() && text[end] == '.' {
        match run(text, end + 1, is_alphanum) {
            Some(next) => {
                end = next;
                units += 1;
            }
            None => break,
        }
    }
    (units >= 1).then_some(end)
}

/// Whether a number segment holds at least one digit, Lucene's `HAS_DIGIT`.
fn has_digit(text: &[char], segment: (usize, usize)) -> bool {
    text[segment.0..segment.1].iter().any(|ch| ch.is_numeric())
}

/// How many leading segments keep the `HAS_DIGIT` positions satisfied.
///
/// With `even_needs_digit` the even segments must hold a digit and the odd
/// ones are unrestricted; otherwise the roles are swapped.
fn num_prefix(text: &[char], segments: &[(usize, usize)], even_needs_digit: bool) -> usize {
    let mut len = 0;
    for (index, segment) in segments.iter().enumerate() {
        let needs_digit = (index % 2 == 0) == even_needs_digit;
        if needs_digit && !has_digit(text, *segment) {
            break;
        }
        len += 1;
    }
    len
}

/// Lucene's `NUM`: two or more `P`-separated segments whose digit positions
/// alternate, for example `3.14`, `1-800-555-1212` or `192.168.0.1`.
fn match_num(text: &[char], start: usize) -> Option<usize> {
    let first = run(text, start, is_alphanum)?;
    let mut segments = vec![(start, first)];
    let mut end = first;
    while end < text.len() && is_p(text[end]) {
        match run(text, end + 1, is_alphanum) {
            Some(next) => {
                segments.push((end + 1, next));
                end = next;
            }
            None => break,
        }
    }
    let prefix = num_prefix(text, &segments, true).max(num_prefix(text, &segments, false));
    (prefix >= 2).then(|| segments[prefix - 1].1)
}

/// Lucene's `ClassicTokenizer`: a grammar-based tokenizer recognizing
/// acronyms, company names, email addresses, hostnames and numbers.
#[derive(Clone, Copy, Debug)]
pub struct ClassicTokenizer {
    max_token_length: usize,
}

impl Default for ClassicTokenizer {
    fn default() -> Self {
        ClassicTokenizer {
            max_token_length: DEFAULT_MAX_TOKEN_LENGTH,
        }
    }
}

impl ClassicTokenizer {
    /// Creates a tokenizer with the default maximum token length of `255`.
    pub fn new() -> Self {
        ClassicTokenizer::default()
    }

    /// Creates a tokenizer that skips tokens longer than `max_token_length`.
    ///
    /// # Panics
    ///
    /// Panics if `max_token_length` is zero.
    pub fn with_max_token_length(max_token_length: usize) -> Self {
        assert!(
            max_token_length > 0,
            "max token length must be greater than zero"
        );
        ClassicTokenizer { max_token_length }
    }

    /// The maximum token length, Lucene's `getMaxTokenLength`.
    pub fn max_token_length(&self) -> usize {
        self.max_token_length
    }
}

impl Tokenizer for ClassicTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return Vec::new();
        }

        // Character index to byte offset, so tokens carry UTF-8 offsets.
        let mut offsets = Vec::with_capacity(chars.len() + 1);
        let mut offset = 0usize;
        for ch in &chars {
            offsets.push(offset);
            offset += ch.len_utf8();
        }
        offsets.push(offset);

        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut skipped = 0i32;
        let mut index = 0usize;
        while index < chars.len() {
            match longest_match(&chars, index) {
                Some((kind, end)) => {
                    if end - index <= self.max_token_length {
                        let mut term: String = chars[index..end].iter().collect();
                        let mut token_type = TOKEN_TYPES[kind];
                        if kind == ACRONYM_DEP {
                            token_type = TOKEN_TYPES[HOST];
                            term.pop(); // Drop the extra trailing dot.
                        }
                        // Skipped over-long terms still advance the position.
                        position += skipped;
                        skipped = 0;
                        let mut token = Token::new(term, position, offsets[index], offsets[end]);
                        token.token_type = token_type.to_string();
                        tokens.push(token);
                        position += 1;
                    } else {
                        skipped += 1;
                    }
                    index = end;
                }
                None => index += 1,
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// Strips possessive `'s` and the dots of acronyms, Lucene's `ClassicFilter`.
///
/// Tokens typed `<APOSTROPHE>` lose a trailing `'s`/`'S` and tokens typed
/// `<ACRONYM>` lose every `.`; all other tokens pass through untouched.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassicFilter;

impl ClassicFilter {
    /// Creates a classic filter.
    pub const fn new() -> Self {
        ClassicFilter
    }
}

impl TokenFilter for ClassicFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .map(|mut token| {
                if token.token_type == TOKEN_TYPES[APOSTROPHE] {
                    if let Some(stripped) = token
                        .term
                        .strip_suffix("'s")
                        .or_else(|| token.term.strip_suffix("'S"))
                    {
                        token.term = stripped.to_string();
                    }
                } else if token.token_type == TOKEN_TYPES[ACRONYM] {
                    token.term.retain(|ch| ch != '.');
                }
                token
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The default English analyzer built on [`ClassicTokenizer`].
///
/// Lucene's `ClassicAnalyzer`: `ClassicTokenizer` → [`ClassicFilter`] →
/// [`LowerCaseFilter`] → [`StopFilter`] with the English stop word set.
#[derive(Clone, Debug)]
pub struct ClassicAnalyzer {
    max_token_length: usize,
    stop: StopFilter,
}

impl Default for ClassicAnalyzer {
    fn default() -> Self {
        ClassicAnalyzer {
            max_token_length: DEFAULT_MAX_TOKEN_LENGTH,
            stop: StopFilter::english(),
        }
    }
}

impl ClassicAnalyzer {
    /// Creates an analyzer with the default English stop words.
    pub fn new() -> Self {
        ClassicAnalyzer::default()
    }

    /// Creates an analyzer removing `words` after lowercasing.
    pub fn with_stop_words<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        ClassicAnalyzer {
            max_token_length: DEFAULT_MAX_TOKEN_LENGTH,
            stop: StopFilter::new(words),
        }
    }

    /// Sets the maximum token length, ignoring over-long tokens.
    pub fn with_max_token_length(mut self, max_token_length: usize) -> Self {
        self.max_token_length = max_token_length.max(1);
        self
    }

    /// The maximum token length, Lucene's `getMaxTokenLength`.
    pub fn max_token_length(&self) -> usize {
        self.max_token_length
    }
}

impl Analyzer for ClassicAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = ClassicTokenizer::with_max_token_length(self.max_token_length).tokenize(text);
        let tokens = ClassicFilter.filter(tokens);
        let tokens = LowerCaseFilter.filter(tokens);
        self.stop.filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(text: &str) -> Vec<(String, &'static str)> {
        ClassicTokenizer::new()
            .tokenize(text)
            .into_iter()
            .map(|token| (token.term, type_of(&token.token_type)))
            .collect()
    }

    /// Maps a type string back to its index for compact assertions.
    fn type_of(token_type: &str) -> &'static str {
        TOKEN_TYPES
            .iter()
            .find(|candidate| **candidate == token_type)
            .copied()
            .expect("known token type")
    }

    #[test]
    fn recognizes_classic_token_kinds() {
        assert_eq!(types("hello"), [("hello".to_string(), "<ALPHANUM>")]);
        assert_eq!(
            types("O'Reilly's"),
            [("O'Reilly's".to_string(), "<APOSTROPHE>")]
        );
        assert_eq!(types("U.S.A."), [("U.S.A.".to_string(), "<ACRONYM>")]);
        assert_eq!(types("AT&T"), [("AT&T".to_string(), "<COMPANY>")]);
        assert_eq!(
            types("you@example.com"),
            [("you@example.com".to_string(), "<EMAIL>")]
        );
        assert_eq!(
            types("www.example.com"),
            [("www.example.com".to_string(), "<HOST>")]
        );
        assert_eq!(types("3.14"), [("3.14".to_string(), "<HOST>")]);
        assert_eq!(types("1.2.3"), [("1.2.3".to_string(), "<HOST>")]);
    }

    #[test]
    fn dotted_alphanumeric_runs_become_hosts_without_the_dot() {
        // `1.2.3.` matches ACRONYM_DEP, which reports as HOST minus the dot.
        let token = &ClassicTokenizer::new().tokenize("1.2.3. 4")[0];
        assert_eq!(token.term, "1.2.3");
        assert_eq!(token.token_type, "<HOST>");
        assert_eq!(token.start_offset, 0);
        assert_eq!(token.end_offset, 6);
    }

    #[test]
    fn positions_advance_and_offsets_are_byte_based() {
        let tokens = ClassicTokenizer::new().tokenize("héllo wörld");
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0].term, "héllo");
        assert_eq!(tokens[0].start_offset, 0);
        assert_eq!(tokens[0].end_offset, 6); // 'é' is two bytes.
        assert_eq!(tokens[1].position, 1);
        assert_eq!(tokens[1].start_offset, 7);
    }

    #[test]
    fn classic_filter_strips_possessives_and_acronym_dots() {
        let filter = ClassicFilter::new();
        let token = |term: &str, token_type: &str| Token {
            token_type: token_type.to_string(),
            ..Token::new(term.to_string(), 0, 0, term.len())
        };

        let tokens = filter.filter(vec![
            token("O'Reilly's", TOKEN_TYPES[APOSTROPHE]),
            token("U.S.A.", TOKEN_TYPES[ACRONYM]),
            token("plain", TOKEN_TYPES[ALPHANUM]),
        ]);
        assert_eq!(tokens[0].term, "O'Reilly");
        assert_eq!(tokens[1].term, "USA");
        assert_eq!(tokens[2].term, "plain");
    }

    #[test]
    fn analyzer_lowercases_and_drops_stop_words() {
        let analyzer = ClassicAnalyzer::new();
        let terms = analyzer.terms("field", "The U.S.A. is AT&T's home");
        assert_eq!(terms, ["usa", "at&t", "s", "home"]);

        let custom = ClassicAnalyzer::with_stop_words(["usa"]);
        assert_eq!(custom.terms("field", "The U.S.A."), ["the"]);
    }

    #[test]
    fn analyzer_matches_lucene_classic_cases() {
        let analyzer = ClassicAnalyzer::new();
        let cases: [(&str, &[&str]); 14] = [
            ("O'Reilly", &["o'reilly"]),
            ("you're", &["you're"]),
            ("she's", &["she"]),
            ("Jim's", &["jim"]),
            ("don't", &["don't"]),
            ("O'Reilly's", &["o'reilly"]),
            ("s-class", &["s", "class"]),
            ("a-class", &["class"]),
            ("AT&T", &["at&t"]),
            ("Excite@Home", &["excite@home"]),
            ("word_having_underscore", &["word", "having", "underscore"]),
            ("dogs,chase,cats", &["dogs", "chase", "cats"]),
            ("216.239.63.104", &["216.239.63.104"]),
            ("mid-20th", &["mid-20th"]),
        ];
        for (text, expected) in cases {
            assert_eq!(analyzer.terms("field", text), expected, "{text}");
        }
    }

    #[test]
    fn analyzer_matches_lucene_long_token_cases() {
        let analyzer = ClassicAnalyzer::new();
        let tokens = analyzer.analyze(
            "field",
            "978-0-94045043-1 78academyawards/rules/rule02.html",
        );
        assert_eq!(
            tokens
                .iter()
                .map(|token| (token.term.as_str(), token.token_type.as_str()))
                .collect::<Vec<_>>(),
            [
                ("978-0-94045043-1", "<NUM>"),
                ("78academyawards/rules/rule02.html", "<NUM>"),
            ]
        );

        // A path-like run where the number segments alternate with words.
        let tokens = analyzer.analyze(
            "field",
            "/money.cnn.com/magazines/fortune/fortune_archive/2007/03/19/8402357/index.htm \
             safari-0-sheikh-zayed-grand-mosque.jpg",
        );
        assert_eq!(
            tokens
                .iter()
                .map(|token| (token.term.as_str(), token.token_type.as_str()))
                .collect::<Vec<_>>(),
            [
                ("money.cnn.com", "<HOST>"),
                ("magazines", "<ALPHANUM>"),
                ("fortune", "<ALPHANUM>"),
                ("fortune", "<ALPHANUM>"),
                ("archive/2007/03/19/8402357", "<NUM>"),
                ("index.htm", "<HOST>"),
                ("safari-0-sheikh", "<NUM>"),
                ("zayed", "<ALPHANUM>"),
                ("grand", "<ALPHANUM>"),
                ("mosque.jpg", "<HOST>"),
            ]
        );
    }

    #[test]
    fn over_long_tokens_are_skipped_but_advance_positions() {
        // Lucene's `testMaxTermLength2`.
        let tokenizer = ClassicTokenizer::with_max_token_length(3);
        let tokens = tokenizer.tokenize("ab cd toolong xy z");
        assert_eq!(
            tokens
                .iter()
                .map(|token| (token.term.as_str(), token.position))
                .collect::<Vec<_>>(),
            [("ab", 0), ("cd", 1), ("xy", 3), ("z", 4)]
        );
    }

    #[test]
    fn max_token_length_must_be_positive() {
        let analyzer = ClassicAnalyzer::new().with_max_token_length(0);
        assert_eq!(analyzer.max_token_length(), 1);
        assert_eq!(ClassicTokenizer::new().max_token_length(), 255);
    }
}
