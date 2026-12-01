//! KStem, Lucene's `org.apache.lucene.analysis.en.KStemmer` and `KStemFilter`.
//!
//! KStem is a dictionary-assisted English stemmer: it only strips an ending
//! when the stripped form is a real word, which keeps it conservative compared
//! with Porter. The dictionary (the head-word list plus four inline lists in
//! `KStemmer.java`) lives in [`data`], generated from Lucene's Java sources by
//! `tools/kstem/gen_data.sh`.
//!
//! The port keeps Lucene's shape — a mutable `word` buffer with the indices
//! `j` (end of the current stem) and `k` (end of the word), and a dictionary
//! whose entries carry either a direct root or an "exception" flag — because
//! the algorithm's branches depend on those exact indices.

mod data;

use std::collections::HashMap;
use std::sync::LazyLock;

use super::token_filter::TokenFilter;
use super::tokenizer::Token;
use data::{
    COUNTRY_NATIONALITY, DIRECT_CONFLATIONS, EXCEPTION_WORDS, KSTEM_DATA, PROPER_NOUNS,
    SUPPLEMENT_DICT,
};

/// The longest word KStem will consider, Lucene's `MaxWordLen`.
const MAX_WORD_LEN: i32 = 50;

/// A dictionary entry, Lucene's inner `DictEntry`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DictEntry {
    /// An exception word: never stem it further.
    exception: bool,
    /// The direct root, or `None` when the word is a stem in its own right.
    root: Option<&'static str>,
}

/// The KStem dictionary, built once from the static word lists.
static DICT: LazyLock<HashMap<&'static str, DictEntry>> = LazyLock::new(build_dict);

fn build_dict() -> HashMap<&'static str, DictEntry> {
    let mut dict = HashMap::with_capacity(28_000);
    // Later lists keep the first entry seen, so the exception/conflation lists
    // win over the plain head words, mirroring Lucene's `if (!containsKey)`.
    for &word in EXCEPTION_WORDS {
        dict.insert(
            word,
            DictEntry {
                exception: true,
                root: Some(word),
            },
        );
    }
    for &(from, to) in DIRECT_CONFLATIONS {
        dict.entry(from).or_insert(DictEntry {
            exception: false,
            root: Some(to),
        });
    }
    for &(from, to) in COUNTRY_NATIONALITY {
        dict.entry(from).or_insert(DictEntry {
            exception: false,
            root: Some(to),
        });
    }
    for &word in KSTEM_DATA {
        dict.entry(word).or_insert(DictEntry {
            exception: false,
            root: None,
        });
    }
    for &word in SUPPLEMENT_DICT {
        dict.entry(word).or_insert(DictEntry {
            exception: false,
            root: None,
        });
    }
    for &word in PROPER_NOUNS {
        dict.entry(word).or_insert(DictEntry {
            exception: false,
            root: None,
        });
    }
    dict
}

/// KStem's working state, Lucene's `KStemmer`.
///
/// One instance should be reused across the tokens of a stream: it carries the
/// mutable `word` buffer and the `j`/`k` cursors the algorithm threads through
/// every ending rule.
#[derive(Clone, Debug, Default)]
pub struct KStemmer {
    /// The word being stemmed, Lucene's `OpenStringBuilder word`.
    word: Vec<char>,
    /// Index of the final letter in the current stem.
    j: i32,
    /// Index of the final letter in the word; the length is `k + 1`.
    k: i32,
    /// The most recent dictionary hit, Lucene's `matchedEntry`.
    matched_entry: Option<DictEntry>,
    /// A direct root found for the whole word, Lucene's `result`.
    result: Option<&'static str>,
}

impl KStemmer {
    /// Creates an empty stemmer.
    pub fn new() -> Self {
        KStemmer::default()
    }

    /// Stems `term`, returning it unchanged when KStem has nothing to do.
    pub fn stem(&mut self, term: &str) -> String {
        let chars: Vec<char> = term.chars().collect();
        if self.stem_chars(&chars) {
            self.as_string()
        } else {
            term.to_string()
        }
    }

    /// The buffer as a string, Lucene's `asString`.
    fn as_string(&self) -> String {
        match self.result {
            Some(root) => root.to_string(),
            None => self.word.iter().collect(),
        }
    }

