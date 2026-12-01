//! Composition normalization for the Indian scripts, Lucene's
//! `org.apache.lucene.analysis.in.IndicNormalizer`.
//!
//! Several South Asian vowel signs and consonants have a canonical composition
//! that is not covered by Unicode normalization: a consonant or vowel sign
//! followed by one or two combining signs composes into a single code point.
//! This port follows Unicode 5.2, chapter 6 (South Asian Scripts I) and the
//! graphical decompositions from http://ldc.upenn.edu/myl/IndianScriptsUnicode.html.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// The zero-width joiner, which appears as the third character of some
/// compositions.
const ZWJ: char = '\u{200D}';

/// Bit flags identifying the script a decomposition applies to.
const DEVANAGARI: i32 = 1;
const BENGALI: i32 = 2;
const GURMUKHI: i32 = 4;
const GUJARATI: i32 = 8;
const ORIYA: i32 = 16;
const TAMIL: i32 = 32;
const TELUGU: i32 = 64;
const KANNADA: i32 = 128;
const MALAYALAM: i32 = 256;

/// A script's flag and the base of its code page.
#[derive(Clone, Copy)]
struct ScriptData {
    flag: i32,
    base: i32,
}

/// The nine scripts, indexed by the value [`block_of`] returns.
const SCRIPTS: [ScriptData; 9] = [
    ScriptData {
        flag: DEVANAGARI,
        base: 0x0900,
    },
    ScriptData {
        flag: BENGALI,
        base: 0x0980,
    },
    ScriptData {
        flag: GURMUKHI,
        base: 0x0A00,
    },
    ScriptData {
        flag: GUJARATI,
        base: 0x0A80,
    },
    ScriptData {
        flag: ORIYA,
        base: 0x0B00,
    },
    ScriptData {
        flag: TAMIL,
        base: 0x0B80,
    },
    ScriptData {
        flag: TELUGU,
        base: 0x0C00,
    },
    ScriptData {
        flag: KANNADA,
        base: 0x0C80,
    },
    ScriptData {
        flag: MALAYALAM,
        base: 0x0D00,
    },
];

/// The script index of `ch`, or `None` when it lies outside the nine Indic
/// blocks this port knows about.
///
/// Matches `Character.UnicodeBlock.of` for exactly those blocks, each spanning a
/// 128-code-point page.
fn block_of(ch: char) -> Option<usize> {
    let page = (ch as u32) >> 7;
    match page {
        0x12..=0x1A => Some((page - 0x12) as usize),
        _ => None,
    }
}

