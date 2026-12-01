//! The Soundex encoder, Commons Codec's `Soundex`.

use crate::error::{Error, Result};

use super::Encoder;
use super::soundex_utils::{clean, difference_encoded};

/// The marker character that marks a silent (ignored) letter, Commons Codec's
/// `Soundex.SILENT_MARKER`.
pub const SILENT_MARKER: char = '-';

/// The 26-letter US English mapping, Commons Codec's
/// `US_ENGLISH_MAPPING_STRING`.
///
/// A `0` is not encoded but still separates two consonants with the same code;
/// `H` and `W` are ignored entirely after the first letter.
pub const US_ENGLISH_MAPPING: &str = "01230120022455012623010202";

/// Encodes a name into its four-character Soundex code, Commons Codec's
/// `Soundex`.
///
/// The code is the leading letter followed by up to three digits of its
/// consonant groups; vowels are dropped and repeated codes are collapsed. A
/// custom 26-letter `mapping` can replace the US English table, and a mapping
/// containing [`SILENT_MARKER`] turns off the special handling of `H` and `W`.
#[derive(Clone, Debug)]
pub struct Soundex {
    mapping: Vec<char>,
    special_case_hw: bool,
}

impl Default for Soundex {
    fn default() -> Self {
        Soundex::us_english()
    }
}

impl Soundex {
    /// The US English encoder, Commons Codec's `Soundex.US_ENGLISH`.
    pub fn us_english() -> Self {
        Soundex {
            mapping: US_ENGLISH_MAPPING.chars().collect(),
            special_case_hw: true,
        }
    }

    /// The simplified encoder, which treats `H` and `W` like vowels, Commons
    /// Codec's `Soundex.US_ENGLISH_SIMPLIFIED`.
    pub fn us_english_simplified() -> Self {
        Soundex {
            mapping: US_ENGLISH_MAPPING.chars().collect(),
            special_case_hw: false,
        }
    }

    /// The genealogy-site encoder, whose mapping marks vowels, `H` and `W`
    /// silent, Commons Codec's `Soundex.US_ENGLISH_GENEALOGY`.
    pub fn us_english_genealogy() -> Self {
        Soundex::with_mapping("-123-12--22455-12623-1-2-2")
    }

    /// Creates an encoder over a custom 26-letter mapping.
    ///
    /// As in Commons Codec, a mapping containing [`SILENT_MARKER`] disables the
    /// special handling of `H` and `W`.
    ///
    /// # Panics
    ///
    /// Panics unless `mapping` has exactly 26 characters.
    pub fn with_mapping(mapping: &str) -> Self {
        assert_eq!(
            mapping.chars().count(),
            26,
            "a Soundex mapping must have exactly 26 characters"
        );
        let mapping: Vec<char> = mapping.chars().collect();
        let special_case_hw = !mapping.contains(&SILENT_MARKER);
        Soundex {
            mapping,
            special_case_hw,
        }
    }

    /// Creates an encoder over a custom mapping and explicit `H`/`W` handling.
    ///
    /// # Panics
    ///
    /// Panics unless `mapping` has exactly 26 characters.
    pub fn with_mapping_and_hw(mapping: &str, special_case_hw: bool) -> Self {
        assert_eq!(
            mapping.chars().count(),
            26,
            "a Soundex mapping must have exactly 26 characters"
        );
        Soundex {
            mapping: mapping.chars().collect(),
            special_case_hw,
        }
    }

    /// Whether `H` and `W` are ignored entirely.
    pub fn special_case_hw(&self) -> bool {
        self.special_case_hw
    }

    /// The code of an uppercase letter, Commons Codec's `map`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `letter` is not `A`-`Z`.
    fn map(&self, letter: char) -> Result<char> {
        let index = letter as i32 - 'A' as i32;
        if index < 0 || index as usize >= self.mapping.len() {
            return Err(Error::illegal_argument(format!(
                "the character is not mapped: {letter} (index={index})"
            )));
        }
        Ok(self.mapping[index as usize])
    }

    /// The number of leading code characters `first` and `second` share, Commons
    /// Codec's `difference`.
    pub fn difference(&self, first: &str, second: &str) -> Result<usize> {
        Ok(difference_encoded(
            &self.soundex(first)?,
            &self.soundex(second)?,
        ))
    }

