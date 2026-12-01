//! The Metaphone encoder, Commons Codec's `Metaphone`.

use super::Encoder;
use crate::error::Result;

/// The vowels, Commons Codec's `VOWELS`.
const VOWELS: &str = "AEIOU";
/// The "front vowels" that soften a preceding `C`, `G` or `D`, Commons Codec's
/// `FRONTV`.
const FRONTV: &str = "EIY";
/// The consonants that make a following `H` silent, Commons Codec's `VARSON`.
const VARSON: &str = "CSPTG";

/// Encodes words into their Metaphone code, Commons Codec's `Metaphone`.
///
/// Metaphone groups words that sound alike. The code is truncated to
/// [`max_code_len`](Self::max_code_len) characters, four by default — the value
/// Commons Codec uses.
#[derive(Clone, Copy, Debug)]
pub struct Metaphone {
    max_code_len: usize,
}

impl Default for Metaphone {
    fn default() -> Self {
        Metaphone::new()
    }
}

impl Metaphone {
    /// Creates an encoder capped at four characters, Commons Codec's
    /// no-argument constructor.
    pub const fn new() -> Self {
        Metaphone { max_code_len: 4 }
    }

    /// Creates an encoder capped at `max_code_len` characters.
    pub const fn with_max_code_len(max_code_len: usize) -> Self {
        Metaphone { max_code_len }
    }

    /// The maximum code length, Commons Codec's `getMaxCodeLen`.
    pub const fn max_code_len(&self) -> usize {
        self.max_code_len
    }

    /// Sets the maximum code length, Commons Codec's `setMaxCodeLen`.
    pub fn set_max_code_len(&mut self, max_code_len: usize) {
        self.max_code_len = max_code_len;
    }

    /// Whether two words share a Metaphone code, Commons Codec's
    /// `isMetaphoneEqual`.
    pub fn is_metaphone_equal(&self, first: &str, second: &str) -> bool {
        self.metaphone(first) == self.metaphone(second)
    }

    /// The Metaphone code for `text`, Commons Codec's `metaphone`.
    pub fn metaphone(&self, text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        let mut upper: Vec<char> = text.to_uppercase().chars().collect();
        if upper.len() == 1 {
            return upper.iter().collect();
        }

        // Handle the initial two-character exceptions, copying into `local`
        // (the working string Commons Codec mutates).
        let mut local: Vec<char> = Vec::with_capacity(upper.len());
        match upper[0] {
            'K' | 'G' | 'P' => {
                if upper[1] == 'N' {
                    local.extend_from_slice(&upper[1..]);
                } else {
                    local.extend_from_slice(&upper);
                }
            }
            'A' => {
                if upper[1] == 'E' {
                    local.extend_from_slice(&upper[1..]);
                } else {
                    local.extend_from_slice(&upper);
                }
            }
            'W' => {
                if upper[1] == 'R' {
                    local.extend_from_slice(&upper[1..]);
                } else if upper[1] == 'H' {
                    local.extend_from_slice(&upper[1..]);
                    local[0] = 'W'; // WH -> W
                } else {
                    local.extend_from_slice(&upper);
                }
            }
            'X' => {
                upper[0] = 'S'; // initial X becomes S
                local.extend_from_slice(&upper);
            }
            _ => local.extend_from_slice(&upper),
        }

        let wdsz = local.len();
        let mut code = String::with_capacity(self.max_code_len);
        let mut n = 0;

        while code.len() < self.max_code_len && n < wdsz {
            let symb = local[n];
            // Duplicate letters are dropped, except a repeated C.
            if symb != 'C' && is_previous_char(&local, n, symb) {
                n += 1;
                continue;
            }

            match symb {
                'A' | 'E' | 'I' | 'O' | 'U' => {
                    if n == 0 {
                        code.push(symb); // only a leading vowel survives
                    }
                }
                'B' => {
                    // B is silent in a trailing MB.
                    if !(is_previous_char(&local, n, 'M') && is_last_char(wdsz, n)) {
                        code.push(symb);
                    }
                }
                'C' => {
                    // Discard in SCI, SCE or SCY.
                    if is_previous_char(&local, n, 'S')
                        && !is_last_char(wdsz, n)
                        && front_vowel(local[n + 1])
                    {
                        // silent
                    } else if region_match(&local, n, "CIA") {
                        code.push('X');
                    } else if !is_last_char(wdsz, n) && front_vowel(local[n + 1]) {
                        code.push('S'); // CI, CE, CY -> S
                    } else if is_previous_char(&local, n, 'S') && is_next_char(&local, n, 'H') {
                        code.push('K'); // SCH -> sk
                    } else if !is_next_char(&local, n, 'H')
                        || (n == 0 && wdsz >= 3 && is_vowel(&local, 2))
                    {
                        code.push('K'); // CH consonant -> K consonant
                    } else {
                        code.push('X'); // CH vowel -> X
                    }
                }
                'D' => {
                    if !is_last_char(wdsz, n + 1)
                        && is_next_char(&local, n, 'G')
                        && front_vowel(local[n + 2])
                    {
                        code.push('J'); // DGE, DGI, DGY -> J
                        n += 2;
                    } else {
                        code.push('T');
                    }
                }
                'G' => {
                    // GH is silent at the end or before a consonant, and G is
                    // silent in GN.
                    let silent = is_last_char(wdsz, n + 1) && is_next_char(&local, n, 'H')
                        || !is_last_char(wdsz, n + 1)
                            && is_next_char(&local, n, 'H')
                            && !is_vowel(&local, n + 2)
                        || n > 0
                            && (region_match(&local, n, "GN") || region_match(&local, n, "GNED"));
                    if !silent {
                        let hard = is_previous_char(&local, n, 'G');
                        if !is_last_char(wdsz, n) && front_vowel(local[n + 1]) && !hard {
                            code.push('J');
                        } else {
                            code.push('K');
                        }
                    }
                }
                'H' => {
                    let silent = is_last_char(wdsz, n) || n > 0 && VARSON.contains(local[n - 1]);
                    if !silent && is_vowel(&local, n + 1) {
                        code.push('H'); // H before a vowel
                    }
                }
                'F' | 'J' | 'L' | 'M' | 'N' | 'R' => code.push(symb),
                'K' => {
                    if n == 0 || !is_previous_char(&local, n, 'C') {
                        code.push(symb);
                    }
                }
                'P' => {
                    if is_next_char(&local, n, 'H') {
                        code.push('F'); // PH -> F
                    } else {
                        code.push(symb);
                    }
                }
                'Q' => code.push('K'),
                'S' => {
                    if region_match(&local, n, "SH")
                        || region_match(&local, n, "SIO")
                        || region_match(&local, n, "SIA")
                    {
                        code.push('X');
                    } else {
                        code.push('S');
                    }
                }
                'T' => {
                    if region_match(&local, n, "TIA") || region_match(&local, n, "TIO") {
                        code.push('X');
                    } else if region_match(&local, n, "TCH") {
                        // silent in TCH
                    } else if region_match(&local, n, "TH") {
                        code.push('0'); // TH -> 0 (theta)
                    } else {
                        code.push('T');
                    }
                }
                'V' => code.push('F'),
                'W' | 'Y' => {
                    // Silent unless followed by a vowel.
                    if !is_last_char(wdsz, n) && is_vowel(&local, n + 1) {
                        code.push(symb);
                    }
                }
                'X' => {
                    code.push('K');
                    code.push('S');
                }
                'Z' => code.push('S'),
                _ => {}
            }

            n += 1;
            if code.len() > self.max_code_len {
                code.truncate(self.max_code_len);
            }
        }
        code
    }
}

