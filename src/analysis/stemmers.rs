//! Light stemmers for the language packages whose normalizers live in
//! [`super::normalization`].
//!
//! Lucene ships a small rule-based stemmer per language — `ar`, `fa`, `ckb`,
//! `hi`, `bn` — next to its normalizer. Each one only strips affixes; the tables
//! below are the Java ones, including the minimum-length guards that keep short
//! words intact.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Whether `chars` ends with the `suffix` string.
fn ends_with(chars: &[char], suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    chars.len() >= suffix.len() && chars[chars.len() - suffix.len()..] == suffix[..]
}

/// Whether `chars` starts with the `prefix` string.
fn starts_with(chars: &[char], prefix: &str) -> bool {
    let prefix: Vec<char> = prefix.chars().collect();
    chars.len() >= prefix.len() && chars[..prefix.len()] == prefix[..]
}

/// Lucene's `ArabicStemmer.startsWithCheckLength`: a one-character prefix needs
/// three characters after it, every other prefix needs two.
fn starts_with_check_length(chars: &[char], prefix: &str) -> bool {
    let count = prefix.chars().count();
    if count == 1 {
        if chars.len() < 4 {
            return false;
        }
    } else if chars.len() < count + 2 {
        return false;
    }
    starts_with(chars, prefix)
}

/// Lucene's `ArabicStemmer.endsWithCheckLength`: every suffix needs at least two
/// characters before it.
fn ends_with_check_length(chars: &[char], suffix: &str) -> bool {
    chars.len() >= suffix.chars().count() + 2 && ends_with(chars, suffix)
}

/// The Arabic article and conjunction prefixes.
const ARABIC_PREFIXES: [&str; 7] = [
    "\u{627}\u{644}",        // al-
    "\u{648}\u{627}\u{644}", // wal-
    "\u{628}\u{627}\u{644}", // bal-
    "\u{643}\u{627}\u{644}", // kal-
    "\u{641}\u{627}\u{644}", // fal-
    "\u{644}\u{644}",        // l-l
    "\u{648}",               // wa-
];

/// The Arabic pronoun and verb suffixes.
const ARABIC_SUFFIXES: [&str; 10] = [
    "\u{647}\u{627}", // -ha
    "\u{627}\u{646}", // -an
    "\u{627}\u{62a}", // -at
    "\u{648}\u{646}", // -wn
    "\u{64a}\u{646}", // -yn
    "\u{64a}\u{647}", // -yh
    "\u{64a}\u{629}", // -ya
    "\u{647}",        // -h
    "\u{629}",        // -a
    "\u{64a}",        // -y
];

/// Strips the Arabic article and pronoun affixes, Lucene's `ArabicStemmer`.
///
/// Only the first matching prefix is removed, but every matching suffix is, in
/// table order.
pub struct ArabicStemmer;

impl ArabicStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        if let Some(prefix) = ARABIC_PREFIXES
            .iter()
            .find(|prefix| starts_with_check_length(chars, prefix))
        {
            chars.drain(..prefix.chars().count());
        }
        for suffix in ARABIC_SUFFIXES {
            if ends_with_check_length(chars, suffix) {
                chars.truncate(chars.len() - suffix.chars().count());
            }
        }
    }

    /// Stems `term`.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        ArabicStemmer::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Stems every token with [`ArabicStemmer`], Lucene's `ArabicStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArabicStemFilter;

impl ArabicStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        ArabicStemFilter
    }
}

impl TokenFilter for ArabicStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = ArabicStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The Persian plural, comparative and possessive suffixes.
const PERSIAN_SUFFIXES: [&str; 8] = [
    "\u{627}\u{62a}",               // -at
    "\u{627}\u{646}",               // -an
    "\u{62a}\u{631}\u{64a}\u{646}", // -taryn
    "\u{62a}\u{631}",               // -tar
    "\u{64a}\u{64a}",               // -yy
    "\u{64a}",                      // -y
    "\u{647}\u{627}",               // -ha
    "\u{200c}",                     // a zero-width non-joiner
];

/// Strips the Persian suffixes, Lucene's `PersianStemmer`.
///
/// Every matching suffix is removed in table order, and each one needs at least
/// two characters before it.
pub struct PersianStemmer;