    /// Retrieves the Soundex code for `value`, Commons Codec's `soundex`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the cleaned value contains a
    /// letter the mapping cannot encode.
    pub fn soundex(&self, value: &str) -> Result<String> {
        let cleaned = clean(value);
        if cleaned.is_empty() {
            return Ok(cleaned);
        }

        let mut out = ['0'; 4];
        let mut count = 0;
        let mut characters = cleaned.chars();
        let first = characters.next().expect("cleaned is non-empty");
        out[count] = first;
        count += 1;
        let mut last_digit = self.map(first)?;

        for character in characters {
            if count >= out.len() {
                break;
            }
            if self.special_case_hw && (character == 'H' || character == 'W') {
                continue;
            }
            let digit = self.map(character)?;
            if digit == SILENT_MARKER {
                continue;
            }
            if digit != '0' && digit != last_digit {
                out[count] = digit;
                count += 1;
            }
            last_digit = digit;
        }

        Ok(out.iter().collect())
    }
}

impl Encoder for Soundex {
    fn encode(&self, value: &str) -> Result<String> {
        self.soundex(value)
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected codes below were verified against Apache Commons Codec
    // 1.17.1's Soundex by `tools/phonetic/java_oracle.sh`.
    #[test]
    fn encodes_the_classic_examples() {
        let soundex = Soundex::us_english();
        assert_eq!(soundex.soundex("Robert").unwrap(), "R163");
        assert_eq!(soundex.soundex("Rupert").unwrap(), "R163");
        assert_eq!(soundex.soundex("Rubin").unwrap(), "R150");
        assert_eq!(soundex.soundex("Ashcraft").unwrap(), "A261");
        assert_eq!(soundex.soundex("Ashcroft").unwrap(), "A261");
        assert_eq!(soundex.soundex("Tymczak").unwrap(), "T522");
        assert_eq!(soundex.soundex("Pfister").unwrap(), "P236");
        assert_eq!(soundex.soundex("Honeyman").unwrap(), "H555");
    }

    #[test]
    fn drops_non_letters_and_pads_to_four() {
        let soundex = Soundex::us_english();
        assert_eq!(soundex.soundex("R163").unwrap(), "R000");
        // A one-letter name is padded with zeros.
        assert_eq!(soundex.soundex("A").unwrap(), "A000");
        assert_eq!(soundex.soundex("").unwrap(), "");
        assert_eq!(soundex.soundex("123").unwrap(), "");
        // Punctuation and spaces are simply stripped.
        assert_eq!(soundex.soundex("  Ru-pert! ").unwrap(), "R163");
    }

    #[test]
    fn the_simplified_mapping_keeps_h_and_w_as_separators() {
        // US English ignores H entirely, collapsing the two Bs; the simplified
        // mapping encodes H as a vowel, which separates them.
        assert_eq!(Soundex::us_english().soundex("BHB").unwrap(), "B000");
        assert_eq!(
            Soundex::us_english_simplified().soundex("BHB").unwrap(),
            "B100"
        );
        // A vowel separates them the same way in both mappings.
        assert_eq!(
            Soundex::us_english_simplified().soundex("BAB").unwrap(),
            "B100"
        );
        assert_eq!(Soundex::us_english().soundex("BAB").unwrap(), "B100");
        // The simplified mapping keeps the H-separated C as well.
        assert_eq!(
            Soundex::us_english_simplified()
                .soundex("Ashcraft")
                .unwrap(),
            "A226"
        );
        // The genealogy mapping marks vowels, H and W silent.
        assert_eq!(
            Soundex::us_english_genealogy().soundex("Honeyman").unwrap(),
            "H500"
        );
    }

    #[test]
    fn measures_similarity() {
        let soundex = Soundex::us_english();
        assert_eq!(soundex.difference("Robert", "Rupert").unwrap(), 4);
        assert_eq!(soundex.difference("Robert", "Rubin").unwrap(), 2);
    }

    #[test]
    fn a_mapping_must_be_twenty_six_letters() {
        assert!(std::panic::catch_unwind(|| Soundex::with_mapping("abc")).is_err());
        // The US English table has no silent marker, so H and W get special
        // treatment; a genealogy mapping that marks vowels silent does not.
        assert!(Soundex::with_mapping(US_ENGLISH_MAPPING).special_case_hw());
        assert!(!Soundex::us_english_genealogy().special_case_hw());
        assert!(Soundex::us_english().special_case_hw());
    }
}