/// Whether character `n` is the last position, Commons Codec's `isLastChar`.
fn is_last_char(wdsz: usize, n: usize) -> bool {
    n + 1 == wdsz
}

/// Whether the character after `index` is `c`, Commons Codec's `isNextChar`.
fn is_next_char(chars: &[char], index: usize, c: char) -> bool {
    index + 1 < chars.len() && chars[index + 1] == c
}

/// Whether the character before `index` is `c`, Commons Codec's
/// `isPreviousChar`.
fn is_previous_char(chars: &[char], index: usize, c: char) -> bool {
    index > 0 && index < chars.len() && chars[index - 1] == c
}

/// Whether the character at `index` is a vowel, Commons Codec's `isVowel`.
fn is_vowel(chars: &[char], index: usize) -> bool {
    chars.get(index).is_some_and(|c| VOWELS.contains(*c))
}

/// Whether the character is one of the front vowels, Commons Codec's
/// `FRONTV.indexOf(...) >= 0`.
fn front_vowel(c: char) -> bool {
    FRONTV.contains(c)
}

/// Whether `test` occurs at `index`, Commons Codec's `regionMatch`.
fn region_match(chars: &[char], index: usize, test: &str) -> bool {
    let test: Vec<char> = test.chars().collect();
    index + test.len() <= chars.len() && chars[index..index + test.len()] == test[..]
}

impl Encoder for Metaphone {
    fn encode(&self, value: &str) -> Result<String> {
        Ok(self.metaphone(value))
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
    fn encodes_the_classic_examples() {
        let metaphone = Metaphone::new();
        assert_eq!(metaphone.metaphone("Smith"), "SM0");
        assert_eq!(metaphone.metaphone("Smyth"), "SM0");
        assert_eq!(metaphone.metaphone("Knight"), "NT");
        assert_eq!(metaphone.metaphone("Wright"), "RT");
        assert_eq!(metaphone.metaphone("Phone"), "FN");
        assert_eq!(metaphone.metaphone("Tymczak"), "TMKS");
    }

    #[test]
    fn truncates_to_the_max_code_length() {
        let metaphone = Metaphone::new();
        assert_eq!(metaphone.max_code_len(), 4);
        assert_eq!(metaphone.metaphone("Consciousness"), "KNSS");
        let long = Metaphone::with_max_code_len(8);
        assert_eq!(long.max_code_len(), 8);
        assert_eq!(long.metaphone("Consciousness"), "KNSSNS");
        assert_eq!(long.metaphone("Thompson"), "0MPSN");
    }

    #[test]
    fn handles_short_and_empty_input() {
        let metaphone = Metaphone::new();
        assert_eq!(metaphone.metaphone(""), "");
        assert_eq!(metaphone.metaphone("A"), "A");
        assert_eq!(metaphone.metaphone("e"), "E");
        assert!(metaphone.is_metaphone_equal("Smith", "Smyth"));
    }
}
