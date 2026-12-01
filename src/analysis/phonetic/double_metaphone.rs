//! The Double Metaphone encoder, Commons Codec's `DoubleMetaphone`.

use super::Encoder;
use crate::error::Result;

/// The vowels (plus Y), Commons Codec's `VOWELS`.
const VOWELS: &str = "AEIOUY";

/// Prefixes that are not pronounced, Commons Codec's `SILENT_START`.
const SILENT_START: &[&str] = &["GN", "KN", "PN", "WR", "PS"];
/// Letters that make a preceding `CH` hard, Commons Codec's
/// `L_R_N_M_B_H_F_V_W_SPACE`.
const L_R_N_M_B_H_F_V_W_SPACE: &[&str] = &["L", "R", "N", "M", "B", "H", "F", "V", "W", " "];
/// The `ge`/`gi`-style clusters tested at the start of a word, Commons Codec's
/// `ES_EP_EB_EL_EY_IB_IL_IN_IE_EI_ER`.
const ES_EP_EB_EL_EY_IB_IL_IN_IE_EI_ER: &[&str] = &[
    "ES", "EP", "EB", "EL", "EY", "IB", "IL", "IN", "IE", "EI", "ER",
];
/// The consonants that make a trailing `J` silent, Commons Codec's
/// `L_T_K_S_N_M_B_Z`.
const L_T_K_S_N_M_B_Z: &[&str] = &["L", "T", "K", "S", "N", "M", "B", "Z"];

/// The accumulation of one word's primary and alternate codes, Commons Codec's
/// `DoubleMetaphoneResult`.
///
/// Both codes are capped at the configured maximum length; appending past the
/// cap is silently ignored.
#[derive(Debug)]
struct DoubleMetaphoneResult {
    primary: String,
    alternate: String,
    max_length: usize,
}

impl DoubleMetaphoneResult {
    fn new(max_length: usize) -> Self {
        DoubleMetaphoneResult {
            primary: String::with_capacity(max_length),
            alternate: String::with_capacity(max_length),
            max_length,
        }
    }

    fn append_char(&mut self, value: char) {
        self.append_primary_char(value);
        self.append_alternate_char(value);
    }

    fn append_char2(&mut self, primary: char, alternate: char) {
        self.append_primary_char(primary);
        self.append_alternate_char(alternate);
    }

    fn append_str(&mut self, value: &str) {
        self.append_primary_str(value);
        self.append_alternate_str(value);
    }

    fn append_str2(&mut self, primary: &str, alternate: &str) {
        self.append_primary_str(primary);
        self.append_alternate_str(alternate);
    }

    fn append_primary_char(&mut self, value: char) {
        if self.primary.len() < self.max_length {
            self.primary.push(value);
        }
    }

    fn append_alternate_char(&mut self, value: char) {
        if self.alternate.len() < self.max_length {
            self.alternate.push(value);
        }
    }

    fn append_primary_str(&mut self, value: &str) {
        let add = self.max_length - self.primary.len();
        if value.len() <= add {
            self.primary.push_str(value);
        } else {
            self.primary.push_str(&value[..add]);
        }
    }

    fn append_alternate_str(&mut self, value: &str) {
        let add = self.max_length - self.alternate.len();
        if value.len() <= add {
            self.alternate.push_str(value);
        } else {
            self.alternate.push_str(&value[..add]);
        }
    }

    fn is_complete(&self) -> bool {
        self.primary.len() >= self.max_length && self.alternate.len() >= self.max_length
    }
}

/// Encodes words into primary and alternate Double Metaphone codes, Commons
/// Codec's `DoubleMetaphone`.
///
/// Double Metaphone produces two encodings: the primary, most likely
/// pronunciation, and an alternate for names that can be pronounced two ways.
/// The code is truncated to [`max_code_len`](Self::max_code_len) characters,
/// four by default.
#[derive(Clone, Copy, Debug)]
pub struct DoubleMetaphone {
    max_code_len: usize,
}