    // --- buffer helpers (Lucene's OpenStringBuilder) ---

    /// The current buffer length, Lucene's `word.length()`.
    fn len(&self) -> i32 {
        self.word.len() as i32
    }

    fn char_at(&self, index: i32) -> char {
        self.word[index as usize]
    }

    fn set_char_at(&mut self, index: i32, ch: char) {
        self.word[index as usize] = ch;
    }

    /// Truncates or `'\0'`-extends the buffer, Lucene's `setLength`.
    fn set_length(&mut self, len: i32) {
        self.word.resize(len.max(0) as usize, '\0');
    }

    /// Appends one character, Lucene's `unsafeWrite`.
    fn write(&mut self, ch: char) {
        self.word.push(ch);
    }

    /// Appends a string, Lucene's `append`.
    fn append(&mut self, s: &str) {
        self.word.extend(s.chars());
    }

    // --- scanning primitives ---

    /// The character before the final one, Lucene's `penultChar`.
    fn penult_char(&self) -> char {
        self.char_at(self.k - 1)
    }

    /// The length of the current stem, Lucene's `stemLength`.
    fn stem_length(&self) -> i32 {
        self.j + 1
    }

    /// Whether `index` is a consonant. `y` is a vowel unless it starts the word
    /// or follows a vowel, Lucene's `isCons`.
    fn is_cons(&self, index: i32) -> bool {
        let ch = self.char_at(index);
        if matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u') {
            return false;
        }
        if ch != 'y' || index == 0 {
            return true;
        }
        !self.is_cons(index - 1)
    }

    fn is_vowel(&self, index: i32) -> bool {
        !self.is_cons(index)
    }

    /// Whether the word ends in the two/three/four characters `a..`, setting
    /// `j` to the index before the suffix.
    fn ends_in2(&mut self, a: char, b: char) -> bool {
        if 2 > self.k {
            return false;
        }
        if self.char_at(self.k - 1) == a && self.char_at(self.k) == b {
            self.j = self.k - 2;
            true
        } else {
            false
        }
    }

    fn ends_in3(&mut self, a: char, b: char, c: char) -> bool {
        if 3 > self.k {
            return false;
        }
        if self.char_at(self.k - 2) == a
            && self.char_at(self.k - 1) == b
            && self.char_at(self.k) == c
        {
            self.j = self.k - 3;
            true
        } else {
            false
        }
    }

    fn ends_in4(&mut self, a: char, b: char, c: char, d: char) -> bool {
        if 4 > self.k {
            return false;
        }
        if self.char_at(self.k - 3) == a
            && self.char_at(self.k - 2) == b
            && self.char_at(self.k - 1) == c
            && self.char_at(self.k) == d
        {
            self.j = self.k - 4;
            true
        } else {
            false
        }
    }

    /// Whether the word ends in `suffix`, Lucene's `endsIn(char[])`.
    fn ends_in_str(&mut self, suffix: &str) -> bool {
        let chars: Vec<char> = suffix.chars().collect();
        if chars.len() as i32 > self.k {
            return false;
        }
        let start = self.len() - chars.len() as i32;
        self.j = self.k;
        for (offset, &ch) in chars.iter().enumerate() {
            if ch != self.char_at(start + offset as i32) {
                return false;
            }
        }
        self.j = start - 1;
        true
    }

    /// Whether the word ends in a doubled consonant at `index`.
    fn double_c(&self, index: i32) -> bool {
        if index < 1 {
            return false;
        }
        if self.char_at(index) != self.char_at(index - 1) {
            return false;
        }
        self.is_cons(index)
    }

    /// Whether the stem contains a vowel, Lucene's `vowelInStem`.
    fn vowel_in_stem(&self) -> bool {
        for index in 0..self.stem_length() {
            if self.is_vowel(index) {
                return true;
            }
        }
        false
    }

    // --- dictionary access ---

    /// Looks the buffer up, caching a non-exception hit, Lucene's `lookup`.
    fn lookup(&mut self) -> bool {
        let key: String = self.word.iter().collect();
        self.matched_entry = DICT.get(key.as_str()).copied();
        self.matched_entry.is_some()
    }

    /// Looks the buffer up without overwriting an existing hit, Lucene's
    /// `wordInDict`.
    fn word_in_dict(&mut self) -> Option<DictEntry> {
        if let Some(entry) = self.matched_entry {
            return Some(entry);
        }
        let key: String = self.word.iter().collect();
        let entry = DICT.get(key.as_str()).copied();
        if let Some(found) = entry
            && !found.exception
        {
            self.matched_entry = Some(found);
        }
        entry
    }

    /// Whether the last lookup found anything, Lucene's `matched`.
    fn matched(&self) -> bool {
        self.matched_entry.is_some()
    }

    /// Replaces the suffix after `j` with `s`, Lucene's `setSuff`.
    fn set_suffix(&mut self, s: &str) {
        self.set_length(self.j + 1);
        for ch in s.chars() {
            self.write(ch);
        }
        self.k = self.j + s.chars().count() as i32;
    }

    /// The main entry point, Lucene's `stem(char[], int)`.
    fn stem_chars(&mut self, term: &[char]) -> bool {
        self.result = None;
        self.k = term.len() as i32 - 1;
        if self.k <= 1 || self.k >= MAX_WORD_LEN - 1 {
            return false;
        }

        // The dictionary's direct answers come first.
        let key: String = term.iter().collect();
        if let Some(entry) = DICT.get(key.as_str()) {
            if let Some(root) = entry.root {
                self.result = Some(root);
                return true;
            }
            return false;
        }

        self.word.clear();
        self.word.extend_from_slice(term);
        // Only lowercased ASCII letters are stemmed.
        if !self.word.iter().all(|&ch| ch.is_ascii_lowercase()) {
            return false;
        }

        self.matched_entry = None;
        self.derive_roots();

        if let Some(entry) = self.matched_entry {
            self.result = entry.root; // may be `None`: the buffer is the stem
        }
        true
    }

    /// Runs the ending rules in Lucene's order, stopping at the first rule whose
    /// result is a dictionary word.
    fn derive_roots(&mut self) {
        self.plural();
        if self.matched() {
            return;
        }
        self.past_tense();
        if self.matched() {
            return;
        }
        self.aspect();
        if self.matched() {
            return;
        }
        self.ity_endings();
        if self.matched() {
            return;
        }
        self.ness_endings();
        if self.matched() {
            return;
        }
        self.ion_endings();
        if self.matched() {
            return;
        }
        self.er_and_or_endings();
        if self.matched() {
            return;
        }
        self.ly_endings();
        if self.matched() {
            return;
        }
        self.al_endings();
        if self.matched() {
            return;
        }
        let _entry = self.word_in_dict();
        self.ive_endings();
        if self.matched() {
            return;
        }
        self.ize_endings();
        if self.matched() {
            return;
        }
        self.ment_endings();
        if self.matched() {
            return;
        }
        self.ble_endings();
        if self.matched() {
            return;
        }
        self.ism_endings();
        if self.matched() {
            return;
        }
        self.ic_endings();
        if self.matched() {
            return;
        }
        self.ncy_endings();
        if self.matched() {
            return;
        }
        self.nce_endings();
        self.matched();
    }

    /// Converts plurals to singular and `-ies` to `y`, Lucene's `plural`.
    fn plural(&mut self) {
        if self.char_at(self.k) != 's' {
            return;
        }
        if self.ends_in3('i', 'e', 's') {
            self.set_length(self.j + 3);
            self.k -= 1;
            if self.lookup() {
                return;
            }
            self.k += 1;
            self.write('s');
            self.set_suffix("y");
            self.lookup();
        } else if self.ends_in2('e', 's') {
            self.set_length(self.j + 2);
            self.k -= 1;
            let try_e =
                self.j > 0 && !(self.char_at(self.j) == 's' && self.char_at(self.j - 1) == 's');
            if try_e && self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.k -= 1;
            if self.lookup() {
                return;
            }
            self.write('e');
            self.k += 1;
            if !try_e {
                self.lookup();
            }
        } else if self.len() > 3 && self.penult_char() != 's' && !self.ends_in3('o', 'u', 's') {
            self.set_length(self.k);
            self.k -= 1;
            self.lookup();
        }
    }

    /// Converts past tense `-ed` to present and `-ied` to `y`, Lucene's
    /// `pastTense`.
    fn past_tense(&mut self) {
        if self.len() <= 4 {
            return;
        }
        if self.ends_in3('i', 'e', 'd') {
            self.set_length(self.j + 3);
            self.k -= 1;
            if self.lookup() {
                return;
            }
            self.k += 1;
            self.write('d');
            self.set_suffix("y");
            self.lookup();
            return;
        }
        if self.ends_in2('e', 'd') && self.vowel_in_stem() {
            self.set_length(self.j + 2);
            self.k = self.j + 1;
            if let Some(entry) = self.word_in_dict()
                && !entry.exception
            {
                return;
            }
            self.set_length(self.j + 1);
            self.k = self.j;
            if self.lookup() {
                return;
            }
            if self.double_c(self.k) {
                self.set_length(self.k);
                self.k -= 1;
                if self.lookup() {
                    return;
                }
                let ch = self.char_at(self.k);
                self.write(ch);
                self.k += 1;
                self.lookup();
                return;
            }
            if self.char_at(0) == 'u' && self.char_at(1) == 'n' {
                self.write('e');
                self.write('d');
                self.k += 2;
                return;
            }
            self.set_length(self.j + 1);
            self.write('e');
            self.k = self.j + 1;
        }
    }

    /// Handles `-ing`, Lucene's `aspect`.
    fn aspect(&mut self) {
        if self.len() <= 5 {
            return;
        }
        if self.ends_in3('i', 'n', 'g') && self.vowel_in_stem() {
            self.set_char_at(self.j + 1, 'e');
            self.set_length(self.j + 2);
            self.k = self.j + 1;
            if let Some(entry) = self.word_in_dict()
                && !entry.exception
            {
                return;
            }
            self.set_length(self.k);
            self.k -= 1;
            if self.lookup() {
                return;
            }
            if self.double_c(self.k) {
                self.k -= 1;
                self.set_length(self.k + 1);
                if self.lookup() {
                    return;
                }
                let ch = self.char_at(self.k);
                self.write(ch);
                self.k += 1;
                self.lookup();
                return;
            }
            if self.j > 0 && self.is_cons(self.j) && self.is_cons(self.j - 1) {
                self.k = self.j;
                self.set_length(self.k + 1);
                return;
            }
            self.set_length(self.j + 1);
            self.write('e');
            self.k = self.j + 1;
        }
    }

    /// Handles `-ity`, `-ability`, `-ibility`, `-ivity`, `-ality`, Lucene's
    /// `ityEndings`.
    fn ity_endings(&mut self) {
        let old_k = self.k;
        if !self.ends_in3('i', 't', 'y') {
            return;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
        if self.lookup() {
            return;
        }
        self.write('e');
        self.k = self.j + 1;
        if self.lookup() {
            return;
        }
        self.set_char_at(self.j + 1, 'i');
        self.append("ty");
        self.k = old_k;
        // -ability / -ibility are so productive they are accepted outright.
        if self.j > 0 && self.char_at(self.j - 1) == 'i' && self.char_at(self.j) == 'l' {
            self.set_length(self.j - 1);
            self.append("le");
            self.k = self.j;
            self.lookup();
            return;
        }
        if self.j > 0 && self.char_at(self.j - 1) == 'i' && self.char_at(self.j) == 'v' {
            self.set_length(self.j + 1);
            self.write('e');
            self.k = self.j + 1;
            self.lookup();
            return;
        }
        if self.j > 0 && self.char_at(self.j - 1) == 'a' && self.char_at(self.j) == 'l' {
            self.set_length(self.j + 1);
            self.k = self.j;
            self.lookup();
            return;
        }
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
    }

    /// Handles `-ness`, Lucene's `nessEndings`.
    fn ness_endings(&mut self) {
        if self.ends_in4('n', 'e', 's', 's') {
            self.set_length(self.j + 1);
            self.k = self.j;
            if self.char_at(self.j) == 'i' {
                self.set_char_at(self.j, 'y');
            }
            self.lookup();
        }
    }

    /// Handles `-ism`, Lucene's `ismEndings`.
    fn ism_endings(&mut self) {
        if self.ends_in3('i', 's', 'm') {
            self.set_length(self.j + 1);
            self.k = self.j;
            self.lookup();
        }
    }

    /// Handles `-ment`, Lucene's `mentEndings`.
    fn ment_endings(&mut self) {
        let old_k = self.k;
        if self.ends_in4('m', 'e', 'n', 't') {
            self.set_length(self.j + 1);
            self.k = self.j;
            if self.lookup() {
                return;
            }
            self.append("ment");
            self.k = old_k;
        }
    }

    /// Handles `-ize`, Lucene's `izeEndings`.
    fn ize_endings(&mut self) {
        let old_k = self.k;
        if !self.ends_in3('i', 'z', 'e') {
            return;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
        if self.lookup() {
            return;
        }
        self.write('i');
        if self.double_c(self.j) {
            self.set_length(self.j);
            self.k = self.j - 1;
            if self.lookup() {
                return;
            }
            let ch = self.char_at(self.j - 1);
            self.write(ch);
        }
        self.set_length(self.j + 1);
        self.write('e');
        self.k = self.j + 1;
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.append("ize");
        self.k = old_k;
    }

    /// Handles `-ency` and `-ancy`, Lucene's `ncyEndings`.
    fn ncy_endings(&mut self) {
        if !self.ends_in3('n', 'c', 'y') {
            return;
        }
        if !(self.char_at(self.j) == 'e' || self.char_at(self.j) == 'a') {
            return;
        }
        self.set_char_at(self.j + 2, 't');
        self.set_length(self.j + 3);
        self.k = self.j + 2;
        if self.lookup() {
            return;
        }
        self.set_char_at(self.j + 2, 'c');
        self.write('e');
        self.k = self.j + 3;
        self.lookup();
    }

    /// Handles `-ence` and `-ance`, Lucene's `nceEndings`.
    fn nce_endings(&mut self) {
        let old_k = self.k;
        if !self.ends_in3('n', 'c', 'e') {
            return;
        }
        let word_char = self.char_at(self.j);
        if !(word_char == 'e' || word_char == 'a') {
            return;
        }
        self.set_length(self.j);
        self.write('e');
        self.k = self.j;
        if self.lookup() {
            return;
        }
        self.set_length(self.j);
        self.k = self.j - 1;
        if self.lookup() {
            return;
        }
        self.write(word_char);
        self.append("nce");
        self.k = old_k;
    }

    /// Handles `-able` and `-ible`, Lucene's `bleEndings`.
    fn ble_endings(&mut self) {
        let old_k = self.k;
        if !self.ends_in3('b', 'l', 'e') {
            return;
        }
        if !(self.char_at(self.j) == 'a' || self.char_at(self.j) == 'i') {
            return;
        }
        let word_char = self.char_at(self.j);
        self.set_length(self.j);
        self.k = self.j - 1;
        if self.lookup() {
            return;
        }
        if self.double_c(self.k) {
            self.set_length(self.k);
            self.k -= 1;
            if self.lookup() {
                return;
            }
            self.k += 1;
            let ch = self.char_at(self.k - 1);
            self.write(ch);
        }
        self.set_length(self.j);
        self.write('e');
        self.k = self.j;
        if self.lookup() {
            return;
        }
        self.set_length(self.j);
        self.append("ate");
        self.k = self.j + 2;
        if self.lookup() {
            return;
        }
        self.set_length(self.j);
        self.write(word_char);
        self.append("ble");
        self.k = old_k;
    }

    /// Handles `-ic`, including the expansion to `-ical`, Lucene's `icEndings`.
    fn ic_endings(&mut self) {
        if !self.ends_in2('i', 'c') {
            return;
        }
        self.set_length(self.j + 3);
        self.append("al");
        self.k = self.j + 4;
        if self.lookup() {
            return;
        }
        self.set_char_at(self.j + 1, 'y');
        self.set_length(self.j + 2);
        self.k = self.j + 1;
        if self.lookup() {
            return;
        }
        self.set_char_at(self.j + 1, 'e');
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
        if self.lookup() {
            return;
        }
        self.append("ic");
        self.k = self.j + 2;
    }

    /// Handles `-ion`, `-ition`, `-ation`, `-ization`, `-ication`, Lucene's
    /// `ionEndings`.
    fn ion_endings(&mut self) {
        let old_k = self.k;
        if !self.ends_in3('i', 'o', 'n') {
            return;
        }
        if self.ends_in_str("ization") {
            self.set_length(self.j + 3);
            self.write('e');
            self.k = self.j + 3;
            self.lookup();
            return;
        }
        if self.ends_in_str("ition") {
            self.set_length(self.j + 1);
            self.write('e');
            self.k = self.j + 1;
            if self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.append("ition");
            self.k = old_k;
        } else if self.ends_in_str("ation") {
            self.set_length(self.j + 3);
            self.write('e');
            self.k = self.j + 3;
            if self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.write('e');
            self.k = self.j + 1;
            if self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.k = self.j;
            if self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.append("ation");
            self.k = old_k;
        }
        // -ication is tried after -ation so `complication` -> `complicate`.
        if self.ends_in_str("ication") {
            self.set_length(self.j + 1);
            self.write('y');
            self.k = self.j + 1;
            if self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.append("ication");
            self.k = old_k;
        }
        // The plain -ion case; the ending was already checked, so just set `j`.
        self.j = self.k - 3;
        self.set_length(self.j + 1);
        self.write('e');
        self.k = self.j + 1;
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.append("ion");
        self.k = old_k;
    }

    /// Handles `-er`, `-or`, `-ier`, `-eer`, `-izer`, Lucene's
    /// `erAndOrEndings`.
    fn er_and_or_endings(&mut self) {
        let old_k = self.k;
        if self.char_at(self.k) != 'r' {
            return;
        }
        if self.ends_in4('i', 'z', 'e', 'r') {
            self.set_length(self.j + 4);
            self.k = self.j + 3;
            self.lookup();
            return;
        }
        if self.ends_in2('e', 'r') || self.ends_in2('o', 'r') {
            let word_char = self.char_at(self.j + 1);
            if self.double_c(self.j) {
                self.set_length(self.j);
                self.k = self.j - 1;
                if self.lookup() {
                    return;
                }
                let ch = self.char_at(self.j - 1);
                self.write(ch);
            }
            if self.char_at(self.j) == 'i' {
                // An -ier ending becomes -y.
                self.set_char_at(self.j, 'y');
                self.set_length(self.j + 1);
                self.k = self.j;
                if self.lookup() {
                    return;
                }
                self.set_char_at(self.j, 'i');
                self.write('e');
            }
            if self.char_at(self.j) == 'e' {
                // -eer.
                self.set_length(self.j);
                self.k = self.j - 1;
                if self.lookup() {
                    return;
                }
                self.write('e');
            }
            self.set_length(self.j + 2);
            self.k = self.j + 1;
            if self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.k = self.j;
            if self.lookup() {
                return;
            }
            self.write('e');
            self.k = self.j + 1;
            if self.lookup() {
                return;
            }
            self.set_length(self.j + 1);
            self.write(word_char);
            self.write('r');
            self.k = old_k;
        }
    }

    /// Handles `-ly`, Lucene's `lyEndings`.
    fn ly_endings(&mut self) {
        let old_k = self.k;
        if !self.ends_in2('l', 'y') {
            return;
        }
        self.set_char_at(self.j + 2, 'e');
        if self.lookup() {
            return;
        }
        self.set_char_at(self.j + 2, 'y');
        self.set_length(self.j + 1);
        self.k = self.j;
        if self.lookup() {
            return;
        }
        // -ally always becomes -al.
        if self.j > 0 && self.char_at(self.j - 1) == 'a' && self.char_at(self.j) == 'l' {
            return;
        }
        self.append("ly");
        self.k = old_k;
        // -ably always becomes -able.
        if self.j > 0 && self.char_at(self.j - 1) == 'a' && self.char_at(self.j) == 'b' {
            self.set_char_at(self.j + 2, 'e');
            self.k = self.j + 2;
            return;
        }
        if self.char_at(self.j) == 'i' {
            self.set_length(self.j);
            self.write('y');
            self.k = self.j;
            if self.lookup() {
                return;
            }
            self.set_length(self.j);
            self.append("ily");
            self.k = old_k;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
    }

    /// Handles `-al`, `-ical`, `-ial`, Lucene's `alEndings`.
    fn al_endings(&mut self) {
        let old_k = self.k;
        if self.len() < 4 {
            return;
        }
        if !self.ends_in2('a', 'l') {
            return;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
        if self.lookup() {
            return;
        }
        if self.double_c(self.j) {
            self.set_length(self.j);
            self.k = self.j - 1;
            if self.lookup() {
                return;
            }
            let ch = self.char_at(self.j - 1);
            self.write(ch);
        }
        self.set_length(self.j + 1);
        self.write('e');
        self.k = self.j + 1;
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.append("um");
        self.k = self.j + 2;
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.append("al");
        self.k = old_k;
        if self.j > 0 && self.char_at(self.j - 1) == 'i' && self.char_at(self.j) == 'c' {
            self.set_length(self.j - 1);
            self.k = self.j - 2;
            if self.lookup() {
                return;
            }
            self.set_length(self.j - 1);
            self.write('y');
            self.k = self.j - 1;
            if self.lookup() {
                return;
            }
            self.set_length(self.j - 1);
            self.append("ic");
            self.k = self.j;
            self.lookup();
            return;
        }
        if self.char_at(self.j) == 'i' {
            // Some -ial endings are removed outright.
            self.set_length(self.j);
            self.k = self.j - 1;
            if self.lookup() {
                return;
            }
            self.append("ial");
            self.k = old_k;
            self.lookup();
        }
    }

    /// Handles `-ive` and `-ative`, Lucene's `iveEndings`.
    fn ive_endings(&mut self) {
        let old_k = self.k;
        if !self.ends_in3('i', 'v', 'e') {
            return;
        }
        self.set_length(self.j + 1);
        self.k = self.j;
        if self.lookup() {
            return;
        }
        self.write('e');
        self.k = self.j + 1;
        if self.lookup() {
            return;
        }
        self.set_length(self.j + 1);
        self.append("ive");
        if self.j > 0 && self.char_at(self.j - 1) == 'a' && self.char_at(self.j) == 't' {
            self.set_char_at(self.j - 1, 'e');
            self.set_length(self.j);
            self.k = self.j - 1;
            if self.lookup() {
                return;
            }
            self.set_length(self.j - 1);
            if self.lookup() {
                return;
            }
            self.append("ative");
            self.k = old_k;
        }
        // Try mapping -ive to -ion.
        self.set_char_at(self.j + 2, 'o');
        self.set_char_at(self.j + 3, 'n');
        if self.lookup() {
            return;
        }
        self.set_char_at(self.j + 2, 'v');
        self.set_char_at(self.j + 3, 'e');
        self.k = old_k;
    }
}

/// Applies [`KStemmer`] to every token, Lucene's `KStemFilter`.
///
/// A token already marked as a keyword (by
/// [`SetKeywordMarkerFilter`](super::token_filter::SetKeywordMarkerFilter)) is
/// left alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct KStemFilter;

impl KStemFilter {
    /// Creates a KStem filter.
    pub const fn new() -> Self {
        KStemFilter
    }
}

impl TokenFilter for KStemFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut stemmer = KStemmer::new();
        tokens
            .into_iter()
            .map(|mut token| {
                if !token.keyword {
                    token.term = stemmer.stem(&token.term);
                }
                token
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stem(term: &str) -> String {
        KStemmer::new().stem(term)
    }

    #[test]
    fn direct_conflations_map_to_their_root() {
        // These sit in `directConflations` / `countryNationality`.
        assert_eq!(stem("aeronautical"), "aeronautics");
        assert_eq!(stem("political"), "politics");
        assert_eq!(stem("italian"), "italy");
    }

    #[test]
    fn head_words_and_exceptions_are_left_alone() {
        assert_eq!(stem("cat"), "cat");
        assert_eq!(stem("book"), "book");
        // `bathe` is an exception: its plural-stripped form is not used.
        assert_eq!(stem("bathe"), "bathe");
    }

    #[test]
    fn non_alpha_and_short_words_are_not_stemmed() {
        assert_eq!(stem("a"), "a");
        assert_eq!(stem("to"), "to");
        assert_eq!(stem("WiFi"), "WiFi");
        assert_eq!(stem("co-op"), "co-op");
        assert_eq!(stem("123"), "123");
    }
}
