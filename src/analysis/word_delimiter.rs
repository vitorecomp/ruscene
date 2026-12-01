//! Word splitting on delimiter, case and numeric boundaries, Lucene's
//! `WordDelimiterIterator` and `WordDelimiterFilter`.
//!
//! The filter splits a token into subwords and optionally catenates runs of
//! them, e.g. `Wi-Fi` -> `Wi`, `Fi` and `PowerShot` -> `Power`, `Shot`. It is
//! meant to be used after a tokenizer that preserves intra-word delimiters such
//! as [`WhitespaceTokenizer`](super::tokenizer::WhitespaceTokenizer).
//!
//! # Adaptations from Lucene
//!
//! * Lucene iterates over a `char[]` (UTF-16 code units) and reports offsets as
//!   UTF-16 indices. This port iterates over code points and, because this
//!   port's [`Token`] offsets are UTF-8 byte offsets, converts a code-point
//!   index back to its byte offset before emitting a token.
//! * Lucene's `Character.getType` general-category lookup has no standard
//!   counterpart in Rust. [`char_type`] approximates it: case is taken from
//!   `char::is_uppercase`/`is_lowercase`, letters from `char::is_alphabetic`,
//!   numbers from `char::is_numeric`, and combining marks (which Lucene maps to
//!   `ALPHA`, so scripts such as Devanagari or Thai are not split mid-cluster)
//!   from the range table in [`is_combining_mark`].

use std::collections::BTreeSet;

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// The character is a lowercase letter.
pub const LOWER: u8 = 0x01;
/// The character is an uppercase letter.
pub const UPPER: u8 = 0x02;
/// The character is a digit.
pub const DIGIT: u8 = 0x04;
/// The character separates subwords (a delimiter).
pub const SUBWORD_DELIM: u8 = 0x08;
/// `LOWER | UPPER`, for testing.
pub const ALPHA: u8 = 0x03;
/// `LOWER | UPPER | DIGIT`, for testing.
pub const ALPHANUM: u8 = 0x07;

/// Sentinel for "iteration finished", Lucene's `WordDelimiterIterator.DONE`.
pub const DONE: i32 = -1;

/// Causes word parts to be generated: `PowerShot` -> `Power`, `Shot`.
pub const GENERATE_WORD_PARTS: u32 = 1;
/// Causes number parts to be generated: `500-42` -> `500`, `42`.
pub const GENERATE_NUMBER_PARTS: u32 = 2;
/// Catenates maximum runs of word parts: `wi-fi` -> `wifi`.
pub const CATENATE_WORDS: u32 = 4;
/// Catenates maximum runs of number parts: `500-42` -> `50042`.
pub const CATENATE_NUMBERS: u32 = 8;
/// Catenates all subword parts: `wi-fi-4000` -> `wifi4000`.
pub const CATENATE_ALL: u32 = 16;
/// Preserves the original word and adds it to the subword list.
pub const PRESERVE_ORIGINAL: u32 = 32;
/// Splits on case transitions: `PowerShot` -> `Power`, `Shot`.
pub const SPLIT_ON_CASE_CHANGE: u32 = 64;
/// Splits on letter/number transitions: `j2se` -> `j`, `2`, `se`.
pub const SPLIT_ON_NUMERICS: u32 = 128;
/// Removes a trailing `'s` from each subword: `O'Neil's` -> `O`, `Neil`.
pub const STEM_ENGLISH_POSSESSIVE: u32 = 256;
/// Suppresses processing of tokens carrying the keyword attribute.
pub const IGNORE_KEYWORDS: u32 = 512;

/// Builds Lucene's `DEFAULT_WORD_DELIM_TABLE`: the type of every code point
/// below 256, following `Character.isLowerCase`/`isUpperCase`/`isDigit` and
/// falling back to [`SUBWORD_DELIM`].
pub fn default_word_delim_table() -> [u8; 256] {
    let mut table = [SUBWORD_DELIM; 256];
    for (index, slot) in table.iter_mut().enumerate() {
        let ch = char::from_u32(index as u32).expect("index below 256 is a char");
        *slot = if ch.is_lowercase() {
            LOWER
        } else if ch.is_uppercase() {
            UPPER
        } else if ch.is_ascii_digit() {
            DIGIT
        } else {
            SUBWORD_DELIM
        };
    }
    table
}

/// Approximates `Character.getType` for a code point Lucene would classify as a
/// combining mark (`Mn`, `Mc` or `Me`), which Lucene maps to [`ALPHA`].
///
/// Rust's standard library does not expose Unicode general categories, so this
/// covers the combining-mark ranges of the scripts an analyzer is realistically
/// used with. A mark outside these ranges is classified as [`SUBWORD_DELIM`],
/// which can split a cluster Lucene would keep together.
fn is_combining_mark(ch: char) -> bool {
    const RANGES: &[(u32, u32)] = &[
        (0x0300, 0x036F), // Combining Diacritical Marks
        (0x0483, 0x0489), // Cyrillic
        (0x0591, 0x05C7), // Hebrew
        (0x0610, 0x061A), // Arabic
        (0x064B, 0x065F),
        (0x0670, 0x0670),
        (0x06D6, 0x06DC),
        (0x06DF, 0x06E4),
        (0x06E7, 0x06E8),
        (0x06EA, 0x06ED),
        (0x0711, 0x0711), // Syriac
        (0x0730, 0x074A),
        (0x07A6, 0x07B0), // Thaana
        (0x0900, 0x0903), // Devanagari
        (0x093A, 0x093C),
        (0x093E, 0x094F),
        (0x0951, 0x0957),
        (0x0962, 0x0963),
        (0x0981, 0x0983), // Bengali
        (0x09BC, 0x09BC),
        (0x09BE, 0x09CD),
        (0x0A01, 0x0A03), // Gurmukhi
        (0x0A3C, 0x0A3C),
        (0x0A3E, 0x0A4D),
        (0x0A81, 0x0A83), // Gujarati
        (0x0ABC, 0x0ABC),
        (0x0ABE, 0x0ACD),
        (0x0B01, 0x0B03), // Oriya
        (0x0B3C, 0x0B3C),
        (0x0B3E, 0x0B4D),
        (0x0B82, 0x0B82), // Tamil
        (0x0BBE, 0x0BCD),
        (0x0C00, 0x0C04), // Telugu
        (0x0C3E, 0x0C56),
        (0x0C81, 0x0C83), // Kannada
        (0x0CBC, 0x0CBC),
        (0x0CBE, 0x0CCD),
        (0x0D01, 0x0D03), // Malayalam
        (0x0D3E, 0x0D4D),
        (0x0D82, 0x0D83), // Sinhala
        (0x0DCA, 0x0DCA),
        (0x0DCF, 0x0DDF),
        (0x0E31, 0x0E31), // Thai
        (0x0E34, 0x0E3A),
        (0x0E47, 0x0E4E),
        (0x0EB1, 0x0EB1), // Lao
        (0x0EB4, 0x0EBC),
        (0x0EC8, 0x0ECD),
        (0x0F18, 0x0F19), // Tibetan
        (0x0F35, 0x0F35),
        (0x0F37, 0x0F37),
        (0x0F39, 0x0F39),
        (0x0F3E, 0x0F3F),
        (0x0F71, 0x0F84),
        (0x0F86, 0x0F87),
        (0x0F8D, 0x0FBC),
        (0x102B, 0x103E), // Myanmar
        (0x1056, 0x1059),
        (0x105E, 0x1060),
        (0x1AB0, 0x1AFF), // Combining Diacritical Marks Extended
        (0x1DC0, 0x1DFF), // Combining Diacritical Marks Supplement
        (0x20D0, 0x20F0), // Combining Diacritical Marks for Symbols
        (0xFE00, 0xFE0F), // Variation Selectors
        (0xFE20, 0xFE2F), // Combining Half Marks
    ];
    let code = ch as u32;
    RANGES.iter().any(|&(lo, hi)| code >= lo && code <= hi)
}

/// Classifies a code point that is not covered by the 256-entry table,
/// approximating `WordDelimiterIterator.getType`.
pub fn char_type_of(ch: char) -> u8 {
    if ch.is_uppercase() {
        UPPER
    } else if ch.is_lowercase() {
        LOWER
    } else if ch.is_alphabetic() || is_combining_mark(ch) {
        ALPHA
    } else if ch.is_numeric() {
        DIGIT
    } else {
        SUBWORD_DELIM
    }
}