impl Default for DoubleMetaphone {
    fn default() -> Self {
        DoubleMetaphone::new()
    }
}

impl DoubleMetaphone {
    /// Creates an encoder capped at four characters, Commons Codec's
    /// no-argument constructor.
    pub const fn new() -> Self {
        DoubleMetaphone { max_code_len: 4 }
    }

    /// Creates an encoder capped at `max_code_len` characters.
    pub const fn with_max_code_len(max_code_len: usize) -> Self {
        DoubleMetaphone { max_code_len }
    }

    /// The maximum code length, Commons Codec's `getMaxCodeLen`.
    pub const fn max_code_len(&self) -> usize {
        self.max_code_len
    }

    /// Sets the maximum code length, Commons Codec's `setMaxCodeLen`.
    pub fn set_max_code_len(&mut self, max_code_len: usize) {
        self.max_code_len = max_code_len;
    }

    /// The primary code for `value`, Commons Codec's `doubleMetaphone`.
    ///
    /// Returns `None` when `value` trims to nothing, matching Commons Codec's
    /// `null` for empty input.
    pub fn double_metaphone(&self, value: &str) -> Option<String> {
        self.double_metaphone_with(value, false)
    }

    /// The code for `value`, choosing the alternate encoding when `alternate`
    /// is set, Commons Codec's `doubleMetaphone(String, boolean)`.
    pub fn double_metaphone_with(&self, value: &str, alternate: bool) -> Option<String> {
        let value = clean_input(value)?;
        let value: Vec<char> = value.chars().collect();

        let slavo_germanic = is_slavo_germanic(&value);
        let mut index: i32 = if is_silent_start(&value) { 1 } else { 0 };
        let mut result = DoubleMetaphoneResult::new(self.max_code_len);
        let len = value.len() as i32;

        while !result.is_complete() && index < len {
            index = match char_at(&value, index) {
                'A' | 'E' | 'I' | 'O' | 'U' | 'Y' => handle_aeiouy(&mut result, index),
                'B' => {
                    result.append_char('P');
                    if char_at(&value, index + 1) == 'B' {
                        index + 2
                    } else {
                        index + 1
                    }
                }
                '\u{00C7}' => {
                    result.append_char('S'); // C with a cedilla
                    index + 1
                }
                'C' => handle_c(&value, &mut result, index),
                'D' => handle_d(&value, &mut result, index),
                'F' => {
                    result.append_char('F');
                    if char_at(&value, index + 1) == 'F' {
                        index + 2
                    } else {
                        index + 1
                    }
                }
                'G' => handle_g(&value, &mut result, index, slavo_germanic),
                'H' => handle_h(&value, &mut result, index),
                'J' => handle_j(&value, &mut result, index, slavo_germanic),
                'K' => {
                    result.append_char('K');
                    if char_at(&value, index + 1) == 'K' {
                        index + 2
                    } else {
                        index + 1
                    }
                }
                'L' => handle_l(&value, &mut result, index),
                'M' => {
                    result.append_char('M');
                    if condition_m0(&value, index) {
                        index + 2
                    } else {
                        index + 1
                    }
                }
                'N' => {
                    result.append_char('N');
                    if char_at(&value, index + 1) == 'N' {
                        index + 2
                    } else {
                        index + 1
                    }
                }
                '\u{00D1}' => {
                    result.append_char('N'); // N with a tilde
                    index + 1
                }
                'P' => handle_p(&value, &mut result, index),
                'Q' => {
                    result.append_char('K');
                    if char_at(&value, index + 1) == 'Q' {
                        index + 2
                    } else {
                        index + 1
                    }
                }
                'R' => handle_r(&value, &mut result, index, slavo_germanic),
                'S' => handle_s(&value, &mut result, index, slavo_germanic),
                'T' => handle_t(&value, &mut result, index),
                'V' => {
                    result.append_char('F');
                    if char_at(&value, index + 1) == 'V' {
                        index + 2
                    } else {
                        index + 1
                    }
                }
                'W' => handle_w(&value, &mut result, index),
                'X' => handle_x(&value, &mut result, index),
                'Z' => handle_z(&value, &mut result, index, slavo_germanic),
                _ => index + 1,
            };
        }

        Some(if alternate {
            result.alternate
        } else {
            result.primary
        })
    }

