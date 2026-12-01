//! The NYSIIS encoder, Commons Codec's `Nysiis`.

use super::Encoder;
use super::soundex_utils::clean;
use crate::error::Result;

/// The length a strict code is truncated to, Commons Codec's `TRUE_LENGTH`.
const TRUE_LENGTH: usize = 6;

/// The character used past the end of the name, Commons Codec's `SPACE`.
const SPACE: char = ' ';

/// Encodes names into their NYSIIS code, Commons Codec's `Nysiis`.
///
/// NYSIIS is a Soundex-like algorithm for name matching that keeps more of the
/// original consonants. In strict mode — Commons Codec's default — the code is
/// truncated to six characters.
#[derive(Clone, Copy, Debug)]
pub struct Nysiis {
    strict: bool,
}

impl Default for Nysiis {
    fn default() -> Self {
        Nysiis::new()
    }
}

impl Nysiis {
    /// Creates a strict encoder, Commons Codec's no-argument constructor.
    ///
    /// Strict codes have a maximum length of [`TRUE_LENGTH`].
    pub const fn new() -> Self {
        Nysiis { strict: true }
    }

    /// Creates an encoder with the requested strictness.
    ///
    /// A non-strict code may be arbitrarily long.
    pub const fn with_strict(strict: bool) -> Self {
        Nysiis { strict }
    }

    /// Whether this encoder truncates codes to [`TRUE_LENGTH`].
    pub const fn is_strict(&self) -> bool {
        self.strict
    }

    /// The NYSIIS code for `name`, Commons Codec's `nysiis`.
    pub fn nysiis(&self, name: &str) -> String {
        let mut text = clean(name);
        if text.is_empty() {
            return text;
        }

        // Translate first characters of the name.
        text = replace_prefix(&text, "MAC", "MCC");
        text = replace_prefix(&text, "KN", "NN");
        text = replace_prefix(&text, "K", "C");
        text = replace_prefix(&text, "PH", "FF");
        text = replace_prefix(&text, "PF", "FF");
        text = replace_prefix(&text, "SCH", "SSS");
        // Translate the last characters of the name.
        text = replace_suffix(&text, "EE", "Y");
        text = replace_suffix(&text, "IE", "Y");
        text = replace_suffix(&text, "DT", "D");
        text = replace_suffix(&text, "RT", "D");
        text = replace_suffix(&text, "RD", "D");
        text = replace_suffix(&text, "NT", "D");
        text = replace_suffix(&text, "ND", "D");

        let mut chars: Vec<char> = text.chars().collect();
        let len = chars.len();
        let mut key = Vec::with_capacity(len);
        key.push(chars[0]);

        // Transcode the remaining characters, one position at a time. Each
        // transcoding may rewrite the current character and the ones after it,
        // exactly as Commons Codec's sliding window does.
        for i in 1..len {
            let next = if i + 1 < len { chars[i + 1] } else { SPACE };
            let after_next = if i + 2 < len { chars[i + 2] } else { SPACE };
            let transcoded = transcode_remaining(chars[i - 1], chars[i], next, after_next);
            for (offset, &character) in transcoded.iter().enumerate() {
                if let Some(slot) = chars.get_mut(i + offset) {
                    *slot = character;
                }
            }
            if chars[i] != chars[i - 1] {
                key.push(chars[i]);
            }
        }

        if key.len() > 1 {
            let mut last = key[key.len() - 1];
            if last == 'S' {
                key.pop();
                last = key[key.len() - 1];
            }
            if key.len() > 2 {
                let second_last = key[key.len() - 2];
                if second_last == 'A' && last == 'Y' {
                    key.remove(key.len() - 2);
                }
            }
            if last == 'A' {
                key.pop();
            }
        }

        let code: String = key.into_iter().collect();
        if self.strict {
            code.chars().take(TRUE_LENGTH).collect()
        } else {
            code
        }
    }
}

/// Whether `character` is one of the five vowels NYSIIS recognizes.
fn is_vowel(character: char) -> bool {
    matches!(character, 'A' | 'E' | 'I' | 'O' | 'U')
}

/// Transcodes `curr`, given its neighbors, Commons Codec's
/// `transcodeRemaining`.
///
/// The result is written back over the current position, so it may be one, two
/// or three characters long (`SCH` to `SSS`, for instance).
fn transcode_remaining(prev: char, curr: char, next: char, after_next: char) -> Vec<char> {
    if curr == 'E' && next == 'V' {
        return vec!['A', 'F'];
    }
    if is_vowel(curr) {
        return vec!['A'];
    }
    match curr {
        'Q' => return vec!['G'],
        'Z' => return vec!['S'],
        'M' => return vec!['N'],
        'K' => {
            return if next == 'N' {
                vec!['N', 'N']
            } else {
                vec!['C']
            };
        }
        _ => {}
    }
    if curr == 'S' && next == 'C' && after_next == 'H' {
        return vec!['S', 'S', 'S'];
    }
    if curr == 'P' && next == 'H' {
        return vec!['F', 'F'];
    }
    // H after a vowel, or before one, is dropped in favor of the previous
    // character; likewise W after a vowel.
    if curr == 'H' && (!is_vowel(prev) || !is_vowel(next)) {
        return vec![prev];
    }
    if curr == 'W' && is_vowel(prev) {
        return vec![prev];
    }
    vec![curr]
}

/// Replaces `from` at the start of `text`, or returns `text` unchanged.
fn replace_prefix(text: &str, from: &str, to: &str) -> String {
    match text.strip_prefix(from) {
        Some(rest) => format!("{to}{rest}"),
        None => text.to_string(),
    }
}

/// Replaces `from` at the end of `text`, or returns `text` unchanged.
fn replace_suffix(text: &str, from: &str, to: &str) -> String {
    match text.strip_suffix(from) {
        Some(rest) => format!("{rest}{to}"),
        None => text.to_string(),
    }
}

impl Encoder for Nysiis {
    fn encode(&self, value: &str) -> Result<String> {
        Ok(self.nysiis(value))
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected codes below were verified against Apache Commons Codec
    // 1.17.1 by `tools/phonetic/java_oracle.sh`.
    #[test]
    fn encodes_the_documented_examples() {
        let nysiis = Nysiis::new();
        assert_eq!(nysiis.nysiis("MacDonald"), "MCDANA");
        assert_eq!(nysiis.nysiis("Knuth"), "NAT");
        assert_eq!(nysiis.nysiis("Knight"), "NAGT");
    }

    #[test]
    fn strict_mode_truncates_to_six() {
        let strict = Nysiis::new();
        let loose = Nysiis::with_strict(false);
        assert!(strict.is_strict() && !loose.is_strict());
        assert_eq!(loose.nysiis("MacDonald"), "MCDANALD");
        assert_eq!(strict.nysiis("MacDonald"), "MCDANA");
    }

    #[test]
    fn cleans_and_handles_empty_input() {
        let nysiis = Nysiis::new();
        assert_eq!(nysiis.nysiis(""), "");
        assert_eq!(nysiis.nysiis("123"), "");
        assert_eq!(nysiis.nysiis("A"), "A");
    }
}