/// Whether `word_type` includes [`ALPHA`].
pub fn is_alpha(word_type: u8) -> bool {
    (word_type & ALPHA) != 0
}

/// Whether `word_type` includes [`DIGIT`].
pub fn is_digit(word_type: u8) -> bool {
    (word_type & DIGIT) != 0
}

/// Whether `word_type` includes [`SUBWORD_DELIM`].
pub fn is_subword_delim(word_type: u8) -> bool {
    (word_type & SUBWORD_DELIM) != 0
}

/// Whether `word_type` includes [`UPPER`].
pub fn is_upper(word_type: u8) -> bool {
    (word_type & UPPER) != 0
}

/// Iterates over the subwords of a token, Lucene's `WordDelimiterIterator`.
#[derive(Clone, Debug)]
pub struct WordDelimiterIterator {
    char_type_table: [u8; 256],
    split_on_case_change: bool,
    split_on_numerics: bool,
    stem_english_possessive: bool,
    text: Vec<char>,
    length: i32,
    /// Start of the text, excluding leading delimiters.
    start_bounds: i32,
    /// End of the text, excluding trailing delimiters.
    end_bounds: i32,
    /// Beginning of the current subword.
    current: i32,
    /// End of the current subword, or [`DONE`].
    end: i32,
    has_final_possessive: bool,
    skip_possessive: bool,
}

impl WordDelimiterIterator {
    /// Creates an iterator over the subwords of `text`.
    pub fn new(
        text: Vec<char>,
        split_on_case_change: bool,
        split_on_numerics: bool,
        stem_english_possessive: bool,
    ) -> Self {
        let mut iterator = WordDelimiterIterator {
            char_type_table: default_word_delim_table(),
            split_on_case_change,
            split_on_numerics,
            stem_english_possessive,
            text,
            length: 0,
            start_bounds: 0,
            end_bounds: 0,
            current: 0,
            end: 0,
            has_final_possessive: false,
            skip_possessive: false,
        };
        iterator.reset_text();
        iterator
    }

    /// Resets the iterator state for the current text.
    fn reset_text(&mut self) {
        self.length = self.text.len() as i32;
        self.end_bounds = self.length;
        self.current = 0;
        self.start_bounds = 0;
        self.end = 0;
        self.skip_possessive = false;
        self.has_final_possessive = false;
        self.set_bounds();
    }

    /// Replaces the text and resets all state, Lucene's `setText`.
    pub fn set_text(&mut self, text: Vec<char>) {
        self.text = text;
        self.reset_text();
    }

    /// The current subword's start index.
    pub fn current(&self) -> i32 {
        self.current
    }

    /// The current subword's end index, or [`DONE`].
    pub fn end(&self) -> i32 {
        self.end
    }

    /// `true` once iteration is finished.
    pub fn is_done(&self) -> bool {
        self.end == DONE
    }

    /// The current subword, or `None` when iteration is finished.
    pub fn subword(&self) -> Option<&[char]> {
        if self.end == DONE {
            return None;
        }
        Some(&self.text[self.current as usize..self.end as usize])
    }

    /// Advances to the next subword, returning its end index or [`DONE`].
    pub fn next_subword(&mut self) -> i32 {
        self.current = self.end;
        if self.current == DONE {
            return DONE;
        }
        if self.skip_possessive {
            self.current += 2;
            self.skip_possessive = false;
        }
        let mut last_type = 0u8;
        while self.current < self.end_bounds {
            last_type = self.char_type(self.text[self.current as usize]);
            if !is_subword_delim(last_type) {
                break;
            }
            self.current += 1;
        }
        if self.current >= self.end_bounds {
            self.end = DONE;
            return self.end;
        }
        self.end = self.current + 1;
        while self.end < self.end_bounds {
            let word_type = self.char_type(self.text[self.end as usize]);
            if self.is_break(last_type, word_type) {
                break;
            }
            last_type = word_type;
            self.end += 1;
        }
        if self.end < self.end_bounds - 1 && self.ends_with_possessive(self.end + 2) {
            self.skip_possessive = true;
        }
        self.end
    }

    /// The type of the current subword (that of its first character), with
    /// [`LOWER`]/[`UPPER`] reported as [`ALPHA`], Lucene's `type()`.
    pub fn word_type(&self) -> u8 {
        if self.end == DONE {
            return 0;
        }
        match self.char_type(self.text[self.current as usize]) {
            LOWER | UPPER => ALPHA,
            other => other,
        }
    }

    /// Whether the transition from `last_type` to `word_type` is a break.
    fn is_break(&self, last_type: u8, word_type: u8) -> bool {
        if (word_type & last_type) != 0 {
            return false;
        }
        if !self.split_on_case_change && is_alpha(last_type) && is_alpha(word_type) {
            // ALPHA -> ALPHA: never a break when case is ignored.
            return false;
        } else if is_upper(last_type) && is_alpha(word_type) {
            // UPPER -> letter: a new subword is not started.
            return false;
        } else if !self.split_on_numerics
            && ((is_alpha(last_type) && is_digit(word_type))
                || (is_digit(last_type) && is_alpha(word_type)))
        {
            // ALPHA -> DIGIT, DIGIT -> ALPHA: never a break when numerics are
            // ignored.
            return false;
        }
        true
    }

    /// Whether the current iteration covers the whole (delimiter-trimmed)
    /// word, Lucene's `isSingleWord`.
    pub fn is_single_word(&self) -> bool {
        if self.has_final_possessive {
            self.current == self.start_bounds && self.end == self.end_bounds - 2
        } else {
            self.current == self.start_bounds && self.end == self.end_bounds
        }
    }

    /// Trims leading and trailing delimiters from the bounds, noting a final
    /// possessive without removing it yet.
    fn set_bounds(&mut self) {
        while self.start_bounds < self.length
            && is_subword_delim(self.char_type(self.text[self.start_bounds as usize]))
        {
            self.start_bounds += 1;
        }
        while self.end_bounds > self.start_bounds
            && is_subword_delim(self.char_type(self.text[(self.end_bounds - 1) as usize]))
        {
            self.end_bounds -= 1;
        }
        if self.ends_with_possessive(self.end_bounds) {
            self.has_final_possessive = true;
        }
        self.current = self.start_bounds;
    }

    /// Whether the text ending at `pos` is an English possessive to remove.
    fn ends_with_possessive(&self, pos: i32) -> bool {
        self.stem_english_possessive
            && pos > 2
            && self.text[(pos - 2) as usize] == '\''
            && matches!(self.text[(pos - 1) as usize], 's' | 'S')
            && is_alpha(self.char_type(self.text[(pos - 3) as usize]))
            && (pos == self.end_bounds || is_subword_delim(self.char_type(self.text[pos as usize])))
    }

    /// Replaces the character-type table used for code points below 256.
    pub fn set_char_type_table(&mut self, table: [u8; 256]) {
        self.char_type_table = table;
    }

    /// The type of `ch`, using the 256-entry table when possible.
    fn char_type(&self, ch: char) -> u8 {
        let code = ch as u32;
        if (code as usize) < self.char_type_table.len() {
            self.char_type_table[code as usize]
        } else {
            char_type_of(ch)
        }
    }
}

/// A run of subwords being catenated, Lucene's `WordDelimiterConcatenation`.
#[derive(Clone, Debug, Default)]
struct Concat {
    text: String,
    start_offset: usize,
    end_offset: usize,
    word_type: u8,
    subword_count: usize,
}

impl Concat {
    /// Whether the run holds no subwords.
    fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Appends `chars[from..to]`, counting one subword.
    fn append(&mut self, chars: &[char], from: usize, to: usize) {
        self.text.extend(&chars[from..to]);
        self.subword_count += 1;
    }

    /// Clears the run and its state.
    fn clear(&mut self) {
        self.text.clear();
        self.start_offset = 0;
        self.end_offset = 0;
        self.word_type = 0;
        self.subword_count = 0;
    }
}

/// The mutable state Lucene keeps in the `WordDelimiterFilter` fields while it
/// processes one input token.
struct WordState {
    saved_start_offset: usize,
    saved_end_offset: usize,
    saved_type: String,
    has_illegal_offsets: bool,
    has_output_token: bool,
    has_output_following_original: bool,
    accum_pos_inc: i32,
}