    /// Whether two values share a code, Commons Codec's
    /// `isDoubleMetaphoneEqual`.
    pub fn is_double_metaphone_equal(&self, first: &str, second: &str) -> bool {
        self.is_double_metaphone_equal_with(first, second, false)
    }

    /// Whether two values share a code, choosing the alternate encoding when
    /// `alternate` is set, Commons Codec's
    /// `isDoubleMetaphoneEqual(String, String, boolean)`.
    pub fn is_double_metaphone_equal_with(
        &self,
        first: &str,
        second: &str,
        alternate: bool,
    ) -> bool {
        self.double_metaphone_with(first, alternate)
            == self.double_metaphone_with(second, alternate)
    }
}

/// Trims `input` and uppercases it, stopping at empty, Commons Codec's
/// `cleanInput`.
///
/// The trim drops characters up to and including a space, matching Java's
/// `String.trim` rather than Rust's Unicode whitespace.
fn clean_input(input: &str) -> Option<String> {
    let trimmed = input.trim_matches(|c: char| c <= ' ');
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_uppercase())
}

/// The character at `index`, or `\0` when out of range, Commons Codec's
/// `charAt`.
fn char_at(value: &[char], index: i32) -> char {
    if index < 0 || index as usize >= value.len() {
        '\0'
    } else {
        value[index as usize]
    }
}

/// Whether the `length` characters at `start` equal any criterion, Commons
/// Codec's `contains`.
fn contains(value: &[char], start: i32, length: usize, criteria: &[&str]) -> bool {
    if start < 0 {
        return false;
    }
    let start = start as usize;
    if start + length > value.len() {
        return false;
    }
    let slice = &value[start..start + length];
    criteria
        .iter()
        .any(|candidate| candidate.chars().eq(slice.iter().copied()))
}

/// Whether `needle` occurs anywhere in `value`, Java's `String.contains`.
fn contains_anywhere(value: &[char], needle: &str) -> bool {
    let needle: Vec<char> = needle.chars().collect();
    needle.len() <= value.len() && value.windows(needle.len()).any(|window| window == needle)
}

/// Whether `value` contains a slavo-germanic marker, Commons Codec's
/// `isSlavoGermanic`.
fn is_slavo_germanic(value: &[char]) -> bool {
    value.contains(&'W')
        || value.contains(&'K')
        || contains_anywhere(value, "CZ")
        || contains_anywhere(value, "WITZ")
}

/// Whether `value` starts with a silent letter, Commons Codec's
/// `isSilentStart`.
fn is_silent_start(value: &[char]) -> bool {
    SILENT_START.iter().any(|prefix| {
        let prefix: Vec<char> = prefix.chars().collect();
        value.len() >= prefix.len() && value[..prefix.len()] == prefix[..]
    })
}

/// Whether `ch` is a vowel, Commons Codec's `isVowel`.
fn is_vowel(ch: char) -> bool {
    VOWELS.contains(ch)
}

/// Complex condition 0 for 'C', Commons Codec's `conditionC0`.
fn condition_c0(value: &[char], index: i32) -> bool {
    if contains(value, index, 4, &["CHIA"]) {
        return true;
    }
    if index <= 1 {
        return false;
    }
    if is_vowel(char_at(value, index - 2)) {
        return false;
    }
    if !contains(value, index - 1, 3, &["ACH"]) {
        return false;
    }
    let c = char_at(value, index + 2);
    c != 'I' && c != 'E' || contains(value, index - 2, 6, &["BACHER", "MACHER"])
}

