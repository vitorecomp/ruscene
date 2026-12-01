//! The Refined Soundex encoder, Commons Codec's `RefinedSoundex`.

use crate::error::Result;

use super::Encoder;
use super::soundex_utils::{clean, difference_encoded};

/// The 26-letter US English mapping, Commons Codec's
/// `RefinedSoundex.US_ENGLISH_MAPPING_STRING`.
pub const US_ENGLISH_MAPPING: &str = "01360240043788015936020505";

/// The value returned for a character the mapping does not cover, Commons
/// Codec's `(char) 0`.
const UNMAPPED: char = '\0';

/// Encodes a word into a Refined Soundex code, Commons Codec's
/// `RefinedSoundex`.
///
/// Unlike plain Soundex the code is unbounded, and the mapping is tuned for
/// spell checking: vowels, `H` and `W` map to `0` and are kept, but a repeated
/// code is collapsed.
#[derive(Clone, Debug)]
pub struct RefinedSoundex {
    mapping: Vec<char>,
}

impl Default for RefinedSoundex {
    fn default() -> Self {
        RefinedSoundex::us_english()
    }
}

impl RefinedSoundex {
    /// The US English encoder, Commons Codec's `RefinedSoundex.US_ENGLISH`.
    pub fn us_english() -> Self {
        RefinedSoundex {
            mapping: US_ENGLISH_MAPPING.chars().collect(),
        }
    }

    /// Creates an encoder over a custom 26-letter mapping.
    ///
    /// # Panics
    ///
    /// Panics unless `mapping` has exactly 26 characters.
    pub fn with_mapping(mapping: &str) -> Self {
        assert_eq!(
            mapping.chars().count(),
            26,
            "a Refined Soundex mapping must have exactly 26 characters"
        );
        RefinedSoundex {
            mapping: mapping.chars().collect(),
        }
    }

    /// The code of a letter, or [`UNMAPPED`] when it is not a mapped letter,
    /// Commons Codec's `getMappingCode`.
    fn mapping_code(&self, character: char) -> char {
        if !character.is_alphabetic() {
            return UNMAPPED;
        }
        let upper: String = character.to_uppercase().collect();
        if upper.chars().count() != 1 {
            return UNMAPPED;
        }
        let Some(letter) = upper.chars().next() else {
            return UNMAPPED;
        };
        let index = letter as i32 - 'A' as i32;
        if index < 0 || index as usize >= self.mapping.len() {
            return UNMAPPED;
        }
        self.mapping[index as usize]
    }

    /// The number of leading code characters `first` and `second` share, Commons
    /// Codec's `difference`.
    pub fn difference(&self, first: &str, second: &str) -> Result<usize> {
        Ok(difference_encoded(
            &self.soundex(first),
            &self.soundex(second),
        ))
    }

    /// Retrieves the Refined Soundex code for `value`, Commons Codec's
    /// `soundex`.
    pub fn soundex(&self, value: &str) -> String {
        let cleaned = clean(value);
        if cleaned.is_empty() {
            return cleaned;
        }

        let mut code = String::with_capacity(cleaned.len());
        code.push(cleaned.chars().next().expect("cleaned is non-empty"));

        let mut last = '*';
        for character in cleaned.chars() {
            let current = self.mapping_code(character);
            if current == last {
                continue;
            }
            if current != UNMAPPED {
                code.push(current);
            }
            last = current;
        }
        code
    }
}

impl Encoder for RefinedSoundex {
    fn encode(&self, value: &str) -> Result<String> {
        Ok(self.soundex(value))
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected codes below were verified against Apache Commons Codec
    // 1.17.1's RefinedSoundex by `tools/phonetic/java_oracle.sh`.
    #[test]
    fn encodes_the_classic_examples() {
        let soundex = RefinedSoundex::us_english();
        assert_eq!(soundex.soundex("Braz"), "B1905");
        assert_eq!(soundex.soundex("Caren"), "C30908");
        assert_eq!(soundex.soundex("Hayers"), "H093");
        assert_eq!(soundex.soundex("Lambard"), "L7081096");
        assert_eq!(soundex.soundex("Wheat"), "W06");
    }

    #[test]
    fn drops_non_letters_and_collapses_repeats() {
        let soundex = RefinedSoundex::us_english();
        // Punctuation is stripped, leaving the single letter R.
        assert_eq!(soundex.soundex("R163"), "R9");
        assert_eq!(soundex.soundex(""), "");
        // Repeated codes collapse, and the leading letter is always kept.
        assert_eq!(soundex.soundex("BB"), "B1");
        assert_eq!(soundex.soundex("B"), "B1");
    }

    #[test]
    fn measures_similarity() {
        let soundex = RefinedSoundex::us_english();
        assert_eq!(soundex.difference("Braz", "Braz").unwrap(), 5);
        assert_eq!(soundex.difference("Braz", "Brazz").unwrap(), 5);
        assert_eq!(soundex.difference("Robert", "Rupert").unwrap(), 7);
    }
}