impl PersianStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        for suffix in PERSIAN_SUFFIXES {
            if ends_with_check_length(chars, suffix) {
                chars.truncate(chars.len() - suffix.chars().count());
            }
        }
    }

    /// Stems `term`.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        PersianStemmer::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Stems every token with [`PersianStemmer`], Lucene's `PersianStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PersianStemFilter;

impl PersianStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        PersianStemFilter
    }
}

impl TokenFilter for PersianStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = PersianStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Strips the Sorani (Central Kurdish) enclitics, Lucene's `SoraniStemmer`.
///
/// A first pass may shorten the word for a postposition, then one of the
/// indefinite, definite or demonstrative endings is removed.
pub struct SoraniStemmer;

impl SoraniStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let mut len = chars.len();
        if len > 5 && ends_with(&chars[..len], "\u{62f}\u{627}") {
            len -= 2;
        } else if len > 4 && ends_with(&chars[..len], "\u{646}\u{627}") {
            len -= 1;
        } else if len > 6 && ends_with(&chars[..len], "\u{6d5}\u{648}\u{6d5}") {
            len -= 3;
        }

        if len > 6
            && (ends_with(&chars[..len], "\u{645}\u{627}\u{646}")
                || ends_with(&chars[..len], "\u{6cc}\u{627}\u{646}")
                || ends_with(&chars[..len], "\u{62a}\u{627}\u{646}"))
        {
            len -= 3;
        }

        let stem = if len > 6 && ends_with(&chars[..len], "\u{6ce}\u{6a9}\u{6cc}") {
            len - 3
        } else if len > 7 && ends_with(&chars[..len], "\u{6cc}\u{6d5}\u{6a9}\u{6cc}") {
            len - 4
        } else if len > 5 && ends_with(&chars[..len], "\u{6ce}\u{6a9}") {
            len - 2
        } else if len > 6
            && (ends_with(&chars[..len], "\u{6cc}\u{6d5}\u{6a9}")
                || ends_with(&chars[..len], "\u{6d5}\u{6a9}\u{6d5}"))
        {
            len - 3
        } else if len > 5 && ends_with(&chars[..len], "\u{6a9}\u{6d5}") {
            len - 2
        } else if len > 7 && ends_with(&chars[..len], "\u{6d5}\u{6a9}\u{627}\u{646}") {
            len - 4
        } else if len > 6 && ends_with(&chars[..len], "\u{6a9}\u{627}\u{646}") {
            len - 3
        } else if len > 7 && ends_with(&chars[..len], "\u{6cc}\u{627}\u{646}\u{6cc}") {
            len - 4
        } else if len > 6
            && (ends_with(&chars[..len], "\u{627}\u{646}\u{6cc}")
                || ends_with(&chars[..len], "\u{6cc}\u{627}\u{646}"))
        {
            len - 3
        } else if len > 5 && ends_with(&chars[..len], "\u{627}\u{646}") {
            len - 2
        } else if len > 7 && ends_with(&chars[..len], "\u{6cc}\u{627}\u{646}\u{6d5}") {
            len - 4
        } else if len > 6 && ends_with(&chars[..len], "\u{627}\u{646}\u{6d5}") {
            len - 3
        } else if len > 5
            && (ends_with(&chars[..len], "\u{627}\u{6cc}\u{6d5}")
                || ends_with(&chars[..len], "\u{6d5}\u{6cc}\u{6d5}"))
        {
            len - 2
        } else if len > 4
            && (ends_with(&chars[..len], "\u{6d5}") || ends_with(&chars[..len], "\u{6cc}"))
        {
            len - 1
        } else {
            len
        };
        chars.truncate(stem);
    }

    /// Stems `term`.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        SoraniStemmer::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Stems every token with [`SoraniStemmer`], Lucene's `SoraniStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SoraniStemFilter;

impl SoraniStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        SoraniStemFilter
    }
}

impl TokenFilter for SoraniStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = SoraniStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Strips the Hindi (Devanagari) inflectional suffixes, Lucene's
/// `HindiStemmer`.
///
/// The endings are grouped by length; the first group whose endings match
/// decides how much to remove, so a long verb ending wins over a short noun one.
pub struct HindiStemmer;