/// The decompositions, from Unicode 5.2 and the graphical decomposition tables.
///
/// Each row is `[ch1, ch2, ch3, result, flags]`: the first three are offsets into
/// the script's code page (`-1` means "absent", `0xFF` means a zero-width
/// joiner), `result` is the composed offset, and `flags` names the scripts the
/// row applies to.
const DECOMPOSITIONS: [[i32; 5]; 72] = [
    /* devanagari, gujarati vowel candra O */
    [0x05, 0x3E, 0x45, 0x11, DEVANAGARI | GUJARATI],
    /* devanagari short O */
    [0x05, 0x3E, 0x46, 0x12, DEVANAGARI],
    /* devanagari, gujarati letter O */
    [0x05, 0x3E, 0x47, 0x13, DEVANAGARI | GUJARATI],
    /* devanagari letter AI, gujarati letter AU */
    [0x05, 0x3E, 0x48, 0x14, DEVANAGARI | GUJARATI],
    /* devanagari, bengali, gurmukhi, gujarati, oriya AA */
    [
        0x05,
        0x3E,
        -1,
        0x06,
        DEVANAGARI | BENGALI | GURMUKHI | GUJARATI | ORIYA,
    ],
    /* devanagari letter candra A */
    [0x05, 0x45, -1, 0x72, DEVANAGARI],
    /* gujarati vowel candra E */
    [0x05, 0x45, -1, 0x0D, GUJARATI],
    /* devanagari letter short A */
    [0x05, 0x46, -1, 0x04, DEVANAGARI],
    /* gujarati letter E */
    [0x05, 0x47, -1, 0x0F, GUJARATI],
    /* gurmukhi, gujarati letter AI */
    [0x05, 0x48, -1, 0x10, GURMUKHI | GUJARATI],
    /* devanagari, gujarati vowel candra O */
    [0x05, 0x49, -1, 0x11, DEVANAGARI | GUJARATI],
    /* devanagari short O */
    [0x05, 0x4A, -1, 0x12, DEVANAGARI],
    /* devanagari, gujarati letter O */
    [0x05, 0x4B, -1, 0x13, DEVANAGARI | GUJARATI],
    /* devanagari letter AI, gurmukhi letter AU, gujarati letter AU */
    [0x05, 0x4C, -1, 0x14, DEVANAGARI | GURMUKHI | GUJARATI],
    /* devanagari, gujarati vowel candra O */
    [0x06, 0x45, -1, 0x11, DEVANAGARI | GUJARATI],
    /* devanagari short O */
    [0x06, 0x46, -1, 0x12, DEVANAGARI],
    /* devanagari, gujarati letter O */
    [0x06, 0x47, -1, 0x13, DEVANAGARI | GUJARATI],
    /* devanagari letter AI, gujarati letter AU */
    [0x06, 0x48, -1, 0x14, DEVANAGARI | GUJARATI],
    /* malayalam letter II */
    [0x07, 0x57, -1, 0x08, MALAYALAM],
    /* devanagari letter UU */
    [0x09, 0x41, -1, 0x0A, DEVANAGARI],
    /* tamil, malayalam letter UU (some styles) */
    [0x09, 0x57, -1, 0x0A, TAMIL | MALAYALAM],
    /* malayalam letter AI */
    [0x0E, 0x46, -1, 0x10, MALAYALAM],
    /* devanagari candra E */
    [0x0F, 0x45, -1, 0x0D, DEVANAGARI],
    /* devanagari short E */
    [0x0F, 0x46, -1, 0x0E, DEVANAGARI],
    /* devanagari AI */
    [0x0F, 0x47, -1, 0x10, DEVANAGARI],
    /* oriya AI */
    [0x0F, 0x57, -1, 0x10, ORIYA],
    /* malayalam letter OO */
    [0x12, 0x3E, -1, 0x13, MALAYALAM],
    /* telugu, kannada letter AU */
    [0x12, 0x4C, -1, 0x14, TELUGU | KANNADA],
    /* telugu letter OO */
    [0x12, 0x55, -1, 0x13, TELUGU],
    /* tamil, malayalam letter AU */
    [0x12, 0x57, -1, 0x14, TAMIL | MALAYALAM],
    /* oriya letter AU */
    [0x13, 0x57, -1, 0x14, ORIYA],
    /* devanagari qa */
    [0x15, 0x3C, -1, 0x58, DEVANAGARI],
    /* devanagari, gurmukhi khha */
    [0x16, 0x3C, -1, 0x59, DEVANAGARI | GURMUKHI],
    /* devanagari, gurmukhi ghha */
    [0x17, 0x3C, -1, 0x5A, DEVANAGARI | GURMUKHI],
    /* devanagari, gurmukhi za */
    [0x1C, 0x3C, -1, 0x5B, DEVANAGARI | GURMUKHI],
    /* devanagari dddha, bengali, oriya rra */
    [0x21, 0x3C, -1, 0x5C, DEVANAGARI | BENGALI | ORIYA],
    /* devanagari, bengali, oriya rha */
    [0x22, 0x3C, -1, 0x5D, DEVANAGARI | BENGALI | ORIYA],
    /* malayalam chillu nn */
    [0x23, 0x4D, 0xFF, 0x7A, MALAYALAM],
    /* bengali khanda ta */
    [0x24, 0x4D, 0xFF, 0x4E, BENGALI],
    /* devanagari nnna */
    [0x28, 0x3C, -1, 0x29, DEVANAGARI],
    /* malayalam chillu n */
    [0x28, 0x4D, 0xFF, 0x7B, MALAYALAM],
    /* devanagari, gurmukhi fa */
    [0x2B, 0x3C, -1, 0x5E, DEVANAGARI | GURMUKHI],
    /* devanagari, bengali yya */
    [0x2F, 0x3C, -1, 0x5F, DEVANAGARI | BENGALI],
    /* telugu letter vocalic R */
    [0x2C, 0x41, 0x41, 0x0B, TELUGU],
    /* devanagari rra */
    [0x30, 0x3C, -1, 0x31, DEVANAGARI],
    /* malayalam chillu rr */
    [0x30, 0x4D, 0xFF, 0x7C, MALAYALAM],
    /* malayalam chillu l */
    [0x32, 0x4D, 0xFF, 0x7D, MALAYALAM],
    /* devanagari llla */
    [0x33, 0x3C, -1, 0x34, DEVANAGARI],
    /* malayalam chillu ll */
    [0x33, 0x4D, 0xFF, 0x7E, MALAYALAM],
    /* telugu letter MA */
    [0x35, 0x41, -1, 0x2E, TELUGU],
    /* devanagari, gujarati vowel sign candra O */
    [0x3E, 0x45, -1, 0x49, DEVANAGARI | GUJARATI],
    /* devanagari vowel sign short O */
    [0x3E, 0x46, -1, 0x4A, DEVANAGARI],
    /* devanagari, gujarati vowel sign O */
    [0x3E, 0x47, -1, 0x4B, DEVANAGARI | GUJARATI],
    /* devanagari, gujarati vowel sign AU */
    [0x3E, 0x48, -1, 0x4C, DEVANAGARI | GUJARATI],
    /* kannada vowel sign II */
    [0x3F, 0x55, -1, 0x40, KANNADA],
    /* gurmukhi vowel sign UU (when stacking) */
    [0x41, 0x41, -1, 0x42, GURMUKHI],
    /* tamil, malayalam vowel sign O */
    [0x46, 0x3E, -1, 0x4A, TAMIL | MALAYALAM],
    /* kannada vowel sign OO */
    [0x46, 0x42, 0x55, 0x4B, KANNADA],
    /* kannada vowel sign O */
    [0x46, 0x42, -1, 0x4A, KANNADA],
    /* malayalam vowel sign AI (if reordered twice) */
    [0x46, 0x46, -1, 0x48, MALAYALAM],
    /* telugu, kannada vowel sign EE */
    [0x46, 0x55, -1, 0x47, TELUGU | KANNADA],
    /* telugu, kannada vowel sign AI */
    [0x46, 0x56, -1, 0x48, TELUGU | KANNADA],
    /* tamil, malayalam vowel sign AU */
    [0x46, 0x57, -1, 0x4C, TAMIL | MALAYALAM],
    /* bengali, oriya vowel sign O, tamil, malayalam vowel sign OO */
    [0x47, 0x3E, -1, 0x4B, BENGALI | ORIYA | TAMIL | MALAYALAM],
    /* bengali, oriya vowel sign AU */
    [0x47, 0x57, -1, 0x4C, BENGALI | ORIYA],
    /* kannada vowel sign OO */
    [0x4A, 0x55, -1, 0x4B, KANNADA],
    /* gurmukhi letter I */
    [0x72, 0x3F, -1, 0x07, GURMUKHI],
    /* gurmukhi letter II */
    [0x72, 0x40, -1, 0x08, GURMUKHI],
    /* gurmukhi letter EE */
    [0x72, 0x47, -1, 0x0F, GURMUKHI],
    /* gurmukhi letter U */
    [0x73, 0x41, -1, 0x09, GURMUKHI],
    /* gurmukhi letter UU */
    [0x73, 0x42, -1, 0x0A, GURMUKHI],
    /* gurmukhi letter OO */
    [0x73, 0x4B, -1, 0x13, GURMUKHI],
];