/// Complex condition 0 for 'CH', Commons Codec's `conditionCH0`.
fn condition_ch0(value: &[char], index: i32) -> bool {
    if index != 0 {
        return false;
    }
    if !contains(value, index + 1, 5, &["HARAC", "HARIS"])
        && !contains(value, index + 1, 3, &["HOR", "HYM", "HIA", "HEM"])
    {
        return false;
    }
    !contains(value, 0, 5, &["CHORE"])
}

/// Complex condition 1 for 'CH', Commons Codec's `conditionCH1`.
fn condition_ch1(value: &[char], index: i32) -> bool {
    contains(value, 0, 4, &["VAN ", "VON "])
        || contains(value, 0, 3, &["SCH"])
        || contains(value, index - 2, 6, &["ORCHES", "ARCHIT", "ORCHID"])
        || contains(value, index + 2, 1, &["T", "S"])
        || (contains(value, index - 1, 1, &["A", "O", "U", "E"]) || index == 0)
            && (contains(value, index + 2, 1, L_R_N_M_B_H_F_V_W_SPACE)
                || index + 1 == value.len() as i32 - 1)
}

/// Complex condition 0 for 'L', Commons Codec's `conditionL0`.
fn condition_l0(value: &[char], index: i32) -> bool {
    if index == value.len() as i32 - 3 && contains(value, index - 1, 4, &["ILLO", "ILLA", "ALLE"]) {
        return true;
    }
    (contains(value, value.len() as i32 - 2, 2, &["AS", "OS"])
        || contains(value, value.len() as i32 - 1, 1, &["A", "O"]))
        && contains(value, index - 1, 4, &["ALLE"])
}

/// Complex condition 0 for 'M', Commons Codec's `conditionM0`.
fn condition_m0(value: &[char], index: i32) -> bool {
    if char_at(value, index + 1) == 'M' {
        return true;
    }
    contains(value, index - 1, 3, &["UMB"])
        && (index + 1 == value.len() as i32 - 1 || contains(value, index + 2, 2, &["ER"]))
}

/// Handles 'A', 'E', 'I', 'O', 'U' and 'Y', Commons Codec's `handleAEIOUY`.
fn handle_aeiouy(result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if index == 0 {
        result.append_char('A');
    }
    index + 1
}

/// Handles 'C', Commons Codec's `handleC`.
fn handle_c(value: &[char], result: &mut DoubleMetaphoneResult, mut index: i32) -> i32 {
    if condition_c0(value, index) {
        result.append_char('K');
        index += 2;
    } else if index == 0 && contains(value, index, 6, &["CAESAR"]) {
        result.append_char('S');
        index += 2;
    } else if contains(value, index, 2, &["CH"]) {
        index = handle_ch(value, result, index);
    } else if contains(value, index, 2, &["CZ"]) && !contains(value, index - 2, 4, &["WICZ"]) {
        result.append_char2('S', 'X'); // Czerny
        index += 2;
    } else if contains(value, index + 1, 3, &["CIA"]) {
        result.append_char('X'); // focaccia
        index += 3;
    } else if contains(value, index, 2, &["CC"]) && !(index == 1 && char_at(value, 0) == 'M') {
        return handle_cc(value, result, index);
    } else if contains(value, index, 2, &["CK", "CG", "CQ"]) {
        result.append_char('K');
        index += 2;
    } else if contains(value, index, 2, &["CI", "CE", "CY"]) {
        if contains(value, index, 3, &["CIO", "CIE", "CIA"]) {
            result.append_char2('S', 'X');
        } else {
            result.append_char('S');
        }
        index += 2;
    } else {
        result.append_char('K');
        if contains(value, index + 1, 2, &[" C", " Q", " G"]) {
            index += 3; // Mac Caffrey, Mac Gregor
        } else if contains(value, index + 1, 1, &["C", "K", "Q"])
            && !contains(value, index + 1, 2, &["CE", "CI"])
        {
            index += 2;
        } else {
            index += 1;
        }
    }
    index
}