impl HindiStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let len = chars.len();
        let stem = if len > 6
            && ["ाएंगी", "ाएंगे", "ाऊंगी", "ाऊंगा", "ाइयाँ", "ाइयों", "ाइयां"]
                .iter()
                .any(|suffix| ends_with(chars, suffix))
        {
            len - 5
        } else if len > 5
            && [
                "ाएगी",
                "ाएगा",
                "ाओगी",
                "ाओगे",
                "एंगी",
                "ेंगी",
                "एंगे",
                "ेंगे",
                "ूंगी",
                "ूंगा",
                "ातीं",
                "नाओं",
                "नाएं",
                "ताओं",
                "ताएं",
                "ियाँ",
                "ियों",
                "ियां",
            ]
            .iter()
            .any(|suffix| ends_with(chars, suffix))
        {
            len - 4
        } else if len > 4
            && [
                "ाकर",
                "ाइए",
                "ाईं",
                "ाया",
                "ेगी",
                "ेगा",
                "ोगी",
                "ोगे",
                "ाने",
                "ाना",
                "ाते",
                "ाती",
                "ाता",
                "तीं",
                "ाओं",
                "ाएं",
                "ुओं",
                "ुएं",
                "ुआं",
            ]
            .iter()
            .any(|suffix| ends_with(chars, suffix))
        {
            len - 3
        } else if len > 3
            && [
                "कर", "ाओ", "िए", "ाई", "ाए", "ने", "नी", "ना", "ते", "ीं", "ती", "ता", "ाँ", "ां", "ों",
                "ें",
            ]
            .iter()
            .any(|suffix| ends_with(chars, suffix))
        {
            len - 2
        } else if len > 2
            && ["ो", "े", "ू", "ु", "ी", "ि", "ा"]
                .iter()
                .any(|suffix| ends_with(chars, suffix))
        {
            len - 1
        } else {
            len
        };
        chars.truncate(stem);
    }

    /// Stems `term`.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        HindiStemmer::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Stems every token with [`HindiStemmer`], Lucene's `HindiStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HindiStemFilter;

impl HindiStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        HindiStemFilter
    }
}