/// Composes the characters at `pos` in `text`, if a decomposition starts there.
///
/// Mirrors `IndicNormalizer.compose`: a two- or three-character composition is
/// replaced by its single code point and the trailing characters are removed.
fn compose(text: &mut Vec<char>, pos: usize, block: usize) {
    let script = SCRIPTS[block];
    if pos + 1 >= text.len() {
        /* need at least 2 chars! */
        return;
    }

    let ch1 = text[pos + 1] as i32 - script.base;
    if block_of(text[pos + 1]) != Some(block) {
        /* needs to be the same writing system */
        return;
    }

    let mut ch2 = -1;
    if pos + 2 < text.len() {
        if text[pos + 2] == ZWJ {
            ch2 = 0xFF;
        } else if block_of(text[pos + 2]) == Some(block) {
            ch2 = text[pos + 2] as i32 - script.base;
        }
        /* otherwise ch2 stays -1, still allowing a two-character match */
    }

    let ch0 = text[pos] as i32 - script.base;
    for row in &DECOMPOSITIONS {
        if row[0] == ch0
            && row[4] & script.flag != 0
            && row[1] == ch1
            && (row[2] < 0 || row[2] == ch2)
        {
            text[pos] = char::from_u32((script.base + row[3]) as u32)
                .expect("decomposition results are valid code points");
            text.remove(pos + 1);
            if row[2] >= 0 {
                text.remove(pos + 1);
            }
            return;
        }
    }
}

