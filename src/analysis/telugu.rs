//! The Telugu normalizer and stemmer, Lucene's `org.apache.lucene.analysis.te`
//! package.
//!
//! Telugu has no letter case, so the analyzer chain has no lowercasing: a
//! standard tokenizer, the decimal-digit folding, the Indic and Telugu
//! normalizers, the stop words and a very light suffix stripper.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Deletes the character at `i`, Lucene's `StemmerUtil.delete`.
fn delete(s: &mut [char], i: usize, len: usize) -> usize {
    s.copy_within(i + 1..len, i);
    len - 1
}

/// Whether `s[..len]` ends with `suffix`.
fn ends_with(s: &[char], len: usize, suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    len >= suffix.len() && s[len - suffix.len()..len] == suffix[..]
}

/// Normalizes Telugu text, Lucene's `TeluguNormalizer`.
///
/// It folds the candrabindu signs to the anusvara, deletes the visarga and the
/// zero-width joiners, shortens long vowels and long vowel signs, and composes
/// the two decomposed diphthongs. Input is left as-is otherwise.
#[derive(Clone, Copy, Debug, Default)]
pub struct TeluguNormalizer;

impl TeluguNormalizer {
    /// Creates the normalizer.
    pub const fn new() -> Self {
        TeluguNormalizer
    }

    /// Normalizes `s[..len]` in place, returning the new length.
    pub fn normalize(&self, s: &mut [char], len: usize) -> usize {
        let mut len = len;
        let mut i = 0;
        while i < len {
            match s[i] {
                // candrabindu (ఀ and ఁ) -> bindu (ం)
                '\u{0c00}' | '\u{0c01}' => s[i] = '\u{0c02}',
                // delete visarga (ః)
                '\u{0c03}' => {
                    len = delete(s, i, len);
                    continue;
                }
                // zwj / zwnj -> delete
                '\u{200d}' | '\u{200c}' => {
                    len = delete(s, i, len);
                    continue;
                }
                // long -> short vowels
                '\u{0c14}' => s[i] = '\u{0c13}', // ఔ -> ఓ
                '\u{0c10}' => s[i] = '\u{0c0f}', // ఐ -> ఏ
                '\u{0c06}' => s[i] = '\u{0c05}', // ఆ -> అ
                '\u{0c08}' => s[i] = '\u{0c07}', // ఈ -> ఇ
                '\u{0c0a}' => s[i] = '\u{0c09}', // ఊ -> ఉ
                // long -> short vowel signs
                '\u{0c40}' => s[i] = '\u{0c3f}', // ీ -> ి
                '\u{0c42}' => s[i] = '\u{0c41}', // ూ -> ు
                '\u{0c47}' => s[i] = '\u{0c46}', // ే -> ె
                '\u{0c4b}' => s[i] = '\u{0c4a}', // ో -> ొ
                // decomposed diphthong (ె + ౖ) -> precomposed vowel sign (ై)
                '\u{0c46}' => {
                    if i + 1 < len && s[i + 1] == '\u{0c56}' {
                        s[i] = '\u{0c48}';
                        len = delete(s, i + 1, len);
                    }
                }
                // composed oo or au -> oo or au
                '\u{0c12}' => {
                    if i + 1 < len && s[i + 1] == '\u{0c55}' {
                        // (ఒ + ౕ) -> ఓ
                        s[i] = '\u{0c13}';
                        len = delete(s, i + 1, len);
                    } else if i + 1 < len && s[i + 1] == '\u{0c4c}' {
                        // (ఒ + ౌ) -> ఔ
                        s[i] = '\u{0c14}';
                        len = delete(s, i + 1, len);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        len
    }

    /// Normalizes `text`, returning the normalized string.
    pub fn normalize_str(&self, text: &str) -> String {
        let mut chars: Vec<char> = text.chars().collect();
        let len = chars.len();
        let new_len = self.normalize(&mut chars, len);
        chars.truncate(new_len);
        chars.into_iter().collect()
    }
}

/// Stemmer for Telugu, Lucene's `TeluguStemmer`.
///
/// A very light suffix stripper: it removes one four-character plural ending,
/// else one of the frequent two-character case endings, else one final vowel
/// sign.
pub struct TeluguStemmer;

/// The four-character plural endings.
const LONG_SUFFIXES: [&str; 2] = [
    "\u{0c33}\u{0c4d}\u{0c33}\u{0c41}",
    "\u{0c21}\u{0c4d}\u{0c32}\u{0c41}",
];

/// The two-character case endings.
const MID_SUFFIXES: [&str; 14] = [
    "\u{0c21}\u{0c41}",
    "\u{0c2e}\u{0c41}",
    "\u{0c35}\u{0c41}",
    "\u{0c32}\u{0c41}",
    "\u{0c28}\u{0c3f}",
    "\u{0c28}\u{0c41}",
    "\u{0c1a}\u{0c47}",
    "\u{0c15}\u{0c48}",
    "\u{0c32}\u{0c4b}",
    "\u{0c26}\u{0c3f}",
    "\u{0c15}\u{0c3f}",
    "\u{0c38}\u{0c41}",
    "\u{0c35}\u{0c48}",
    "\u{0c2a}\u{0c48}",
];

/// The one-character vowel signs.
const SHORT_SUFFIXES: [&str; 9] = [
    "\u{0c3f}", "\u{0c40}", "\u{0c41}", "\u{0c42}", "\u{0c46}", "\u{0c47}", "\u{0c4a}", "\u{0c4b}",
    "\u{0c3e}",
];

impl TeluguStemmer {
    /// Stems `s[..len]` in place, returning the new length.
    pub fn stem(s: &mut [char], len: usize) -> usize {
        if len > 5 && LONG_SUFFIXES.iter().any(|suffix| ends_with(s, len, suffix)) {
            return len - 4;
        }
        if len > 3 && MID_SUFFIXES.iter().any(|suffix| ends_with(s, len, suffix)) {
            return len - 2;
        }
        if len > 2
            && SHORT_SUFFIXES
                .iter()
                .any(|suffix| ends_with(s, len, suffix))
        {
            return len - 1;
        }
        len
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        let len = chars.len();
        let new_len = Self::stem(&mut chars, len);
        chars.truncate(new_len);
        chars.into_iter().collect()
    }
}

/// Normalizes every token with [`TeluguNormalizer`], Lucene's
/// `TeluguNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TeluguNormalizationFilter;

impl TeluguNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        TeluguNormalizationFilter
    }
}

impl TokenFilter for TeluguNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        let normalizer = TeluguNormalizer::new();
        for token in &mut tokens {
            if !token.keyword {
                token.term = normalizer.normalize_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Stems every token with [`TeluguStemmer`], Lucene's `TeluguStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TeluguStemFilter;

impl TeluguStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        TeluguStemFilter
    }
}

impl TokenFilter for TeluguStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = TeluguStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}