impl WordState {
    /// The position increment for a subword or concatenation, Lucene's
    /// `position()`.
    fn position(&mut self, inject: bool) -> i32 {
        let pos_inc = self.accum_pos_inc;
        if self.has_output_token {
            self.accum_pos_inc = 0;
            return if inject { 0 } else { pos_inc.max(1) };
        }
        self.has_output_token = true;
        if !self.has_output_following_original {
            self.has_output_following_original = true;
            return 0;
        }
        self.accum_pos_inc = 0;
        pos_inc.max(1)
    }

    /// Builds a token for the iterator's current subword, Lucene's
    /// `generatePart`.
    ///
    /// Returns the token and the position increment that goes with it.
    fn generate_part(
        &mut self,
        iterator: &WordDelimiterIterator,
        char_offsets: &[usize],
        chars: &[char],
        is_single_word: bool,
    ) -> (i32, Token) {
        let from = iterator.current() as usize;
        let to = iterator.end() as usize;
        let term: String = chars[from..to].iter().collect();
        let start_offset = self.saved_start_offset + char_offsets[from];
        let end_offset = self.saved_start_offset + char_offsets[to];
        let (start_offset, end_offset) = if self.has_illegal_offsets {
            if is_single_word && start_offset <= self.saved_end_offset {
                (start_offset, self.saved_end_offset)
            } else {
                (self.saved_start_offset, self.saved_end_offset)
            }
        } else {
            (start_offset, end_offset)
        };
        let pos_inc = self.position(false);
        let token = Token {
            term,
            start_offset,
            end_offset,
            token_type: self.saved_type.clone(),
            ..Token::default()
        };
        (pos_inc, token)
    }

    /// Appends the iterator's current subword to `concat`, Lucene's
    /// `concatenate`.
    fn concatenate(
        &mut self,
        concat: &mut Concat,
        iterator: &WordDelimiterIterator,
        char_offsets: &[usize],
        chars: &[char],
    ) {
        let from = iterator.current() as usize;
        let to = iterator.end() as usize;
        if concat.is_empty() {
            concat.start_offset = self.saved_start_offset + char_offsets[from];
        }
        concat.append(chars, from, to);
        concat.end_offset = self.saved_start_offset + char_offsets[to];
    }

    /// Builds a token for `concat`, Lucene's `WordDelimiterConcatenation.write`.
    fn write_concat(&mut self, concat: &Concat) -> (i32, Token) {
        let (start_offset, end_offset) = if self.has_illegal_offsets {
            (self.saved_start_offset, self.saved_end_offset)
        } else {
            (concat.start_offset, concat.end_offset)
        };
        let pos_inc = self.position(true);
        self.accum_pos_inc = 0;
        let token = Token {
            term: concat.text.clone(),
            start_offset,
            end_offset,
            token_type: self.saved_type.clone(),
            ..Token::default()
        };
        (pos_inc, token)
    }
}

/// Splits tokens into subwords and catenates selected runs, Lucene's
/// `WordDelimiterFilter`.
///
/// Enabled `SPLIT_*` bits break a token into subwords; `GENERATE_*` bits emit
/// the individual parts; `CATENATE_*` bits add combined runs; and
/// `PRESERVE_ORIGINAL` keeps the untouched token as well. Tokens listed in
/// [`prot_words`](Self::prot_words) are never split.
#[derive(Clone, Debug)]
pub struct WordDelimiterFilter {
    flags: u32,
    prot_words: BTreeSet<String>,
    char_type_table: [u8; 256],
}

impl WordDelimiterFilter {
    /// Creates a filter with the given configuration bits and no protected
    /// words.
    pub fn new(flags: u32) -> Self {
        WordDelimiterFilter {
            flags,
            prot_words: BTreeSet::new(),
            char_type_table: default_word_delim_table(),
        }
    }

    /// Sets the words that are never split.
    pub fn prot_words<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.prot_words = words.into_iter().map(Into::into).collect();
        self
    }

    /// Replaces the character-type table used for code points below 256.
    pub fn set_char_type_table(&mut self, table: [u8; 256]) {
        self.char_type_table = table;
    }

    /// Whether `flag` is set.
    fn has(&self, flag: u32) -> bool {
        (self.flags & flag) != 0
    }

    /// Whether a word of `word_type` should be catenated, Lucene's
    /// `shouldConcatenate`.
    fn should_concatenate(&self, word_type: u8) -> bool {
        (self.has(CATENATE_WORDS) && is_alpha(word_type))
            || (self.has(CATENATE_NUMBERS) && is_digit(word_type))
    }

    /// Whether a word of `word_type` should be emitted as its own part,
    /// Lucene's `shouldGenerateParts`.
    fn should_generate_parts(&self, word_type: u8) -> bool {
        (self.has(GENERATE_WORD_PARTS) && is_alpha(word_type))
            || (self.has(GENERATE_NUMBER_PARTS) && is_digit(word_type))
    }
}

/// Rewrites `term` into its code points plus a byte offset for every code-point
/// index (with a final entry for the end of the string).
fn char_offsets(term: &str) -> (Vec<char>, Vec<usize>) {
    let mut chars = Vec::new();
    let mut offsets = Vec::new();
    for (offset, ch) in term.char_indices() {
        chars.push(ch);
        offsets.push(offset);
    }
    offsets.push(term.len());
    (chars, offsets)
}