/// Normalizes the Unicode representation of text in Indian languages, Lucene's
/// `IndicNormalizer`.
pub struct IndicNormalizer;

impl IndicNormalizer {
    /// Normalizes `chars` in place.
    pub fn normalize(chars: &mut Vec<char>) {
        let mut index = 0;
        while index < chars.len() {
            if let Some(block) = block_of(chars[index]) {
                compose(chars, index, block);
            }
            index += 1;
        }
    }

    /// Normalizes `term`.
    pub fn normalize_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        IndicNormalizer::normalize(&mut chars);
        chars.into_iter().collect()
    }
}

/// Applies [`IndicNormalizer`] to every token, Lucene's
/// `IndicNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndicNormalizationFilter;

impl IndicNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        IndicNormalizationFilter
    }
}

impl TokenFilter for IndicNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = IndicNormalizer::normalize_str(&token.term);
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

    fn check_all(cases: &[(&str, &str)]) {
        for (input, expected) in cases {
            assert_eq!(
                IndicNormalizer::normalize_str(input),
                *expected,
                "normalizing {input:?}"
            );
        }
    }

    #[test]
    fn basics_match_lucene() {
        check_all(&[
            // A + aa + candra e composes to candra O.
            (
                "\u{0905}\u{093E}\u{0945}\u{0905}\u{093E}\u{0945}",
                "\u{0911}\u{0911}",
            ),
            (
                "\u{0905}\u{093E}\u{0946}\u{0905}\u{093E}\u{0946}",
                "\u{0912}\u{0912}",
            ),
            (
                "\u{0905}\u{093E}\u{0947}\u{0905}\u{093E}\u{0947}",
                "\u{0913}\u{0913}",
            ),
            (
                "\u{0905}\u{093E}\u{0948}\u{0905}\u{093E}\u{0948}",
                "\u{0914}\u{0914}",
            ),
            ("\u{0905}\u{093E}\u{0905}\u{093E}", "\u{0906}\u{0906}"),
            ("\u{0905}\u{093E}\u{0948}\u{0930}", "\u{0914}\u{0930}"),
            // Bengali khanda ta: ta + virama + ZWJ.
            ("\u{09A4}\u{09CD}\u{200D}", "\u{09CE}"),
            // A lone sign with nothing to compose stays put.
            ("\u{093E}", "\u{093E}"),
            ("", ""),
        ]);
    }

    #[test]
    fn filter_rewrites_every_token() {
        let filter = IndicNormalizationFilter::new();
        let tokens = vec![
            Token {
                term: "\u{0905}\u{093E}".to_string(),
                ..Token::default()
            },
            Token {
                term: "plain".to_string(),
                ..Token::default()
            },
        ];
        let out = filter.filter(tokens);
        assert_eq!(out[0].term, "\u{0906}");
        assert_eq!(out[1].term, "plain");
        assert_eq!(filter.clone_box().filter(vec![]).len(), 0);
    }
}