/// Handles 'CC', Commons Codec's `handleCC`.
fn handle_cc(value: &[char], result: &mut DoubleMetaphoneResult, mut index: i32) -> i32 {
    if contains(value, index + 2, 1, &["I", "E", "H"]) && !contains(value, index + 2, 2, &["HU"]) {
        if index == 1 && char_at(value, index - 1) == 'A'
            || contains(value, index - 1, 5, &["UCCEE", "UCCES"])
        {
            result.append_str("KS"); // accident, accede, succeed
        } else {
            result.append_char('X'); // bacci, bertucci
        }
        index += 3;
    } else {
        result.append_char('K');
        index += 2;
    }
    index
}

/// Handles 'CH', Commons Codec's `handleCH`.
fn handle_ch(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if index > 0 && contains(value, index, 4, &["CHAE"]) {
        result.append_char2('K', 'X'); // Michael
        return index + 2;
    }
    if condition_ch0(value, index) {
        result.append_char('K'); // chemistry, chorus
        return index + 2;
    }
    if condition_ch1(value, index) {
        result.append_char('K');
        return index + 2;
    }
    if index > 0 {
        if contains(value, 0, 2, &["MC"]) {
            result.append_char('K');
        } else {
            result.append_char2('X', 'K');
        }
    } else {
        result.append_char('X');
    }
    index + 2
}

/// Handles 'D', Commons Codec's `handleD`.
fn handle_d(value: &[char], result: &mut DoubleMetaphoneResult, mut index: i32) -> i32 {
    if contains(value, index, 2, &["DG"]) {
        if contains(value, index + 2, 1, &["I", "E", "Y"]) {
            result.append_char('J'); // Edge
            index += 3;
        } else {
            result.append_str("TK"); // Edgar
            index += 2;
        }
    } else if contains(value, index, 2, &["DT", "DD"]) {
        result.append_char('T');
        index += 2;
    } else {
        result.append_char('T');
        index += 1;
    }
    index
}

/// Handles 'G', Commons Codec's `handleG`.
fn handle_g(
    value: &[char],
    result: &mut DoubleMetaphoneResult,
    mut index: i32,
    slavo_germanic: bool,
) -> i32 {
    if char_at(value, index + 1) == 'H' {
        return handle_gh(value, result, index);
    }
    if char_at(value, index + 1) == 'N' {
        if index == 1 && is_vowel(char_at(value, 0)) && !slavo_germanic {
            result.append_str2("KN", "N");
        } else if !contains(value, index + 2, 2, &["EY"])
            && char_at(value, index + 1) != 'Y'
            && !slavo_germanic
        {
            result.append_str2("N", "KN");
        } else {
            result.append_str("KN");
        }
        return index + 2;
    }
    if contains(value, index + 1, 2, &["LI"]) && !slavo_germanic {
        result.append_str2("KL", "L");
        return index + 2;
    }
    if index == 0
        && (char_at(value, index + 1) == 'Y'
            || contains(value, index + 1, 2, ES_EP_EB_EL_EY_IB_IL_IN_IE_EI_ER))
    {
        result.append_char2('K', 'J'); // -ges-, -gep-, -gel-, -gie- at start
        return index + 2;
    }
    if (contains(value, index + 1, 2, &["ER"]) || char_at(value, index + 1) == 'Y')
        && !contains(value, 0, 6, &["DANGER", "RANGER", "MANGER"])
        && !contains(value, index - 1, 1, &["E", "I"])
        && !contains(value, index - 1, 3, &["RGY", "OGY"])
    {
        result.append_char2('K', 'J'); // -ger-, -gy-
        return index + 2;
    }
    if contains(value, index + 1, 1, &["E", "I", "Y"])
        || contains(value, index - 1, 4, &["AGGI", "OGGI"])
    {
        if contains(value, 0, 4, &["VAN ", "VON "])
            || contains(value, 0, 3, &["SCH"])
            || contains(value, index + 1, 2, &["ET"])
        {
            result.append_char('K'); // obvious germanic
        } else if contains(value, index + 1, 3, &["IER"]) {
            result.append_char('J');
        } else {
            result.append_char2('J', 'K'); // Italian biaggi
        }
        return index + 2;
    }
    if char_at(value, index + 1) == 'G' {
        index += 2;
    } else {
        index += 1;
    }
    result.append_char('K');
    index
}