impl TokenFilter for WordDelimiterFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let base = tokens.first().map_or(0, |token| token.position);
        // Emitted tokens paired with their position increment, in emission
        // order; positions are derived afterwards by accumulating them.
        let mut emitted: Vec<(i32, Token)> = Vec::new();
        let mut accum_pos_inc = 0i32;
        let mut first = true;
        let mut previous_position: Option<i32> = None;

        for token in tokens {
            let increment = match previous_position {
                None => 1,
                Some(position) => token.position - position,
            };
            previous_position = Some(token.position);

            if self.has(IGNORE_KEYWORDS) && token.keyword {
                // Lucene returns an ignored keyword untouched and does not
                // accumulate its position increment or clear `first`.
                emit(&mut emitted, increment, token, &mut first);
                continue;
            }

            accum_pos_inc += increment;
            let (chars, offsets) = char_offsets(&token.term);
            let mut iterator = WordDelimiterIterator::new(
                Vec::new(),
                self.has(SPLIT_ON_CASE_CHANGE),
                self.has(SPLIT_ON_NUMERICS),
                self.has(STEM_ENGLISH_POSSESSIVE),
            );
            iterator.set_char_type_table(self.char_type_table);
            iterator.set_text(chars.clone());
            iterator.next_subword();

            let full_len = chars.len() as i32;
            if (iterator.current() == 0 && iterator.end() == full_len)
                || self.prot_words.contains(&token.term)
            {
                // A word of no delimiters, or a protected word: emit unchanged.
                if first && increment == 0 {
                    accum_pos_inc = accum_pos_inc.max(1);
                }
                emit(&mut emitted, accum_pos_inc, token, &mut first);
                accum_pos_inc = 0;
                continue;
            }

            if iterator.is_done() && !self.has(PRESERVE_ORIGINAL) {
                // A word made only of delimiters disappears, carrying no
                // position increment (Lucene's hole adjustment).
                if increment == 1 && !first {
                    accum_pos_inc -= 1;
                }
                continue;
            }

            let mut state = WordState {
                saved_start_offset: token.start_offset,
                saved_end_offset: token.end_offset,
                saved_type: token.token_type.clone(),
                // Lucene compares the offsets against the term's length to
                // recognize a synonym; here both are byte-based.
                has_illegal_offsets: (token.end_offset - token.start_offset) != token.term.len(),
                has_output_token: false,
                has_output_following_original: !self.has(PRESERVE_ORIGINAL),
                accum_pos_inc,
            };
            let mut last_concat_count = 0usize;
            let mut buffered: Vec<(usize, i32, Token)> = Vec::new();
            let mut concat = Concat::default();
            let mut concat_all = Concat::default();

            if self.has(PRESERVE_ORIGINAL) {
                let pos_inc = state.accum_pos_inc;
                state.accum_pos_inc = 0;
                emit(&mut emitted, pos_inc, token.clone(), &mut first);
            }

            loop {
                if iterator.is_done() {
                    if !concat.is_empty() {
                        last_concat_count = concat.subword_count;
                        if concat.subword_count != 1
                            || !self.should_generate_parts(concat.word_type)
                        {
                            let (pos_inc, written) = state.write_concat(&concat);
                            buffered.push((written.start_offset, pos_inc, written));
                            concat.clear();
                            continue;
                        }
                        concat.clear();
                    }
                    if !concat_all.is_empty() {
                        if concat_all.subword_count > last_concat_count {
                            let (pos_inc, written) = state.write_concat(&concat_all);
                            buffered.push((written.start_offset, pos_inc, written));
                            concat_all.clear();
                            continue;
                        }
                        concat_all.clear();
                    }
                    break;
                }

                if iterator.is_single_word() {
                    let (pos_inc, part) = state.generate_part(&iterator, &offsets, &chars, true);
                    buffered.push((part.start_offset, pos_inc, part));
                    iterator.next_subword();
                    break;
                }

                let word_type = iterator.word_type();
                if !concat.is_empty() && (concat.word_type & word_type) == 0 {
                    last_concat_count = concat.subword_count;
                    if concat.subword_count != 1 || !self.should_generate_parts(concat.word_type) {
                        let (pos_inc, written) = state.write_concat(&concat);
                        buffered.push((written.start_offset, pos_inc, written));
                        concat.clear();
                        state.has_output_token = false;
                        continue;
                    }
                    concat.clear();
                    state.has_output_token = false;
                }

                if self.should_concatenate(word_type) {
                    if concat.is_empty() {
                        concat.word_type = word_type;
                    }
                    state.concatenate(&mut concat, &iterator, &offsets, &chars);
                }
                if self.has(CATENATE_ALL) {
                    state.concatenate(&mut concat_all, &iterator, &offsets, &chars);
                }
                if self.should_generate_parts(word_type) {
                    let (pos_inc, part) = state.generate_part(&iterator, &offsets, &chars, false);
                    buffered.push((part.start_offset, pos_inc, part));
                }
                iterator.next_subword();
            }

            accum_pos_inc = state.accum_pos_inc;

            // Lucene sorts a word's buffered subwords by ascending start offset,
            // breaking ties by descending position increment.
            buffered.sort_by(|left, right| left.0.cmp(&right.0).then(right.1.cmp(&left.1)));
            for (_, pos_inc, part) in buffered {
                emit(&mut emitted, pos_inc, part, &mut first);
            }
        }

        let mut output = Vec::with_capacity(emitted.len());
        let mut cumulative = 0i32;
        for (pos_inc, mut token) in emitted {
            cumulative += pos_inc;
            token.position = base + cumulative - 1;
            output.push(token);
        }
        output
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Appends `token` with position increment `pos_inc`, normalizing a leading
/// zero increment to one so positions stay non-negative, and clearing `first`.
fn emit(emitted: &mut Vec<(i32, Token)>, pos_inc: i32, token: Token, first: &mut bool) {
    let pos_inc = if *first && pos_inc == 0 { 1 } else { pos_inc };
    *first = false;
    emitted.push((pos_inc, token));
}

/// One buffered subword of a graph filter's word, Lucene's packed
/// `(startPos, endPos, startPart, endPart)` entry plus its optional term.
#[derive(Clone, Debug)]
struct BufferedPart {
    /// Graph position this part starts at.
    start_pos: i32,
    /// Graph position this part ends at (exclusive), i.e. `start_pos` plus the
    /// part's position length.
    end_pos: i32,
    /// First code-point index of the part within the original term.
    start_part: i32,
    /// One past the last code-point index of the part.
    end_part: i32,
    /// A catenated term, or `None` when the part is a slice of the original.
    term_part: Option<String>,
}

/// A run of subwords being catenated, Lucene's graph-filter
/// `WordDelimiterConcatenation`.
#[derive(Clone, Debug, Default)]
struct GraphConcat {
    text: String,
    start_part: i32,
    end_part: i32,
    start_pos: i32,
    word_type: u8,
    subword_count: usize,
}

impl GraphConcat {
    fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    fn append(&mut self, chars: &[char], from: usize, to: usize) {
        self.text.extend(&chars[from..to]);
        self.subword_count += 1;
    }

    fn clear(&mut self) {
        self.text.clear();
        self.start_part = 0;
        self.end_part = 0;
        self.word_type = 0;
        self.subword_count = 0;
    }
}

/// Splits tokens into subwords and catenates selected runs, producing a token
/// graph via the position length, Lucene's `WordDelimiterGraphFilter`.
///
/// Unlike [`WordDelimiterFilter`], a part can span several positions and parts
/// may share a position, so a phrase query over the filtered stream sees the
/// alternatives as a graph rather than a flat sequence. Every emitted token
/// keeps the incoming token's type, keyword attribute and payload, matching
/// Lucene's `restoreState`.
#[derive(Clone, Debug)]
pub struct WordDelimiterGraphFilter {
    flags: u32,
    prot_words: BTreeSet<String>,
    char_type_table: [u8; 256],
    adjust_internal_offsets: bool,
}

impl WordDelimiterGraphFilter {
    /// Creates a graph filter with the given configuration bits, leaving the
    /// subword offsets at the incoming token's offsets.
    ///
    /// # Panics
    ///
    /// Panics when `flags` carries an unrecognized bit, matching Lucene's
    /// `IllegalArgumentException`.
    pub fn new(flags: u32) -> Self {
        Self::with_adjusted_offsets(flags, false)
    }

    /// Creates a graph filter that adjusts each part's offsets to the slice of
    /// the original term it came from.
    pub fn with_adjusted_offsets(flags: u32, adjust_internal_offsets: bool) -> Self {
        let known = GENERATE_WORD_PARTS
            | GENERATE_NUMBER_PARTS
            | CATENATE_WORDS
            | CATENATE_NUMBERS
            | CATENATE_ALL
            | PRESERVE_ORIGINAL
            | SPLIT_ON_CASE_CHANGE
            | SPLIT_ON_NUMERICS
            | STEM_ENGLISH_POSSESSIVE
            | IGNORE_KEYWORDS;
        assert!(
            (flags & !known) == 0,
            "flags contains unrecognized flag: {flags}"
        );
        WordDelimiterGraphFilter {
            flags,
            prot_words: BTreeSet::new(),
            char_type_table: default_word_delim_table(),
            adjust_internal_offsets,
        }
    }

