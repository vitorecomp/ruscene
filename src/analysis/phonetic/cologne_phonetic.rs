//! The Cologne Phonetic encoder, Commons Codec's `ColognePhonetic`.

use super::Encoder;
use crate::error::Result;

/// Marks a letter that produces no code, Commons Codec's `CHAR_IGNORE`.
const IGNORE: char = '-';

/// The vowel-like letters that encode to `0`.
const AEIJOUY: &[char] = &['A', 'E', 'I', 'J', 'O', 'U', 'Y'];
/// The sibilants that reroute a preceding `C`.
const CSZ: &[char] = &['C', 'S', 'Z'];
/// The labials that encode to `3`.
const FPVW: &[char] = &['F', 'P', 'V', 'W'];
/// The gutturals that encode to `4`.
const GKQ: &[char] = &['G', 'K', 'Q'];
/// The gutturals that soften a following `X` to `8`.
const CKQ: &[char] = &['C', 'K', 'Q'];
/// The letters that make an initial `C` hard (`4`).
const AHKLOQRUX: &[char] = &['A', 'H', 'K', 'L', 'O', 'Q', 'R', 'U', 'X'];
/// The sibilants that make a `C` soft (`8`) wherever it appears.
const SZ: &[char] = &['S', 'Z'];
/// The letters that make a non-initial `C` hard (`4`).
const AHKOQUX: &[char] = &['A', 'H', 'K', 'O', 'Q', 'U', 'X'];
/// The letters that encode to `8` when they are not handled earlier.
const DTX: &[char] = &['D', 'T', 'X'];

/// Encodes German words into their Cologne Phonetic code, Commons Codec's
/// `ColognePhonetic`.
///
/// The code is a single pass over the uppercased, umlaut-folded text: each
/// letter maps to a digit, consecutive equal digits collapse, and the vowel
/// code `0` survives only in the first position.
#[derive(Clone, Copy, Debug, Default)]
pub struct ColognePhonetic;

impl ColognePhonetic {
    /// Creates the encoder, Commons Codec's no-argument constructor.
    pub const fn new() -> Self {
        ColognePhonetic
    }

    /// The Cologne Phonetic code for `text`, Commons Codec's `colognePhonetic`.
    pub fn cologne_phonetic(&self, text: &str) -> String {
        let chars = self.preprocess(text);
        let mut output = String::with_capacity(chars.len());
        let mut last_code = '/'; // an impossible code
        let mut last_char = IGNORE;

        let mut pos = 0;
        while pos < chars.len() {
            let chr = chars[pos];
            pos += 1;
            let next_char = chars.get(pos).copied().unwrap_or(IGNORE);

            if !chr.is_ascii_uppercase() {
                continue; // ignore unwanted characters
            }

            if AEIJOUY.contains(&chr) {
                put(&mut output, &mut last_code, '0');
            } else if chr == 'B' || chr == 'P' && next_char != 'H' {
                put(&mut output, &mut last_code, '1');
            } else if (chr == 'D' || chr == 'T') && !CSZ.contains(&next_char) {
                put(&mut output, &mut last_code, '2');
            } else if FPVW.contains(&chr) {
                put(&mut output, &mut last_code, '3');
            } else if GKQ.contains(&chr) {
                put(&mut output, &mut last_code, '4');
            } else if chr == 'X' && !CKQ.contains(&last_char) {
                put(&mut output, &mut last_code, '4');
                put(&mut output, &mut last_code, '8');
            } else if chr == 'S' || chr == 'Z' {
                put(&mut output, &mut last_code, '8');
            } else if chr == 'C' {
                if output.is_empty() {
                    if AHKLOQRUX.contains(&next_char) {
                        put(&mut output, &mut last_code, '4');
                    } else {
                        put(&mut output, &mut last_code, '8');
                    }
                } else if SZ.contains(&last_char) || !AHKOQUX.contains(&next_char) {
                    put(&mut output, &mut last_code, '8');
                } else {
                    put(&mut output, &mut last_code, '4');
                }
            } else if DTX.contains(&chr) {
                put(&mut output, &mut last_code, '8');
            } else {
                match chr {
                    'R' => put(&mut output, &mut last_code, '7'),
                    'L' => put(&mut output, &mut last_code, '5'),
                    'M' | 'N' => put(&mut output, &mut last_code, '6'),
                    'H' => put(&mut output, &mut last_code, IGNORE),
                    _ => {}
                }
            }

            last_char = chr;
        }
        output
    }

    /// Whether two texts encode to the same code, Commons Codec's
    /// `isEncodeEqual`.
    pub fn is_encode_equal(&self, first: &str, second: &str) -> bool {
        self.cologne_phonetic(first) == self.cologne_phonetic(second)
    }

    /// Uppercases `text` and folds the German umlauts, Commons Codec's
    /// `preprocess`.
    ///
    /// The uppercase is the Unicode default, which maps `ß` to `SS` exactly as
    /// Java's `toUpperCase(Locale.GERMAN)` does.
    fn preprocess(&self, text: &str) -> Vec<char> {
        text.to_uppercase()
            .chars()
            .map(|character| match character {
                '\u{00C4}' => 'A', // Ä
                '\u{00DC}' => 'U', // Ü
                '\u{00D6}' => 'O', // Ö
                other => other,
            })
            .collect()
    }
}

/// Stores `code`, Commons Codec's `CologneOutputBuffer.put`.
///
/// An ignored code is dropped, a code equal to the previous one is dropped, and
/// the vowel code `0` is kept only as the very first character.
fn put(output: &mut String, last_code: &mut char, code: char) {
    if code != IGNORE && *last_code != code && (code != '0' || output.is_empty()) {
        output.push(code);
    }
    *last_code = code;
}

impl Encoder for ColognePhonetic {
    fn encode(&self, value: &str) -> Result<String> {
        Ok(self.cologne_phonetic(value))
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
    fn encodes_the_documented_example() {
        let cologne = ColognePhonetic::new();
        assert_eq!(cologne.cologne_phonetic("Müller-Lüdenscheidt"), "65752682");
        assert_eq!(cologne.cologne_phonetic("Wikipedia"), "3412");
    }

    #[test]
    fn folds_umlauts_and_eszett() {
        let cologne = ColognePhonetic::new();
        assert!(cologne.is_encode_equal("Muller", "Müller"));
        // The sharp s uppercases to SS, so it encodes like two Ss.
        assert_eq!(
            cologne.cologne_phonetic("Straße"),
            cologne.cologne_phonetic("Strasse")
        );
    }

    #[test]
    fn keeps_a_leading_zero_only() {
        let cologne = ColognePhonetic::new();
        assert_eq!(cologne.cologne_phonetic("A"), "0");
        assert_eq!(cologne.cologne_phonetic("Aa"), "0");
        assert_eq!(cologne.cologne_phonetic("B"), "1");
        assert_eq!(cologne.cologne_phonetic(""), "");
    }
}