/// Handles 'GH', Commons Codec's `handleGH`.
fn handle_gh(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if index > 0 && !is_vowel(char_at(value, index - 1)) {
        result.append_char('K');
        return index + 2;
    }
    if index == 0 {
        if char_at(value, index + 2) == 'I' {
            result.append_char('J');
        } else {
            result.append_char('K');
        }
        return index + 2;
    }
    // Parker's rule (with some refinements) - "hugh".
    if index > 1 && contains(value, index - 2, 1, &["B", "H", "D"])
        || index > 2 && contains(value, index - 3, 1, &["B", "H", "D"])
        || index > 3 && contains(value, index - 4, 1, &["B", "H"])
    {
        return index + 2;
    }
    if index > 2
        && char_at(value, index - 1) == 'U'
        && contains(value, index - 3, 1, &["C", "G", "L", "R", "T"])
    {
        result.append_char('F'); // laugh, McLaughlin, cough, rough, tough
    } else if index > 0 && char_at(value, index - 1) != 'I' {
        result.append_char('K');
    }
    index + 2
}

/// Handles 'H', Commons Codec's `handleH`.
fn handle_h(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if (index == 0 || is_vowel(char_at(value, index - 1))) && is_vowel(char_at(value, index + 1)) {
        result.append_char('H');
        index + 2
    } else {
        index + 1
    }
}

/// Handles 'J', Commons Codec's `handleJ`.
fn handle_j(
    value: &[char],
    result: &mut DoubleMetaphoneResult,
    index: i32,
    slavo_germanic: bool,
) -> i32 {
    if contains(value, index, 4, &["JOSE"]) || contains(value, 0, 4, &["SAN "]) {
        if index == 0 && char_at(value, index + 4) == ' '
            || value.len() as i32 == 4
            || contains(value, 0, 4, &["SAN "])
        {
            result.append_char('H'); // Jose, San Jacinto
        } else {
            result.append_char2('J', 'H');
        }
        index + 1
    } else {
        if index == 0 && !contains(value, index, 4, &["JOSE"]) {
            result.append_char2('J', 'A');
        } else if is_vowel(char_at(value, index - 1))
            && !slavo_germanic
            && (char_at(value, index + 1) == 'A' || char_at(value, index + 1) == 'O')
        {
            result.append_char2('J', 'H');
        } else if index == value.len() as i32 - 1 {
            result.append_char2('J', ' ');
        } else if !contains(value, index + 1, 1, L_T_K_S_N_M_B_Z)
            && !contains(value, index - 1, 1, &["S", "K", "L"])
        {
            result.append_char('J');
        }
        if char_at(value, index + 1) == 'J' {
            index + 2
        } else {
            index + 1
        }
    }
}

/// Handles 'L', Commons Codec's `handleL`.
fn handle_l(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if char_at(value, index + 1) == 'L' {
        if condition_l0(value, index) {
            result.append_primary_char('L');
        } else {
            result.append_char('L');
        }
        index + 2
    } else {
        result.append_char('L');
        index + 1
    }
}

/// Handles 'P', Commons Codec's `handleP`.
fn handle_p(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if char_at(value, index + 1) == 'H' {
        result.append_char('F');
        index + 2
    } else {
        result.append_char('P');
        if contains(value, index + 1, 1, &["P", "B"]) {
            index + 2
        } else {
            index + 1
        }
    }
}