    /// Sets the words that are never split.
    pub fn prot_words<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.prot_words = words.into_iter().map(Into::into).collect();
        self
    }

    /// Replaces the character-type table used for code points below 256.
    pub fn set_char_type_table(&mut self, table: [u8; 256]) {
        self.char_type_table = table;
    }

    /// Whether `flag` is set.
    fn has(&self, flag: u32) -> bool {
        (self.flags & flag) != 0
    }

    /// Lucene's `shouldConcatenate`.
    fn should_concatenate(&self, word_type: u8) -> bool {
        (self.has(CATENATE_WORDS) && is_alpha(word_type))
            || (self.has(CATENATE_NUMBERS) && is_digit(word_type))
    }

    /// Lucene's `shouldGenerateParts`.
    fn should_generate_parts(&self, word_type: u8) -> bool {
        (self.has(GENERATE_WORD_PARTS) && is_alpha(word_type))
            || (self.has(GENERATE_NUMBER_PARTS) && is_digit(word_type))
    }

    /// Buffers every part and catenation of the iterator's word, Lucene's
    /// `bufferWordParts`.
    ///
    /// Returns the parts, already sorted from `sort_from` onward (the original
    /// token, when preserved, stays at index 0).
    fn buffer_word_parts(
        &self,
        iterator: &mut WordDelimiterIterator,
        chars: &[char],
    ) -> (Vec<BufferedPart>, usize) {
        let term_length = chars.len() as i32;
        let mut parts: Vec<BufferedPart> = Vec::new();
        let mut word_pos = 0i32;
        let mut last_concat_count = 0usize;
        let mut concat = GraphConcat::default();
        let mut concat_all = GraphConcat::default();

        if self.has(PRESERVE_ORIGINAL) {
            // The original is always emitted first; its position length is
            // patched once the part count is known.
            parts.push(BufferedPart {
                start_pos: 0,
                end_pos: 1,
                start_part: 0,
                end_part: term_length,
                term_part: None,
            });
        }

        if iterator.is_single_word() {
            parts.push(self.part_of(iterator, word_pos));
            word_pos += 1;
            iterator.next_subword();
        } else {
            while !iterator.is_done() {
                let word_type = iterator.word_type();
                if !concat.is_empty() && (concat.word_type & word_type) == 0 {
                    self.flush_graph_concat(
                        &mut concat,
                        &mut word_pos,
                        &mut last_concat_count,
                        &mut parts,
                    );
                }
                if self.should_concatenate(word_type) {
                    concatenate(&mut concat, iterator, chars, word_pos, word_type);
                }
                if self.has(CATENATE_ALL) {
                    concatenate(&mut concat_all, iterator, chars, word_pos, word_type);
                }
                if self.should_generate_parts(word_type) {
                    parts.push(self.part_of(iterator, word_pos));
                    word_pos += 1;
                }
                iterator.next_subword();
            }
            if !concat.is_empty() {
                self.flush_graph_concat(
                    &mut concat,
                    &mut word_pos,
                    &mut last_concat_count,
                    &mut parts,
                );
            }
            if !concat_all.is_empty() {
                if concat_all.subword_count > last_concat_count {
                    if word_pos == concat_all.start_pos {
                        // No parts are being generated, so the run must claim
                        // the next position itself.
                        word_pos += 1;
                    }
                    parts.push(BufferedPart {
                        start_pos: concat_all.start_pos,
                        end_pos: word_pos,
                        start_part: concat_all.start_part,
                        end_part: concat_all.end_part,
                        term_part: Some(concat_all.text.clone()),
                    });
                }
                concat_all.clear();
            }
        }

        let sort_from = if self.has(PRESERVE_ORIGINAL) {
            if word_pos == 0 {
                word_pos += 1;
            }
            if let Some(original) = parts.first_mut() {
                original.end_pos = word_pos;
            }
            1
        } else {
            0
        };

        // Lucene orders a word's parts by ascending start slice, breaking ties
        // by the longer (later-ending) part.
        parts[sort_from..].sort_by(|left, right| {
            left.start_part
                .cmp(&right.start_part)
                .then(right.end_part.cmp(&left.end_part))
        });
        (parts, sort_from)
    }

    /// A part covering the iterator's current subword, starting at `start_pos`.
    fn part_of(&self, iterator: &WordDelimiterIterator, start_pos: i32) -> BufferedPart {
        BufferedPart {
            start_pos,
            end_pos: start_pos + 1,
            start_part: iterator.current(),
            end_part: iterator.end(),
            term_part: None,
        }
    }

    /// Writes `concat` into `parts` if it is worth keeping, then clears it,
    /// Lucene's `flushConcatenation`.
    fn flush_graph_concat(
        &self,
        concat: &mut GraphConcat,
        word_pos: &mut i32,
        last_concat_count: &mut usize,
        parts: &mut Vec<BufferedPart>,
    ) {
        if *word_pos == concat.start_pos {
            // No parts are being generated, so the run must claim the next
            // position itself.
            *word_pos += 1;
        }
        *last_concat_count = concat.subword_count;
        if concat.subword_count != 1 || !self.should_generate_parts(concat.word_type) {
            parts.push(BufferedPart {
                start_pos: concat.start_pos,
                end_pos: *word_pos,
                start_part: concat.start_part,
                end_part: concat.end_part,
                term_part: Some(concat.text.clone()),
            });
        }
        concat.clear();
    }
}

/// Appends the iterator's current subword to `concat`, Lucene's `concatenate`.
fn concatenate(
    concat: &mut GraphConcat,
    iterator: &WordDelimiterIterator,
    chars: &[char],
    word_pos: i32,
    word_type: u8,
) {
    if concat.is_empty() {
        concat.word_type = word_type;
        concat.start_part = iterator.current();
        concat.start_pos = word_pos;
    }
    concat.append(chars, iterator.current() as usize, iterator.end() as usize);
    concat.end_part = iterator.end();
}