impl TokenFilter for HindiStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = HindiStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The Bengali verb and noun endings, longest group first.
const BENGALI_SUFFIXES: [&[&str]; 8] = [
    &[
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9bf}\u{9b2}\u{9be}\u{9ae}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9be}\u{9ae}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9c7}\u{9a8}",
        "\u{987}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9bf}\u{9b2}\u{9c7}\u{9a8}",
        "\u{987}\u{9df}\u{9be}\u{99b}\u{9bf}\u{9b2}\u{9c7}\u{9a8}",
    ],
    &[
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9bf}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9c7}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9bf}\u{9b2}\u{9be}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9bf}\u{9b2}\u{9c7}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9be}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9bf}\u{9b2}\u{9bf}",
        "\u{9df}\u{9c7}\u{9a6}\u{9c7}\u{9b0}\u{995}\u{9c7}",
    ],
    &[
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b8}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9bf}\u{9b8}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9c7}\u{9a8}",
        "\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9be}\u{9ae}",
        "\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9c7}\u{9a8}",
        "\u{9c7}\u{9a6}\u{9c7}\u{9b0}\u{995}\u{9c7}",
    ],
    &[
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9be}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9c7}",
        "\u{99b}\u{9bf}\u{9b2}\u{9be}\u{9ae}",
        "\u{99b}\u{9bf}\u{9b2}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9bf}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9be}",
        "\u{9bf}\u{9df}\u{9be}\u{99b}\u{9c7}",
        "\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9c7}",
        "\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9be}",
        "\u{9df}\u{9c7}\u{9a6}\u{9c7}\u{9b0}",
        "\u{9a6}\u{9c7}\u{9b0}\u{995}\u{9c7}",
    ],
    &[
        "\u{9bf}\u{9b2}\u{9be}\u{9ae}",
        "\u{9bf}\u{9b2}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9a4}\u{9be}\u{9ae}",
        "\u{9bf}\u{9a4}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9ac}\u{9c7}\u{9a8}",
        "\u{99b}\u{9bf}\u{9b2}\u{9bf}",
        "\u{99b}\u{9bf}\u{9b2}\u{9c7}",
        "\u{99b}\u{9bf}\u{9b2}\u{9be}",
        "\u{9a4}\u{9c7}\u{99b}\u{9c7}",
        "\u{9bf}\u{9a4}\u{9c7}\u{99b}",
        "\u{996}\u{9be}\u{9a8}\u{9be}",
        "\u{996}\u{9be}\u{9a8}\u{9bf}",
        "\u{997}\u{9c1}\u{9b2}\u{9cb}",
        "\u{997}\u{9c1}\u{9b2}\u{9bf}",
        "\u{9df}\u{9c7}\u{9b0}\u{9be}",
        "\u{9c7}\u{9a6}\u{9c7}\u{9b0}",
    ],
    &[
        "\u{9b2}\u{9be}\u{9ae}",
        "\u{9bf}\u{9b2}\u{9bf}",
        "\u{987}\u{9b2}\u{9bf}",
        "\u{9bf}\u{9b2}\u{9c7}",
        "\u{987}\u{9b2}\u{9c7}",
        "\u{9b2}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9b2}\u{9be}",
        "\u{987}\u{9b2}\u{9be}",
        "\u{9a4}\u{9be}\u{9ae}",
        "\u{9bf}\u{9a4}\u{9bf}",
        "\u{987}\u{9a4}\u{9bf}",
        "\u{9bf}\u{9a4}\u{9c7}",
        "\u{987}\u{9a4}\u{9c7}",
        "\u{9a4}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9a4}\u{9be}",
        "\u{9bf}\u{9ac}\u{9be}",
        "\u{987}\u{9ac}\u{9be}",
        "\u{9bf}\u{9ac}\u{9bf}",
        "\u{987}\u{9ac}\u{9bf}",
        "\u{9ac}\u{9c7}\u{9a8}",
        "\u{9bf}\u{9ac}\u{9c7}",
        "\u{987}\u{9ac}\u{9c7}",
        "\u{99b}\u{9c7}\u{9a8}",
        "\u{9df}\u{9cb}\u{9a8}",
        "\u{9df}\u{9c7}\u{9b0}",
        "\u{9c7}\u{9b0}\u{9be}",
        "\u{9a6}\u{9c7}\u{9b0}",
    ],
    &[
        "\u{9bf}\u{9b8}",
        "\u{9c7}\u{9a8}",
        "\u{9b2}\u{9bf}",
        "\u{9b2}\u{9c7}",
        "\u{9b2}\u{9be}",
        "\u{9a4}\u{9bf}",
        "\u{9a4}\u{9c7}",
        "\u{9a4}\u{9be}",
        "\u{9ac}\u{9bf}",
        "\u{9ac}\u{9c7}",
        "\u{9ac}\u{9be}",
        "\u{99b}\u{9bf}",
        "\u{99b}\u{9be}",
        "\u{99b}\u{9c7}",
        "\u{9c1}\u{9a8}",
        "\u{9c1}\u{995}",
        "\u{99f}\u{9be}",
        "\u{99f}\u{9bf}",
        "\u{9a8}\u{9bf}",
        "\u{9c7}\u{9b0}",
        "\u{9a4}\u{9c7}",
        "\u{9b0}\u{9be}",
        "\u{995}\u{9c7}",
    ],
    &[
        "\u{9bf}", "\u{9c0}", "\u{9be}", "\u{9cb}", "\u{9c7}", "\u{9ac}", "\u{9a4}",
    ],
];

/// Strips the Bengali inflectional suffixes, Lucene's `BengaliStemmer`.
///
/// The endings are grouped by length and the longest matching group decides how
/// much to remove; the shortest word a group applies to is one character more
/// than the group's index places it at.
pub struct BengaliStemmer;

impl BengaliStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let len = chars.len();
        let mut stem = len;
        for (index, suffixes) in BENGALI_SUFFIXES.iter().enumerate() {
            if len > 9 - index && suffixes.iter().any(|suffix| ends_with(chars, suffix)) {
                stem = len - (8 - index);
                break;
            }
        }
        chars.truncate(stem);
    }

    /// Stems `term`.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        BengaliStemmer::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Stems every token with [`BengaliStemmer`], Lucene's `BengaliStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BengaliStemFilter;

impl BengaliStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        BengaliStemFilter
    }
}