/// Handles 'R', Commons Codec's `handleR`.
fn handle_r(
    value: &[char],
    result: &mut DoubleMetaphoneResult,
    index: i32,
    slavo_germanic: bool,
) -> i32 {
    if index == value.len() as i32 - 1
        && !slavo_germanic
        && contains(value, index - 2, 2, &["IE"])
        && !contains(value, index - 4, 2, &["ME", "MA"])
    {
        result.append_alternate_char('R');
    } else {
        result.append_char('R');
    }
    if char_at(value, index + 1) == 'R' {
        index + 2
    } else {
        index + 1
    }
}

/// Handles 'S', Commons Codec's `handleS`.
fn handle_s(
    value: &[char],
    result: &mut DoubleMetaphoneResult,
    index: i32,
    slavo_germanic: bool,
) -> i32 {
    if contains(value, index - 1, 3, &["ISL", "YSL"]) {
        index + 1 // island, isle, carlisle, carlysle
    } else if index == 0 && contains(value, index, 5, &["SUGAR"]) {
        result.append_char2('X', 'S'); // sugar
        index + 1
    } else if contains(value, index, 2, &["SH"]) {
        if contains(value, index + 1, 4, &["HEIM", "HOEK", "HOLM", "HOLZ"]) {
            result.append_char('S'); // germanic
        } else {
            result.append_char('X');
        }
        index + 2
    } else if contains(value, index, 3, &["SIO", "SIA"]) || contains(value, index, 4, &["SIAN"]) {
        if slavo_germanic {
            result.append_char('S');
        } else {
            result.append_char2('S', 'X');
        }
        index + 3
    } else if index == 0 && contains(value, index + 1, 1, &["M", "N", "L", "W"])
        || contains(value, index + 1, 1, &["Z"])
    {
        result.append_char2('S', 'X'); // smith/schmidt, snider/schneider
        if contains(value, index + 1, 1, &["Z"]) {
            index + 2
        } else {
            index + 1
        }
    } else if contains(value, index, 2, &["SC"]) {
        handle_sc(value, result, index)
    } else {
        if index == value.len() as i32 - 1 && contains(value, index - 2, 2, &["AI", "OI"]) {
            result.append_alternate_char('S'); // resnais, artois
        } else {
            result.append_char('S');
        }
        if contains(value, index + 1, 1, &["S", "Z"]) {
            index + 2
        } else {
            index + 1
        }
    }
}

/// Handles 'SC', Commons Codec's `handleSC`.
fn handle_sc(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if char_at(value, index + 2) == 'H' {
        if contains(value, index + 3, 2, &["OO", "ER", "EN", "UY", "ED", "EM"]) {
            if contains(value, index + 3, 2, &["ER", "EN"]) {
                result.append_str2("X", "SK"); // schermerhorn, schenker
            } else {
                result.append_str("SK"); // school, schooner
            }
        } else if index == 0 && !is_vowel(char_at(value, 3)) && char_at(value, 3) != 'W' {
            result.append_char2('X', 'S');
        } else {
            result.append_char('X');
        }
    } else if contains(value, index + 2, 1, &["I", "E", "Y"]) {
        result.append_char('S');
    } else {
        result.append_str("SK");
    }
    index + 3
}

/// Handles 'T', Commons Codec's `handleT`.
fn handle_t(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if contains(value, index, 4, &["TION"]) || contains(value, index, 3, &["TIA", "TCH"]) {
        result.append_char('X');
        index + 3
    } else if contains(value, index, 2, &["TH"]) || contains(value, index, 3, &["TTH"]) {
        if contains(value, index + 2, 2, &["OM", "AM"])
            || contains(value, 0, 4, &["VAN ", "VON "])
            || contains(value, 0, 3, &["SCH"])
        {
            result.append_char('T'); // thomas, thames, germanic
        } else {
            result.append_char2('0', 'T');
        }
        index + 2
    } else {
        result.append_char('T');
        if contains(value, index + 1, 1, &["T", "D"]) {
            index + 2
        } else {
            index + 1
        }
    }
}