impl TokenFilter for WordDelimiterGraphFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let base = tokens.first().map_or(0, |token| token.position);
        let mut emitted: Vec<(i32, Token)> = Vec::new();
        let mut accum_pos_inc = 0i32;
        // Lucene keeps this across the whole stream (it is reset only by
        // `reset`), so offsets never move backwards between tokens.
        let mut last_start_offset = 0usize;
        let mut previous_position: Option<i32> = None;

        for token in tokens {
            let increment = match previous_position {
                None => 1,
                Some(position) => token.position - position,
            };
            previous_position = Some(token.position);

            if self.has(IGNORE_KEYWORDS) && token.keyword {
                emitted.push((increment, token));
                continue;
            }

            accum_pos_inc += increment;
            let (chars, char_offsets) = char_offsets(&token.term);
            let mut iterator = WordDelimiterIterator::new(
                Vec::new(),
                self.has(SPLIT_ON_CASE_CHANGE),
                self.has(SPLIT_ON_NUMERICS),
                self.has(STEM_ENGLISH_POSSESSIVE),
            );
            iterator.set_char_type_table(self.char_type_table);
            iterator.set_text(chars.clone());
            iterator.next_subword();

            let full_len = chars.len() as i32;
            if (iterator.current() == 0 && iterator.end() == full_len)
                || self.prot_words.contains(&token.term)
            {
                // A word of no delimiters, or a protected word: emit unchanged.
                let pos_inc = accum_pos_inc;
                accum_pos_inc = 0;
                emitted.push((pos_inc, token));
                continue;
            }

            if iterator.is_done() {
                if !self.has(PRESERVE_ORIGINAL) {
                    // A word made only of delimiters is swallowed, and its
                    // position increment becomes a hole.
                    continue;
                }
                emitted.push((increment, token));
                accum_pos_inc = 0;
                continue;
            }

            // Lucene only sub-slices the offsets when the requested adjustment
            // is on *and* the incoming offsets span exactly the term.
            let adjusting_offsets = self.adjust_internal_offsets
                && (token.end_offset - token.start_offset) == token.term.len();

            let (parts, _) = self.buffer_word_parts(&mut iterator, &chars);
            let mut word_pos = 0i32;
            for part in &parts {
                let (start_offset, end_offset) = if adjusting_offsets {
                    (
                        token.start_offset + char_offsets[part.start_part as usize],
                        token.start_offset + char_offsets[part.end_part as usize],
                    )
                } else {
                    (token.start_offset, token.end_offset)
                };
                let start_offset = start_offset.max(last_start_offset);
                let end_offset = end_offset.max(last_start_offset);
                last_start_offset = start_offset;

                let term = match &part.term_part {
                    Some(text) => text.clone(),
                    None => chars[part.start_part as usize..part.end_part as usize]
                        .iter()
                        .collect(),
                };
                let pos_inc = accum_pos_inc + part.start_pos - word_pos;
                accum_pos_inc = 0;
                word_pos = part.start_pos;

                let mut part_token = token.clone();
                part_token.term = term;
                part_token.start_offset = start_offset;
                part_token.end_offset = end_offset;
                part_token.position_length = part.end_pos - part.start_pos;
                emitted.push((pos_inc, part_token));
            }
        }

        let mut output = Vec::with_capacity(emitted.len());
        let mut cumulative = 0i32;
        for (pos_inc, mut token) in emitted {
            cumulative += pos_inc;
            token.position = base + cumulative - 1;
            output.push(token);
        }
        output
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Collects the subwords of `input` with the default table and every
    /// splitting rule enabled.
    fn subwords(input: &str) -> Vec<String> {
        let mut iterator = WordDelimiterIterator::new(input.chars().collect(), true, true, true);
        let mut out = Vec::new();
        while iterator.next_subword() != DONE {
            out.push(iterator.subword().expect("subword").iter().collect());
        }
        out
    }

    #[test]
    fn default_table_types_ascii_and_latin1() {
        let table = default_word_delim_table();
        assert_eq!(table[b'a' as usize], LOWER);
        assert_eq!(table[b'Z' as usize], UPPER);
        assert_eq!(table[b'7' as usize], DIGIT);
        assert_eq!(table[b'-' as usize], SUBWORD_DELIM);
        assert_eq!(table[b' ' as usize], SUBWORD_DELIM);
        // Latin-1 letters above ASCII keep their case.
        assert_eq!(table[0xFC], LOWER); // ü
        assert_eq!(table[0xC0], UPPER); // À
        // A Latin-1 superscript two is not a digit, matching Character.isDigit.
        assert_eq!(table[0xB2], SUBWORD_DELIM); // ²
    }

    #[test]
    fn splits_on_case_number_and_delimiter_boundaries() {
        assert_eq!(subwords("basic-split"), ["basic", "split"]);
        assert_eq!(subwords("camelCase"), ["camel", "Case"]);
        assert_eq!(subwords("PowerShot"), ["Power", "Shot"]);
        assert_eq!(subwords("SD500"), ["SD", "500"]);
        assert_eq!(subwords("j2se"), ["j", "2", "se"]);
    }

    #[test]
    fn trims_leading_and_trailing_delimiters() {
        assert_eq!(subwords("//hello---there"), ["hello", "there"]);
        assert_eq!(subwords("(\u{FC}belkeit)"), ["\u{FC}belkeit"]);
        assert_eq!(subwords("(foo,bar)"), ["foo", "bar"]);
    }

    #[test]
    fn possessives_are_stemmed() {
        assert_eq!(subwords("ra's"), ["ra"]);
        assert_eq!(subwords("O'Neil's"), ["O", "Neil"]);
        assert_eq!(subwords("test's'"), ["test"]);
    }

    #[test]
    fn non_latin_scripts_are_not_split_mid_cluster() {
        // Thai with a tone mark, Devanagari with a virama, Arabic-Indic digits,
        // and titlecase/enclosing-mark code points all stay in one subword.
        assert_eq!(
            subwords("\u{0E1A}\u{0E49}\u{0E32}\u{0E19}"),
            ["\u{0E1A}\u{0E49}\u{0E32}\u{0E19}"]
        );
        assert_eq!(
            subwords("\u{0939}\u{093F}\u{0928}\u{094D}\u{0926}\u{0940}"),
            ["\u{0939}\u{093F}\u{0928}\u{094D}\u{0926}\u{0940}"]
        );
        assert_eq!(subwords("a\u{01C5}ungla"), ["a\u{01C5}ungla"]);
        assert_eq!(subwords("test\u{20DD}"), ["test\u{20DD}"]);
        assert_eq!(
            subwords("\u{0661}\u{0662}\u{0663}\u{0664}"),
            ["\u{0661}\u{0662}\u{0663}\u{0664}"]
        );
    }

    #[test]
    fn russian_case_transitions_split() {
        assert_eq!(
            subwords("\u{0420}\u{043E}\u{0431}\u{0435}\u{0440}\u{0442}"),
            ["\u{0420}\u{043E}\u{0431}\u{0435}\u{0440}\u{0442}"]
        );
        assert_eq!(
            subwords("\u{0420}\u{043E}\u{0431}\u{0415}\u{0440}\u{0442}"),
            ["\u{0420}\u{043E}\u{0431}", "\u{0415}\u{0440}\u{0442}"]
        );
    }

    /// The flags used by Lucene's `TestWordDelimiterFilter.doSplit`.
    const SPLIT_FLAGS: u32 = GENERATE_WORD_PARTS
        | GENERATE_NUMBER_PARTS
        | SPLIT_ON_CASE_CHANGE
        | SPLIT_ON_NUMERICS
        | STEM_ENGLISH_POSSESSIVE;

    /// The flags used by Lucene's `testOffsets`.
    const OFFSET_FLAGS: u32 = SPLIT_FLAGS | CATENATE_ALL;

    /// Runs `filter` over one input token per `(term, start, end)` triple,
    /// numbering positions from zero like Lucene's canned token stream.
    fn run(filter: &WordDelimiterFilter, inputs: &[(&str, usize, usize)]) -> Vec<Token> {
        let tokens = inputs
            .iter()
            .enumerate()
            .map(|(index, &(term, start_offset, end_offset))| Token {
                term: term.to_string(),
                position: index as i32,
                start_offset,
                end_offset,
                ..Token::default()
            })
            .collect();
        filter.filter(tokens)
    }

    /// The terms of `tokens`.
    fn terms_of(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|token| token.term.as_str()).collect()
    }

    #[test]
    fn subwords_have_the_correct_offsets() {
        let filter = WordDelimiterFilter::new(OFFSET_FLAGS);
        let out = run(&filter, &[("foo-bar", 5, 12)]);
        assert_eq!(terms_of(&out), ["foo", "foobar", "bar"]);
        let starts: Vec<usize> = out.iter().map(|token| token.start_offset).collect();
        let ends: Vec<usize> = out.iter().map(|token| token.end_offset).collect();
        assert_eq!(starts, [5, 5, 9]);
        assert_eq!(ends, [8, 12, 12]);
        // The catenated run shares the first subword's position.
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 0, 1]);

        // When the offsets do not span the term, Lucene treats it as a synonym
        // and reuses the original start and end for every part.
        let out = run(&filter, &[("foo-bar", 5, 6)]);
        assert_eq!(terms_of(&out), ["foo", "bar", "foobar"]);
        let starts: Vec<usize> = out.iter().map(|token| token.start_offset).collect();
        let ends: Vec<usize> = out.iter().map(|token| token.end_offset).collect();
        assert_eq!(starts, [5, 5, 5]);
        assert_eq!(ends, [6, 6, 6]);
    }

    #[test]
    fn offsets_are_adjusted_for_leading_and_trailing_delimiters() {
        // Lucene's own inputs here use UTF-16 char offsets; this port's offsets
        // are UTF-8 bytes, so the terms containing 'ü' (two bytes) use the
        // correspondingly longer spans.
        let filter = WordDelimiterFilter::new(OFFSET_FLAGS);

        let out = run(&filter, &[("\u{FC}belkeit)", 7, 17)]);
        assert_eq!(terms_of(&out), ["\u{FC}belkeit"]);
        assert_eq!(out[0].start_offset, 7);
        assert_eq!(out[0].end_offset, 16);

        // Offsets that do not span the term mark a synonym: the part keeps the
        // original start and end.
        let out = run(&filter, &[("(\u{FC}belkeit", 7, 15)]);
        assert_eq!(terms_of(&out), ["\u{FC}belkeit"]);
        assert_eq!(out[0].start_offset, 8);
        assert_eq!(out[0].end_offset, 15);

        let out = run(&filter, &[("(\u{FC}belkeit", 7, 16)]);
        assert_eq!(terms_of(&out), ["\u{FC}belkeit"]);
        assert_eq!(out[0].start_offset, 8);
        assert_eq!(out[0].end_offset, 16);

        let out = run(&filter, &[("(foo,bar)", 7, 16)]);
        assert_eq!(terms_of(&out), ["foo", "foobar", "bar"]);
        let starts: Vec<usize> = out.iter().map(|token| token.start_offset).collect();
        let ends: Vec<usize> = out.iter().map(|token| token.end_offset).collect();
        assert_eq!(starts, [8, 8, 12]);
        assert_eq!(ends, [11, 15, 15]);
    }

    #[test]
    fn splits_agree_with_lucenes_expectations() {
        let filter = WordDelimiterFilter::new(SPLIT_FLAGS);
        for (input, expected) in [
            ("basic-split", vec!["basic", "split"]),
            ("camelCase", vec!["camel", "Case"]),
            ("test's'", vec!["test"]),
            (
                "\u{0420}\u{043E}\u{0431}\u{0435}\u{0440}\u{0442}",
                vec!["\u{0420}\u{043E}\u{0431}\u{0435}\u{0440}\u{0442}"],
            ),
            (
                "\u{0420}\u{043E}\u{0431}\u{0415}\u{0440}\u{0442}",
                vec!["\u{0420}\u{043E}\u{0431}", "\u{0415}\u{0440}\u{0442}"],
            ),
        ] {
            let out = run(&filter, &[(input, 0, input.len())]);
            assert_eq!(terms_of(&out), expected, "{input}");
        }
    }

    #[test]
    fn possessive_stemming_can_be_disabled() {
        let on = WordDelimiterFilter::new(SPLIT_FLAGS);
        assert_eq!(terms_of(&run(&on, &[("ra's", 0, 4)])), ["ra"]);

        let off = WordDelimiterFilter::new(SPLIT_FLAGS & !STEM_ENGLISH_POSSESSIVE);
        assert_eq!(terms_of(&run(&off, &[("ra's", 0, 4)])), ["ra", "s"]);
    }

    #[test]
    fn generate_and_catenate_options_combine_parts() {
        // Without a CATENATE bit, only the parts are produced.
        let parts_only = WordDelimiterFilter::new(SPLIT_FLAGS);
        assert_eq!(
            terms_of(&run(&parts_only, &[("PowerShot", 0, 9)])),
            ["Power", "Shot"]
        );

        // CATENATE_NUMBERS alone combines a digit run, but a single-part run is
        // dropped in favour of the part already emitted.
        let catenate_numbers = WordDelimiterFilter::new(SPLIT_FLAGS | CATENATE_NUMBERS);
        assert_eq!(
            terms_of(&run(&catenate_numbers, &[("SD500", 0, 5)])),
            ["SD", "500"]
        );
        assert_eq!(
            terms_of(&run(&catenate_numbers, &[("500-42", 0, 6)])),
            ["500", "50042", "42"]
        );
    }

    #[test]
    fn lots_of_concatenating_matches_lucene() {
        // Lucene's `TestWordDelimiterFilter.testLotsOfConcatenating`.
        let flags = SPLIT_FLAGS | CATENATE_WORDS | CATENATE_NUMBERS | CATENATE_ALL;
        let filter = WordDelimiterFilter::new(flags);
        let out = run(&filter, &[("abc-def-123-456", 0, 15)]);
        assert_eq!(
            terms_of(&out),
            [
                "abc",
                "abcdef",
                "abcdef123456",
                "def",
                "123",
                "123456",
                "456"
            ]
        );
        let starts: Vec<usize> = out.iter().map(|token| token.start_offset).collect();
        let ends: Vec<usize> = out.iter().map(|token| token.end_offset).collect();
        assert_eq!(starts, [0, 0, 0, 4, 8, 8, 12]);
        assert_eq!(ends, [3, 7, 15, 7, 11, 15, 15]);
        // Lucene's expected position increments are {1,0,0,1,1,0,1}; derived
        // 0-based positions follow by accumulation.
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 0, 0, 1, 2, 2, 3]);
    }

    #[test]
    fn lots_of_concatenating_with_preserve_original_matches_lucene() {
        // Lucene's `TestWordDelimiterFilter.testLotsOfConcatenating2`.
        let flags =
            SPLIT_FLAGS | CATENATE_WORDS | CATENATE_NUMBERS | CATENATE_ALL | PRESERVE_ORIGINAL;
        let filter = WordDelimiterFilter::new(flags);
        let out = run(&filter, &[("abc-def-123-456", 0, 15)]);
        assert_eq!(
            terms_of(&out),
            [
                "abc-def-123-456",
                "abc",
                "abcdef",
                "abcdef123456",
                "def",
                "123",
                "123456",
                "456"
            ]
        );
        let starts: Vec<usize> = out.iter().map(|token| token.start_offset).collect();
        let ends: Vec<usize> = out.iter().map(|token| token.end_offset).collect();
        assert_eq!(starts, [0, 0, 0, 0, 4, 8, 8, 12]);
        assert_eq!(ends, [15, 3, 7, 15, 7, 11, 15, 15]);
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 0, 0, 0, 1, 2, 2, 3]);
    }

    #[test]
    fn numbers_can_be_left_unsplit() {
        let no_numeric_split = WordDelimiterFilter::new(SPLIT_FLAGS & !SPLIT_ON_NUMERICS);
        assert_eq!(
            terms_of(&run(&no_numeric_split, &[("SD500", 0, 5)])),
            ["SD500"]
        );
    }

    #[test]
    fn preserve_original_keeps_the_untouched_token_first() {
        let filter = WordDelimiterFilter::new(SPLIT_FLAGS | PRESERVE_ORIGINAL);
        let out = run(&filter, &[("PowerShot", 0, 9)]);
        assert_eq!(terms_of(&out), ["PowerShot", "Power", "Shot"]);
        // The parts follow the original at the original's position.
        assert_eq!(out[1].position, out[0].position);
        assert_eq!(out[2].position, out[0].position + 1);
    }

    #[test]
    fn protected_words_are_never_split() {
        let filter = WordDelimiterFilter::new(SPLIT_FLAGS).prot_words(["PowerShot"]);
        assert_eq!(
            terms_of(&run(&filter, &[("PowerShot", 0, 9)])),
            ["PowerShot"]
        );
    }

    #[test]
    fn ignore_keywords_leaves_keyword_tokens_alone() {
        let filter = WordDelimiterFilter::new(SPLIT_FLAGS | IGNORE_KEYWORDS);
        let tokens = vec![Token {
            term: "PowerShot".to_string(),
            position: 0,
            start_offset: 0,
            end_offset: 9,
            keyword: true,
            ..Token::default()
        }];
        assert_eq!(terms_of(&filter.filter(tokens)), ["PowerShot"]);

        // Without the bit, the keyword token is still split.
        let filter = WordDelimiterFilter::new(SPLIT_FLAGS);
        let tokens = vec![Token {
            term: "PowerShot".to_string(),
            position: 0,
            start_offset: 0,
            end_offset: 9,
            keyword: true,
            ..Token::default()
        }];
        assert_eq!(terms_of(&filter.filter(tokens)), ["Power", "Shot"]);
    }

    #[test]
    fn delimiter_only_words_disappear_and_do_not_open_a_position_gap() {
        let filter = WordDelimiterFilter::new(SPLIT_FLAGS);
        // The delimiter-only token in the middle is dropped and its position
        // increment is folded into the following word (Lucene's hole
        // adjustment), so `bar` stays one position after `foo`.
        let out = run(&filter, &[("foo", 0, 3), ("---", 4, 7), ("bar", 8, 11)]);
        assert_eq!(terms_of(&out), ["foo", "bar"]);
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 1]);
    }

    /// Runs a graph filter over one input token per `(term, start, end)` triple.
    fn run_graph(filter: &WordDelimiterGraphFilter, inputs: &[(&str, usize, usize)]) -> Vec<Token> {
        let tokens = inputs
            .iter()
            .enumerate()
            .map(|(index, &(term, start_offset, end_offset))| Token {
                term: term.to_string(),
                position: index as i32,
                start_offset,
                end_offset,
                ..Token::default()
            })
            .collect();
        filter.filter(tokens)
    }

    fn ends_of(tokens: &[Token]) -> Vec<usize> {
        tokens.iter().map(|token| token.end_offset).collect()
    }

    fn starts_of(tokens: &[Token]) -> Vec<usize> {
        tokens.iter().map(|token| token.start_offset).collect()
    }

    fn positions_of(tokens: &[Token]) -> Vec<i32> {
        tokens.iter().map(|token| token.position).collect()
    }

    fn lengths_of(tokens: &[Token]) -> Vec<i32> {
        tokens.iter().map(|token| token.position_length).collect()
    }

    #[test]
    fn graph_emits_catenations_before_the_parts_they_span() {
        // Lucene's `TestWordDelimiterGraphFilter.testOffsets`.
        let filter = WordDelimiterGraphFilter::with_adjusted_offsets(OFFSET_FLAGS, true);
        let out = run_graph(&filter, &[("foo-bar", 5, 12)]);
        assert_eq!(terms_of(&out), ["foobar", "foo", "bar"]);
        assert_eq!(starts_of(&out), [5, 5, 9]);
        assert_eq!(ends_of(&out), [12, 8, 12]);
        // The catenated part spans the graph; the parts occupy one position each.
        assert_eq!(lengths_of(&out), [2, 1, 1]);
        assert_eq!(positions_of(&out), [0, 0, 1]);

        // Offsets that do not span the term disable the per-part adjustment, so
        // every part reuses the incoming offsets.
        let out = run_graph(&filter, &[("foo-bar", 5, 6)]);
        assert_eq!(terms_of(&out), ["foobar", "foo", "bar"]);
        assert_eq!(starts_of(&out), [5, 5, 5]);
        assert_eq!(ends_of(&out), [6, 6, 6]);
    }

    #[test]
    fn graph_adjusts_offsets_around_delimiters() {
        let filter = WordDelimiterGraphFilter::with_adjusted_offsets(OFFSET_FLAGS, true);

        // Lucene's four `testOffsetChange` cases, with the UTF-8 byte offsets
        // this port uses for the terms containing 'ü'.
        let out = run_graph(&filter, &[("\u{FC}belkeit)", 7, 17)]);
        assert_eq!(terms_of(&out), ["\u{FC}belkeit"]);
        assert_eq!(starts_of(&out), [7]);
        assert_eq!(ends_of(&out), [16]);

        // A span shorter than the term marks illegal offsets: the incoming
        // offsets are kept as-is.
        let out = run_graph(&filter, &[("(\u{FC}belkeit", 7, 16)]);
        assert_eq!(terms_of(&out), ["\u{FC}belkeit"]);
        assert_eq!(starts_of(&out), [7]);
        assert_eq!(ends_of(&out), [16]);

        let out = run_graph(&filter, &[("(\u{FC}belkeit", 7, 17)]);
        assert_eq!(terms_of(&out), ["\u{FC}belkeit"]);
        assert_eq!(starts_of(&out), [8]);
        assert_eq!(ends_of(&out), [17]);

        let out = run_graph(&filter, &[("(foo,bar)", 7, 16)]);
        assert_eq!(terms_of(&out), ["foobar", "foo", "bar"]);
        assert_eq!(starts_of(&out), [8, 8, 12]);
        assert_eq!(ends_of(&out), [15, 11, 15]);
    }

    #[test]
    fn graph_lots_of_concatenating_matches_lucene() {
        // Lucene's `testLotsOfConcatenating` for the graph filter.
        let flags = SPLIT_FLAGS | CATENATE_WORDS | CATENATE_NUMBERS | CATENATE_ALL;
        let filter = WordDelimiterGraphFilter::with_adjusted_offsets(flags, true);
        let out = run_graph(&filter, &[("abc-def-123-456", 0, 15)]);
        assert_eq!(
            terms_of(&out),
            [
                "abcdef123456",
                "abcdef",
                "abc",
                "def",
                "123456",
                "123",
                "456"
            ]
        );
        assert_eq!(starts_of(&out), [0, 0, 0, 4, 8, 8, 12]);
        assert_eq!(ends_of(&out), [15, 7, 3, 7, 15, 11, 15]);
        // Lucene's expected position increments are {1,0,0,1,1,0,1}.
        assert_eq!(positions_of(&out), [0, 0, 0, 1, 2, 2, 3]);
        // The runs span the parts they catenate.
        assert_eq!(lengths_of(&out), [4, 2, 1, 1, 2, 1, 1]);
    }

    #[test]
    fn graph_preserve_original_keeps_one_set_of_offsets() {
        // Lucene's `testLotsOfConcatenating2`: the two-argument constructor
        // leaves the internal offsets alone, so every part shares the incoming
        // offsets.
        let flags =
            SPLIT_FLAGS | CATENATE_WORDS | CATENATE_NUMBERS | CATENATE_ALL | PRESERVE_ORIGINAL;
        let filter = WordDelimiterGraphFilter::new(flags);
        let out = run_graph(&filter, &[("abc-def-123-456", 0, 15)]);
        assert_eq!(
            terms_of(&out),
            [
                "abc-def-123-456",
                "abcdef123456",
                "abcdef",
                "abc",
                "def",
                "123456",
                "123",
                "456"
            ]
        );
        assert_eq!(starts_of(&out), [0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(ends_of(&out), [15, 15, 15, 15, 15, 15, 15, 15]);
        assert_eq!(positions_of(&out), [0, 0, 0, 0, 1, 2, 2, 3]);
    }

    #[test]
    fn graph_emits_the_original_token_first_across_words() {
        // Lucene's `testOriginalTokenEmittedFirst`.
        let flags =
            SPLIT_FLAGS | CATENATE_WORDS | CATENATE_NUMBERS | CATENATE_ALL | PRESERVE_ORIGINAL;
        let filter = WordDelimiterGraphFilter::with_adjusted_offsets(flags, true);
        let out = run_graph(
            &filter,
            &[("abc-def", 0, 7), ("abcDEF", 8, 14), ("abc123", 15, 21)],
        );
        assert_eq!(
            terms_of(&out),
            [
                "abc-def", "abcdef", "abc", "def", "abcDEF", "abcDEF", "abc", "DEF", "abc123",
                "abc123", "abc", "123"
            ]
        );
    }

    #[test]
    fn graph_catenate_all_is_emitted_before_the_parts() {
        // Lucene's `testCatenateAllEmittedBeforeParts` (LUCENE-9006): the input
        // starts or ends with a number, but number parts are not generated.
        let flags = PRESERVE_ORIGINAL | GENERATE_WORD_PARTS | CATENATE_ALL;
        let filter = WordDelimiterGraphFilter::with_adjusted_offsets(flags, true);

        let out = run_graph(&filter, &[("8-other", 0, 7)]);
        assert_eq!(terms_of(&out), ["8-other", "8other", "other"]);
        assert_eq!(starts_of(&out), [0, 0, 2]);
        assert_eq!(ends_of(&out), [7, 7, 7]);
        assert_eq!(positions_of(&out), [0, 0, 0]);

        let out = run_graph(&filter, &[("other-9", 0, 7)]);
        assert_eq!(terms_of(&out), ["other-9", "other9", "other"]);
        assert_eq!(starts_of(&out), [0, 0, 0]);
        assert_eq!(ends_of(&out), [7, 7, 5]);
        assert_eq!(positions_of(&out), [0, 0, 0]);
    }

    #[test]
    fn graph_splits_agree_with_lucene() {
        // Lucene's `doSplit`, which leaves the internal offsets alone.
        let filter = WordDelimiterGraphFilter::new(SPLIT_FLAGS);
        for (input, expected) in [
            ("basic-split", vec!["basic", "split"]),
            ("camelCase", vec!["camel", "Case"]),
            ("test's'", vec!["test"]),
            (
                "\u{0420}\u{043E}\u{0431}\u{0435}\u{0440}\u{0442}",
                vec!["\u{0420}\u{043E}\u{0431}\u{0435}\u{0440}\u{0442}"],
            ),
            (
                "\u{0420}\u{043E}\u{0431}\u{0415}\u{0440}\u{0442}",
                vec!["\u{0420}\u{043E}\u{0431}", "\u{0415}\u{0440}\u{0442}"],
            ),
            ("a\u{01C5}ungla", vec!["a\u{01C5}ungla"]),
            ("test\u{20DD}", vec!["test\u{20DD}"]),
        ] {
            let out = run_graph(&filter, &[(input, 0, input.len())]);
            assert_eq!(terms_of(&out), expected, "{input}");
        }
    }

    #[test]
    fn graph_possessive_stemming_can_be_disabled() {
        // Lucene's `doSplitPossessive`.
        let on = WordDelimiterGraphFilter::new(SPLIT_FLAGS);
        assert_eq!(terms_of(&run_graph(&on, &[("ra's", 0, 4)])), ["ra"]);

        let off = WordDelimiterGraphFilter::new(SPLIT_FLAGS & !STEM_ENGLISH_POSSESSIVE);
        assert_eq!(terms_of(&run_graph(&off, &[("ra's", 0, 4)])), ["ra", "s"]);
    }

    #[test]
    fn graph_parts_inherit_the_incoming_token_type_and_keyword() {
        // Lucene's `testTokenType`.
        let filter = WordDelimiterGraphFilter::new(OFFSET_FLAGS);
        let tokens = vec![Token {
            term: "foo-bar".to_string(),
            position: 0,
            start_offset: 5,
            end_offset: 12,
            token_type: "mytype".to_string(),
            ..Token::default()
        }];
        let out = filter.filter(tokens);
        assert_eq!(terms_of(&out), ["foobar", "foo", "bar"]);
        assert!(out.iter().all(|token| token.token_type == "mytype"));
    }

    #[test]
    fn graph_rejects_unrecognized_flags() {
        let result = std::panic::catch_unwind(|| WordDelimiterGraphFilter::new(1 << 20));
        assert!(result.is_err());
    }

    #[test]
    fn graph_ignore_keywords_leaves_keyword_tokens_alone() {
        let filter = WordDelimiterGraphFilter::new(SPLIT_FLAGS | IGNORE_KEYWORDS);
        let tokens = vec![Token {
            term: "PowerShot".to_string(),
            position: 0,
            start_offset: 0,
            end_offset: 9,
            keyword: true,
            ..Token::default()
        }];
        assert_eq!(terms_of(&filter.filter(tokens)), ["PowerShot"]);
    }
}