impl TokenFilter for BengaliStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = BengaliStemmer::stem_str(&token.term);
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
    use crate::analysis::normalization::SoraniNormalizer;

    /// Stems every pair and asserts the expected output, Lucene's `check`.
    fn check_all(stem: fn(&str) -> String, cases: &[(&str, &str)]) {
        for (input, expected) in cases {
            assert_eq!(stem(input), *expected, "stemming {input:?}");
        }
    }

    fn token(term: &str) -> Token {
        Token {
            term: term.to_string(),
            ..Token::default()
        }
    }

    #[test]
    fn arabic_stemmer_matches_lucene() {
        check_all(
            ArabicStemmer::stem_str,
            &[
                (
                    "\u{627}\u{644}\u{62d}\u{633}\u{646}",
                    "\u{62d}\u{633}\u{646}",
                ),
                (
                    "\u{648}\u{627}\u{644}\u{62d}\u{633}\u{646}",
                    "\u{62d}\u{633}\u{646}",
                ),
                (
                    "\u{628}\u{627}\u{644}\u{62d}\u{633}\u{646}",
                    "\u{62d}\u{633}\u{646}",
                ),
                (
                    "\u{643}\u{627}\u{644}\u{62d}\u{633}\u{646}",
                    "\u{62d}\u{633}\u{646}",
                ),
                (
                    "\u{641}\u{627}\u{644}\u{62d}\u{633}\u{646}",
                    "\u{62d}\u{633}\u{646}",
                ),
                (
                    "\u{644}\u{644}\u{627}\u{62e}\u{631}",
                    "\u{627}\u{62e}\u{631}",
                ),
                ("\u{648}\u{62d}\u{633}\u{646}", "\u{62d}\u{633}\u{646}"),
                (
                    "\u{632}\u{648}\u{62c}\u{647}\u{627}",
                    "\u{632}\u{648}\u{62c}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{627}\u{646}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{627}\u{62a}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{648}\u{646}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{64a}\u{646}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{64a}\u{647}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{64a}\u{629}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{647}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{629}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{64a}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{648}\u{633}\u{627}\u{647}\u{62f}\u{648}\u{646}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                (
                    "\u{633}\u{627}\u{647}\u{62f}\u{647}\u{627}\u{62a}",
                    "\u{633}\u{627}\u{647}\u{62f}",
                ),
                // A three-character word keeps its article, and non-Arabic text
                // is left alone.
                ("\u{627}\u{644}\u{648}", "\u{627}\u{644}\u{648}"),
                ("English", "English"),
                ("", ""),
            ],
        );

        let filter = ArabicStemFilter::new();
        assert_eq!(
            filter.filter(vec![token("\u{632}\u{648}\u{62c}\u{647}\u{627}")])[0].term,
            "\u{632}\u{648}\u{62c}"
        );
        let clone = filter.clone_box();
        assert_eq!(
            clone.filter(vec![token("\u{633}\u{627}\u{647}\u{62f}\u{64a}")])[0].term,
            "\u{633}\u{627}\u{647}\u{62f}"
        );
    }

    #[test]
    fn persian_stemmer_matches_lucene() {
        check_all(
            PersianStemmer::stem_str,
            &[
                (
                    "\u{62f}\u{648}\u{633}\u{62a}\u{627}\u{646}",
                    "\u{62f}\u{648}\u{633}\u{62a}",
                ),
                (
                    "\u{643}\u{62a}\u{627}\u{628}\u{647}\u{627}",
                    "\u{643}\u{62a}\u{627}\u{628}",
                ),
                (
                    "\u{62c}\u{627}\u{645}\u{62f}\u{627}\u{62a}",
                    "\u{62c}\u{627}\u{645}\u{62f}",
                ),
                (
                    "\u{639}\u{644}\u{64a}\u{631}\u{636}\u{627}\u{64a}\u{64a}",
                    "\u{639}\u{644}\u{64a}\u{631}\u{636}\u{627}",
                ),
                (
                    "\u{634}\u{627}\u{62f}\u{645}\u{627}\u{646}\u{64a}",
                    "\u{634}\u{627}\u{62f}\u{645}\u{627}\u{646}",
                ),
                (
                    "\u{628}\u{627}\u{62d}\u{627}\u{644}\u{62a}\u{631}",
                    "\u{628}\u{627}\u{62d}\u{627}\u{644}",
                ),
                (
                    "\u{62e}\u{648}\u{628}\u{62a}\u{631}\u{64a}\u{646}",
                    "\u{62e}\u{648}\u{628}",
                ),
                // "kabab" is too short to lose anything.
                (
                    "\u{643}\u{628}\u{627}\u{628}",
                    "\u{643}\u{628}\u{627}\u{628}",
                ),
                ("english", "english"),
                ("", ""),
            ],
        );

        let filter = PersianStemFilter::new();
        assert_eq!(
            filter.filter(vec![token("\u{62f}\u{648}\u{633}\u{62a}\u{627}\u{646}")])[0].term,
            "\u{62f}\u{648}\u{633}\u{62a}"
        );
        let clone = filter.clone_box();
        assert_eq!(
            clone.filter(vec![token("\u{643}\u{62a}\u{627}\u{628}\u{647}\u{627}")])[0].term,
            "\u{643}\u{62a}\u{627}\u{628}"
        );
    }

    #[test]
    fn sorani_stemmer_matches_lucene() {
        // Lucene tests this through `SoraniAnalyzer`, so normalize first.
        let stem = |input: &str| SoraniStemmer::stem_str(&SoraniNormalizer::normalize_str(input));
        check_all(
            stem,
            &[
                // Indefinite singular.
                (
                    "\u{67e}\u{6cc}\u{627}\u{648}\u{6ce}\u{6a9}",
                    "\u{67e}\u{6cc}\u{627}\u{648}",
                ),
                (
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}\u{6cc}\u{6d5}\u{6a9}",
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}",
                ),
                // Definite singular.
                (
                    "\u{67e}\u{6cc}\u{627}\u{648}\u{6d5}\u{643}\u{6d5}",
                    "\u{67e}\u{6cc}\u{627}\u{648}",
                ),
                (
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}\u{643}\u{6d5}",
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}",
                ),
                // Demonstrative singular.
                (
                    "\u{6a9}\u{62a}\u{627}\u{648}\u{6cc}\u{6d5}",
                    "\u{6a9}\u{62a}\u{627}\u{648}\u{6cc}",
                ),
                (
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}\u{6cc}\u{6d5}",
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}",
                ),
                // Indefinite plural.
                (
                    "\u{67e}\u{6cc}\u{627}\u{648}\u{627}\u{646}",
                    "\u{67e}\u{6cc}\u{627}\u{648}",
                ),
                (
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}\u{6cc}\u{627}\u{646}",
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}",
                ),
                // Definite plural.
                (
                    "\u{67e}\u{6cc}\u{627}\u{648}\u{6d5}\u{6a9}\u{627}\u{646}",
                    "\u{67e}\u{6cc}\u{627}\u{648}",
                ),
                (
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}\u{6a9}\u{627}\u{646}",
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}",
                ),
                // Demonstrative plural.
                (
                    "\u{67e}\u{6cc}\u{627}\u{648}\u{627}\u{646}\u{6d5}",
                    "\u{67e}\u{6cc}\u{627}\u{648}",
                ),
                (
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}\u{6cc}\u{627}\u{646}\u{6d5}",
                    "\u{62f}\u{6d5}\u{631}\u{6af}\u{627}",
                ),
                // Ezafe.
                (
                    "\u{647}\u{6c6}\u{62a}\u{6cc}\u{644}\u{6cc}",
                    "\u{647}\u{6c6}\u{62a}\u{6cc}\u{644}",
                ),
                (
                    "\u{647}\u{6c6}\u{62a}\u{6cc}\u{644}\u{6ce}\u{6a9}\u{6cc}",
                    "\u{647}\u{6c6}\u{62a}\u{6cc}\u{644}",
                ),
                (
                    "\u{647}\u{6c6}\u{62a}\u{6cc}\u{644}\u{627}\u{646}\u{6cc}",
                    "\u{647}\u{6c6}\u{62a}\u{6cc}\u{644}",
                ),
                // Postpositions.
                (
                    "\u{62f}\u{648}\u{648}\u{631}\u{6d5}\u{648}\u{6d5}",
                    "\u{62f}\u{648}\u{648}\u{631}",
                ),
                (
                    "\u{646}\u{6cc}\u{648}\u{6d5}\u{634}\u{6d5}\u{648}\u{62f}\u{627}",
                    "\u{646}\u{6cc}\u{648}\u{6d5}\u{634}\u{6d5}\u{648}",
                ),
                (
                    "\u{633}\u{6c6}\u{631}\u{627}\u{646}\u{627}",
                    "\u{633}\u{6c6}\u{631}\u{627}\u{646}",
                ),
                // Possessive suffixes.
                (
                    "\u{67e}\u{627}\u{631}\u{6d5}\u{645}\u{627}\u{646}",
                    "\u{67e}\u{627}\u{631}\u{6d5}",
                ),
                (
                    "\u{67e}\u{627}\u{631}\u{6d5}\u{62a}\u{627}\u{646}",
                    "\u{67e}\u{627}\u{631}\u{6d5}",
                ),
                (
                    "\u{67e}\u{627}\u{631}\u{6d5}\u{6cc}\u{627}\u{646}",
                    "\u{67e}\u{627}\u{631}\u{6d5}",
                ),
                ("", ""),
            ],
        );

        let filter = SoraniStemFilter::new();
        assert_eq!(
            filter.filter(vec![token("\u{67e}\u{6cc}\u{627}\u{648}\u{6ce}\u{6a9}")])[0].term,
            "\u{67e}\u{6cc}\u{627}\u{648}"
        );
        let clone = filter.clone_box();
        assert_eq!(
            clone.filter(vec![token("\u{633}\u{6c6}\u{631}\u{627}\u{646}\u{627}")])[0].term,
            "\u{633}\u{6c6}\u{631}\u{627}\u{646}"
        );
    }

    #[test]
    fn hindi_stemmer_matches_lucene() {
        check_all(
            HindiStemmer::stem_str,
            &[
                // Masculine nouns.
                ("\u{932}\u{921}\u{915}\u{93e}", "\u{932}\u{921}\u{915}"),
                ("\u{932}\u{921}\u{915}\u{947}", "\u{932}\u{921}\u{915}"),
                (
                    "\u{932}\u{921}\u{915}\u{94b}\u{902}",
                    "\u{932}\u{921}\u{915}",
                ),
                ("\u{917}\u{941}\u{930}\u{941}", "\u{917}\u{941}\u{930}"),
                (
                    "\u{917}\u{941}\u{930}\u{941}\u{913}\u{902}",
                    "\u{917}\u{941}\u{930}",
                ),
                (
                    "\u{926}\u{94b}\u{938}\u{94d}\u{924}",
                    "\u{926}\u{94b}\u{938}\u{94d}\u{924}",
                ),
                (
                    "\u{926}\u{94b}\u{938}\u{94d}\u{924}\u{94b}\u{902}",
                    "\u{926}\u{94b}\u{938}\u{94d}\u{924}",
                ),
                // Feminine nouns.
                ("\u{932}\u{921}\u{915}\u{940}", "\u{932}\u{921}\u{915}"),
                (
                    "\u{932}\u{921}\u{915}\u{93f}\u{92f}\u{94b}\u{902}",
                    "\u{932}\u{921}\u{915}",
                ),
                (
                    "\u{915}\u{93f}\u{924}\u{93e}\u{92c}",
                    "\u{915}\u{93f}\u{924}\u{93e}\u{92c}",
                ),
                (
                    "\u{915}\u{93f}\u{924}\u{93e}\u{92c}\u{947}\u{902}",
                    "\u{915}\u{93f}\u{924}\u{93e}\u{92c}",
                ),
                (
                    "\u{915}\u{93f}\u{924}\u{93e}\u{92c}\u{94b}\u{902}",
                    "\u{915}\u{93f}\u{924}\u{93e}\u{92c}",
                ),
                (
                    "\u{906}\u{927}\u{94d}\u{92f}\u{93e}\u{92a}\u{940}\u{915}\u{93e}",
                    "\u{906}\u{927}\u{94d}\u{92f}\u{93e}\u{92a}\u{940}\u{915}",
                ),
                (
                    "\u{906}\u{927}\u{94d}\u{92f}\u{93e}\u{92a}\u{940}\u{915}\u{93e}\u{90f}\u{902}",
                    "\u{906}\u{927}\u{94d}\u{92f}\u{93e}\u{92a}\u{940}\u{915}",
                ),
                (
                    "\u{906}\u{927}\u{94d}\u{92f}\u{93e}\u{92a}\u{940}\u{915}\u{93e}\u{913}\u{902}",
                    "\u{906}\u{927}\u{94d}\u{92f}\u{93e}\u{92a}\u{940}\u{915}",
                ),
                // Verbs.
                ("\u{916}\u{93e}\u{928}\u{93e}", "\u{916}\u{93e}"),
                ("\u{916}\u{93e}\u{924}\u{93e}", "\u{916}\u{93e}"),
                ("\u{916}\u{93e}\u{924}\u{940}", "\u{916}\u{93e}"),
                ("\u{916}\u{93e}", "\u{916}\u{93e}"),
                // Exceptions.
                (
                    "\u{915}\u{920}\u{93f}\u{928}\u{93e}\u{907}\u{92f}\u{93e}\u{902}",
                    "\u{915}\u{920}\u{93f}\u{928}",
                ),
                (
                    "\u{915}\u{920}\u{93f}\u{928}",
                    "\u{915}\u{920}\u{93f}\u{928}",
                ),
                ("", ""),
            ],
        );

        let filter = HindiStemFilter::new();
        assert_eq!(
            filter.filter(vec![token("\u{916}\u{93e}\u{928}\u{93e}")])[0].term,
            "\u{916}\u{93e}"
        );
        let clone = filter.clone_box();
        assert_eq!(
            clone.filter(vec![token("\u{932}\u{921}\u{915}\u{940}")])[0].term,
            "\u{932}\u{921}\u{915}"
        );
    }

    #[test]
    fn bengali_stemmer_matches_lucene() {
        check_all(
            BengaliStemmer::stem_str,
            &[
                // Shadhu-form verbs.
                (
                    "\u{995}\u{9b0}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9be}\u{9ae}",
                    "\u{995}\u{9b0}",
                ),
                (
                    "\u{995}\u{9b0}\u{9bf}\u{9a4}\u{9c7}\u{99b}\u{9bf}\u{9b2}\u{9c7}",
                    "\u{995}\u{9b0}",
                ),
                (
                    "\u{996}\u{9be}\u{987}\u{9a4}\u{9be}\u{9ae}",
                    "\u{996}\u{9be}\u{987}",
                ),
                ("\u{9af}\u{9be}\u{987}\u{9ac}\u{9c7}", "\u{9af}\u{9be}"),
                // Cholito-form verbs.
                (
                    "\u{995}\u{9b0}\u{99b}\u{9bf}\u{9b2}\u{9be}\u{9ae}",
                    "\u{995}\u{9b0}",
                ),
                (
                    "\u{995}\u{9b0}\u{99b}\u{9bf}\u{9b2}\u{9c7}",
                    "\u{995}\u{9b0}",
                ),
                ("\u{995}\u{9b0}\u{9a4}\u{9be}\u{9ae}", "\u{995}\u{9b0}"),
                ("\u{9af}\u{9be}\u{9ac}", "\u{9af}\u{9be}"),
                ("\u{9af}\u{9be}\u{9ac}\u{9c7}", "\u{9af}\u{9be}"),
                ("\u{995}\u{9b0}\u{9bf}", "\u{995}\u{9b0}"),
                ("\u{995}\u{9b0}\u{9cb}", "\u{995}\u{9b0}"),
                // Nouns.
                (
                    "\u{9ae}\u{9c7}\u{9df}\u{9c7}\u{9b0}\u{9be}",
                    "\u{9ae}\u{9c7}",
                ),
                (
                    "\u{9ae}\u{9c7}\u{9df}\u{9c7}\u{9a6}\u{9c7}\u{9b0}\u{995}\u{9c7}",
                    "\u{9ae}\u{9c7}",
                ),
                (
                    "\u{9ae}\u{9c7}\u{9df}\u{9c7}\u{9a6}\u{9c7}\u{9b0}",
                    "\u{9ae}\u{9c7}",
                ),
                ("\u{98f}\u{995}\u{99f}\u{9bf}", "\u{98f}\u{995}"),
                (
                    "\u{9ae}\u{9be}\u{9a8}\u{9c1}\u{9b7}\u{997}\u{9c1}\u{9b2}\u{9bf}",
                    "\u{9ae}\u{9be}\u{9a8}\u{9c1}\u{9b7}",
                ),
                ("", ""),
            ],
        );

        let filter = BengaliStemFilter::new();
        assert_eq!(
            filter.filter(vec![token("\u{98f}\u{995}\u{99f}\u{9bf}")])[0].term,
            "\u{98f}\u{995}"
        );
        let clone = filter.clone_box();
        assert_eq!(
            clone.filter(vec![token("\u{9af}\u{9be}\u{9ac}")])[0].term,
            "\u{9af}\u{9be}"
        );
    }
}