/// Handles 'W', Commons Codec's `handleW`.
fn handle_w(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if contains(value, index, 2, &["WR"]) {
        result.append_char('R');
        index + 2
    } else if index == 0
        && (is_vowel(char_at(value, index + 1)) || contains(value, index, 2, &["WH"]))
    {
        if is_vowel(char_at(value, index + 1)) {
            result.append_char2('A', 'F'); // Wasserman/Vasserman
        } else {
            result.append_char('A'); // Uomo/Womo
        }
        index + 1
    } else if index == value.len() as i32 - 1 && is_vowel(char_at(value, index - 1))
        || contains(value, index - 1, 5, &["EWSKI", "EWSKY", "OWSKI", "OWSKY"])
        || contains(value, 0, 3, &["SCH"])
    {
        result.append_alternate_char('F'); // Arnow/Arnoff
        index + 1
    } else if contains(value, index, 4, &["WICZ", "WITZ"]) {
        result.append_str2("TS", "FX"); // filipowicz
        index + 4
    } else {
        index + 1
    }
}

/// Handles 'X', Commons Codec's `handleX`.
fn handle_x(value: &[char], result: &mut DoubleMetaphoneResult, index: i32) -> i32 {
    if index == 0 {
        result.append_char('S');
        index + 1
    } else {
        if !(index == value.len() as i32 - 1
            && (contains(value, index - 3, 3, &["IAU", "EAU"])
                || contains(value, index - 2, 2, &["AU", "OU"])))
        {
            result.append_str("KS"); // French breaux
        }
        if contains(value, index + 1, 1, &["C", "X"]) {
            index + 2
        } else {
            index + 1
        }
    }
}

/// Handles 'Z', Commons Codec's `handleZ`.
fn handle_z(
    value: &[char],
    result: &mut DoubleMetaphoneResult,
    index: i32,
    slavo_germanic: bool,
) -> i32 {
    if char_at(value, index + 1) == 'H' {
        result.append_char('J'); // zhao, Zhang
        index + 2
    } else {
        if contains(value, index + 1, 2, &["ZO", "ZI", "ZA"])
            || slavo_germanic && index > 0 && char_at(value, index - 1) != 'T'
        {
            result.append_str2("S", "TS");
        } else {
            result.append_char('S');
        }
        if char_at(value, index + 1) == 'Z' {
            index + 2
        } else {
            index + 1
        }
    }
}

impl Encoder for DoubleMetaphone {
    fn encode(&self, value: &str) -> Result<String> {
        Ok(self.double_metaphone(value).unwrap_or_default())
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
    fn encodes_primary_and_alternate() {
        let dm = DoubleMetaphone::new();
        assert_eq!(dm.double_metaphone("Smith").unwrap(), "SM0");
        assert_eq!(dm.double_metaphone_with("Smith", true).unwrap(), "XMT");
        assert_eq!(dm.double_metaphone("Tymczak").unwrap(), "TMSK");
        assert_eq!(dm.double_metaphone("Wright").unwrap(), "RT");
    }

    #[test]
    fn empty_input_has_no_code() {
        let dm = DoubleMetaphone::new();
        assert_eq!(dm.double_metaphone(""), None);
        assert_eq!(dm.double_metaphone("   "), None);
        assert_eq!(Encoder::encode(&dm, "").unwrap(), "");
    }

    #[test]
    fn compare_and_configuration() {
        let dm = DoubleMetaphone::new();
        assert!(dm.is_double_metaphone_equal("Smith", "Smyth"));
        assert_eq!(dm.max_code_len(), 4);
        let long = DoubleMetaphone::with_max_code_len(8);
        assert_eq!(long.max_code_len(), 8);
        let mut dm = dm;
        dm.set_max_code_len(8);
        assert_eq!(dm.max_code_len(), 8);
    }
}
