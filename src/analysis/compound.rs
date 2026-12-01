//! Compound-word decomposition (Lucene's `org.apache.lucene.analysis.compound`).
//!
//! The module ports [`CompoundWordTokenFilterBase`] and its dictionary-backed
//! subclass [`DictionaryCompoundWordTokenFilter`]. Both decompose a long token
//! into the dictionary words it is built from, so that `Donaudampfschiff` can
//! be found by searching for `schiff` alone.
//!
//! The hyphenation-backed subclass lives in `super::hyphenation`.
//!
//! # Adaptation: terms are sequences of code points
//!
//! Lucene indexes a token with `char[]` and reports UTF-16 lengths, so its
//! `minWordSize`/`minSubwordSize`/`maxSubwordSize` and its scan indices all
//! count UTF-16 code units. This port scans `Vec<char>`, i.e. code points, and
//! converts the matching slice straight back into a `String` — subword tokens
//! reuse the incoming token's offsets, so no byte-offset arithmetic is needed.
//! The two agree on all BMP text, which is what a compound dictionary holds.
//!
//! # Adaptation: the dictionary is a `BTreeSet`
//!
//! Lucene's `CharArraySet` is a case-insensitive hash set. [`WordSet`] is a
//! `BTreeSet` of case-folded words with the same observable behaviour.

use std::collections::BTreeSet;

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// The type a decomposed subword carries (Lucene's `TOKEN_TYPE_SUBWORD`).
pub const TOKEN_TYPE_SUBWORD: &str = "subword";

/// The default number of code points a word needs before it is decomposed.
pub const DEFAULT_MIN_WORD_SIZE: usize = 5;

/// The default number of code points the shortest emitted subword needs.
pub const DEFAULT_MIN_SUBWORD_SIZE: usize = 2;

/// The default number of code points the longest emitted subword may have.
pub const DEFAULT_MAX_SUBWORD_SIZE: usize = 15;

/// Folds `text` for case-insensitive comparison, Lucene's
/// `CharArraySet.toLowerCase`.
///
/// Lucene folds one UTF-16 code unit at a time (a simple mapping); this uses
/// Rust's full Unicode lowercasing, which agrees for everything short of the
/// handful of characters with a multi-character lowercase form.
fn fold(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// A case-insensitive set of words, Lucene's `CharArraySet` with
/// `ignoreCase = true`.
#[derive(Clone, Debug, Default)]
pub struct WordSet {
    words: BTreeSet<String>,
}

impl WordSet {
    /// Builds a set from `words`, folding every entry.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            words: words.into_iter().map(|word| fold(word.as_ref())).collect(),
        }
    }

    /// Whether `text` is in the set, ignoring case.
    pub fn contains(&self, text: &str) -> bool {
        self.words.contains(&fold(text))
    }

    /// Whether the `len`-code-point slice of `chars` starting at `offset` is in
    /// the set, ignoring case — Lucene's `contains(char[], offset, len)`.
    pub fn contains_slice(&self, chars: &[char], offset: usize, len: usize) -> bool {
        let slice: String = chars[offset..offset + len].iter().collect();
        self.contains(&slice)
    }

    /// The number of words in the set.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Whether the set is empty.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
}

/// One subword of a decomposed token: the code-point range it occupies in the
/// original term.
type Subword = (usize, usize);

/// Shared implementation of `CompoundWordTokenFilterBase.incrementToken`.
///
/// Every incoming token is passed through untouched; when it is at least
/// `min_word_size` code points long, `decompose` is asked for subwords and each
/// one is emitted as an extra token that shares the original's position, its
/// offsets and its remaining attributes, and carries [`TOKEN_TYPE_SUBWORD`].
pub(super) fn decompose_tokens<F>(
    tokens: Vec<Token>,
    min_word_size: usize,
    decompose: F,
) -> Vec<Token>
where
    F: Fn(&[char]) -> Vec<Subword>,
{
    let mut output = Vec::with_capacity(tokens.len());
    for token in tokens {
        let chars: Vec<char> = token.term.chars().collect();
        let subwords = if chars.len() >= min_word_size {
            decompose(&chars)
        } else {
            Vec::new()
        };
        output.push(token.clone());
        for (offset, len) in subwords {
            let mut subword = token.clone();
            subword.term = chars[offset..offset + len].iter().collect();
            // Lucene emits every subword with position increment 0, so it keeps
            // the original's position, and sets the offsets to the whole word's
            // span before overwriting only the term and the type.
            subword.token_type = TOKEN_TYPE_SUBWORD.to_string();
            output.push(subword);
        }
    }
    output
}

/// Decomposes compound words using a fixed word list.
///
/// `"Donaudampfschiff"` with a dictionary holding `Donau`, `dampf` and
/// `schiff` yields the original token followed by those three parts, so a
/// search for `schiff` still finds the compound. Lucene's brute-force
/// algorithm is used: every start position is paired with every length in
/// `min_subword_size..=max_subword_size` and tested against the dictionary.
#[derive(Clone, Debug)]
pub struct DictionaryCompoundWordTokenFilter {
    dictionary: WordSet,
    min_word_size: usize,
    min_subword_size: usize,
    max_subword_size: usize,
    only_longest_match: bool,
    only_longest_match_no_subwords: bool,
}

impl DictionaryCompoundWordTokenFilter {
    /// Creates a filter with Lucene's default sizes and no longest-match
    /// restriction.
    pub fn new<I, S>(dictionary: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::with_sizes(
            dictionary,
            DEFAULT_MIN_WORD_SIZE,
            DEFAULT_MIN_SUBWORD_SIZE,
            DEFAULT_MAX_SUBWORD_SIZE,
            false,
        )
    }

    /// Creates a filter with explicit sizes and Lucene's `onlyLongestMatch`
    /// setting.
    ///
    /// Lucene rejects negative sizes; `usize` makes that unrepresentable, so
    /// this port has no equivalent check.
    pub fn with_sizes<I, S>(
        dictionary: I,
        min_word_size: usize,
        min_subword_size: usize,
        max_subword_size: usize,
        only_longest_match: bool,
    ) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        DictionaryCompoundWordTokenFilter {
            dictionary: WordSet::new(dictionary),
            min_word_size,
            min_subword_size,
            max_subword_size,
            only_longest_match,
            only_longest_match_no_subwords: false,
        }
    }

    /// Sets [`only_longest_match_no_subwords`](Self::with_longest_match_no_subwords),
    /// Lucene's `onlyLongestMatchIgnoreSubwords`.
    ///
    /// When set, only the longest dictionary word starting at each position is
    /// emitted, and the scan then skips past it so that words nested inside it
    /// are not extracted either: for `schweinefleisch`, `wein` is dropped
    /// because it sits inside the longer `schwein`.
    pub fn with_longest_match_no_subwords<I, S>(
        dictionary: I,
        min_word_size: usize,
        min_subword_size: usize,
        max_subword_size: usize,
        only_longest_match_no_subwords: bool,
    ) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        DictionaryCompoundWordTokenFilter {
            dictionary: WordSet::new(dictionary),
            min_word_size,
            min_subword_size,
            max_subword_size,
            only_longest_match: false,
            only_longest_match_no_subwords,
        }
    }

    /// The minimum number of code points a word needs before it is decomposed.
    pub fn min_word_size(&self) -> usize {
        self.min_word_size
    }

    /// The dictionary this filter matches against.
    pub fn dictionary(&self) -> &WordSet {
        &self.dictionary
    }

    /// Finds the dictionary words inside `chars`, Lucene's `decompose`.
    ///
    /// The returned ranges are ordered by ascending start position, and within
    /// one start position by ascending length for the plain mode (the
    /// longest-match modes emit at most one range per start position).
    fn decompose(&self, chars: &[char]) -> Vec<Subword> {
        let len = chars.len();
        let only_longest = self.only_longest_match || self.only_longest_match_no_subwords;
        let mut subwords = Vec::new();
        let mut i = 0;
        // Lucene's `for (i = 0; i <= len - minSubwordSize; i++)`; a `len` below
        // `min_subword_size` leaves the loop unentered.
        while i + self.min_subword_size <= len {
            let mut longest: Option<Subword> = None;
            for j in self.min_subword_size..=self.max_subword_size {
                if i + j > len {
                    break;
                }
                if self.dictionary.contains_slice(chars, i, j) {
                    if only_longest {
                        if longest.is_none_or(|(_, previous)| previous < j) {
                            longest = Some((i, j));
                        }
                    } else {
                        subwords.push((i, j));
                    }
                }
            }
            match longest {
                Some((start, matched_len)) => {
                    subwords.push((start, matched_len));
                    if self.only_longest_match_no_subwords {
                        // Lucene adds `length - 1` here so the enclosing `i++`
                        // steps exactly past the word it just consumed.
                        i += matched_len;
                    } else {
                        i += 1;
                    }
                }
                None => i += 1,
            }
        }
        subwords
    }
}

impl TokenFilter for DictionaryCompoundWordTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        decompose_tokens(tokens, self.min_word_size, |chars| self.decompose(chars))
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dictionary of Lucene's `testDumbCompoundWordsSE`.
    const SWEDISH: [&str; 20] = [
        "Bil", "Dörr", "Motor", "Tak", "Borr", "Slag", "Hammar", "Pelar", "Glas", "Ögon", "Fodral",
        "Bas", "Fiol", "Makare", "Gesäll", "Sko", "Vind", "Rute", "Torkare", "Blad",
    ];

    /// Feeds `terms` through `filter`, numbering positions from zero like
    /// Lucene's whitespace tokenizer.
    fn run(filter: &DictionaryCompoundWordTokenFilter, terms: &[&str]) -> Vec<Token> {
        let tokens = terms
            .iter()
            .enumerate()
            .map(|(index, term)| Token {
                term: term.to_string(),
                position: index as i32,
                start_offset: 0,
                end_offset: 0,
                ..Token::default()
            })
            .collect();
        filter.filter(tokens)
    }

    fn terms_of(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|token| token.term.as_str()).collect()
    }

    #[test]
    fn word_set_is_case_insensitive() {
        let set = WordSet::new(["Schlüssel", "Kasten"]);
        assert!(set.contains("Schlüssel"));
        assert!(set.contains("schlüssel"));
        assert!(set.contains("Kasten"));
        assert!(set.contains("kasten"));
        assert!(!set.contains("kaste"));
        assert_eq!(set.len(), 2);
        let chars: Vec<char> = "Schlüsselkasten".chars().collect();
        assert!(set.contains_slice(&chars, 0, 9));
        assert!(set.contains_slice(&chars, 9, 6));
        assert!(!set.contains_slice(&chars, 9, 5));
    }

    #[test]
    fn dumb_compound_words_se_matches_lucene() {
        // Lucene's `TestCompoundWordTokenFilter.testDumbCompoundWordsSE`.
        let filter = DictionaryCompoundWordTokenFilter::new(SWEDISH);
        let input = [
            "Bildörr",
            "Bilmotor",
            "Biltak",
            "Slagborr",
            "Hammarborr",
            "Pelarborr",
            "Glasögonfodral",
            "Basfiolsfodral",
            "Basfiolsfodralmakaregesäll",
            "Skomakare",
            "Vindrutetorkare",
            "Vindrutetorkarblad",
            "abba",
        ];
        let out = run(&filter, &input);
        assert_eq!(
            terms_of(&out),
            [
                "Bildörr",
                "Bil",
                "dörr",
                "Bilmotor",
                "Bil",
                "motor",
                "Biltak",
                "Bil",
                "tak",
                "Slagborr",
                "Slag",
                "borr",
                "Hammarborr",
                "Hammar",
                "borr",
                "Pelarborr",
                "Pelar",
                "borr",
                "Glasögonfodral",
                "Glas",
                "ögon",
                "fodral",
                "Basfiolsfodral",
                "Bas",
                "fiol",
                "fodral",
                "Basfiolsfodralmakaregesäll",
                "Bas",
                "fiol",
                "fodral",
                "makare",
                "gesäll",
                "Skomakare",
                "Sko",
                "makare",
                "Vindrutetorkare",
                "Vind",
                "rute",
                "torkare",
                "Vindrutetorkarblad",
                "Vind",
                "rute",
                "blad",
                "abba",
            ]
        );
    }

    #[test]
    fn every_subword_reuses_the_original_offsets_and_position() {
        // Lucene's `testDumbCompoundWordsSE` also pins the offsets and position
        // increments: each compound reuses its own span, and every subword has
        // position increment 0.
        let filter = DictionaryCompoundWordTokenFilter::new(SWEDISH);
        let tokens = vec![
            Token {
                term: "Bildörr".to_string(),
                position: 0,
                start_offset: 0,
                end_offset: 7,
                ..Token::default()
            },
            Token {
                term: "Bilmotor".to_string(),
                position: 1,
                start_offset: 8,
                end_offset: 16,
                ..Token::default()
            },
        ];
        let out = filter.filter(tokens);
        assert_eq!(
            terms_of(&out),
            ["Bildörr", "Bil", "dörr", "Bilmotor", "Bil", "motor"]
        );
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 0, 0, 1, 1, 1]);
        let starts: Vec<usize> = out.iter().map(|token| token.start_offset).collect();
        let ends: Vec<usize> = out.iter().map(|token| token.end_offset).collect();
        assert_eq!(starts, [0, 0, 0, 8, 8, 8]);
        assert_eq!(ends, [7, 7, 7, 16, 16, 16]);
        let types: Vec<&str> = out.iter().map(|token| token.token_type.as_str()).collect();
        assert_eq!(
            types,
            ["word", "subword", "subword", "word", "subword", "subword"]
        );
    }

    #[test]
    fn longest_match_keeps_only_the_longest_word_per_start() {
        // Lucene's `testDumbCompoundWordsSELongestMatch`: `Fiols` is dropped in
        // favour of the longer `fiolsfodral`, and the scan skips past it.
        let dictionary = [
            "Bil",
            "Dörr",
            "Motor",
            "Tak",
            "Borr",
            "Slag",
            "Hammar",
            "Pelar",
            "Glas",
            "Ögon",
            "Fodral",
            "Bas",
            "Fiols",
            "Makare",
            "Gesäll",
            "Sko",
            "Vind",
            "Rute",
            "Torkare",
            "Blad",
            "Fiolsfodral",
        ];
        let filter = DictionaryCompoundWordTokenFilter::with_longest_match_no_subwords(
            dictionary,
            DEFAULT_MIN_WORD_SIZE,
            DEFAULT_MIN_SUBWORD_SIZE,
            DEFAULT_MAX_SUBWORD_SIZE,
            true,
        );
        let out = run(&filter, &["Basfiolsfodralmakaregesäll"]);
        assert_eq!(
            terms_of(&out),
            [
                "Basfiolsfodralmakaregesäll",
                "Bas",
                "fiolsfodral",
                "makare",
                "gesäll"
            ]
        );
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 0, 0, 0, 0]);
    }

    #[test]
    fn nested_words_are_consumed_by_the_longest_match() {
        // Lucene's `testDecompoundingWithConsumingChars`: `wein` sits inside the
        // longer `schwein` and is not extracted.
        let filter = DictionaryCompoundWordTokenFilter::with_longest_match_no_subwords(
            ["wein", "schwein", "fleisch"],
            DEFAULT_MIN_WORD_SIZE,
            DEFAULT_MIN_SUBWORD_SIZE,
            DEFAULT_MAX_SUBWORD_SIZE,
            true,
        );
        let out = run(&filter, &["schweinefleisch"]);
        assert_eq!(terms_of(&out), ["schweinefleisch", "schwein", "fleisch"]);

        // Lucene's `testDecompoundingWithConsumingChars2`.
        let filter = DictionaryCompoundWordTokenFilter::with_longest_match_no_subwords(
            ["waffe", "affe", "kampf"],
            DEFAULT_MIN_WORD_SIZE,
            DEFAULT_MIN_SUBWORD_SIZE,
            DEFAULT_MAX_SUBWORD_SIZE,
            true,
        );
        let out = run(&filter, &["nahkampfwaffen"]);
        assert_eq!(terms_of(&out), ["nahkampfwaffen", "kampf", "waffe"]);
    }

    #[test]
    fn extracted_words_keep_the_source_case_and_take_the_subword_type() {
        // Lucene's `testTypeOnExtractedWord`. The dictionary holds `Kasten`, but
        // the token is `Schlüsselkasten`, so the emitted slice is `kasten`.
        let filter = DictionaryCompoundWordTokenFilter::new(["Schlüssel", "Kasten"]);
        let out = run(&filter, &["Schlüsselkasten"]);
        assert_eq!(terms_of(&out), ["Schlüsselkasten", "Schlüssel", "kasten"]);
        let types: Vec<&str> = out.iter().map(|token| token.token_type.as_str()).collect();
        assert_eq!(types, ["word", "subword", "subword"]);
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 0, 0]);
    }

    #[test]
    fn a_word_ending_in_a_minimum_length_component_is_split() {
        // Lucene's `testTokenEndingWithWordComponentOfMinimumLength`.
        let filter = DictionaryCompoundWordTokenFilter::new(["ab", "cd", "ef"]);
        let out = run(&filter, &["abcdef"]);
        assert_eq!(terms_of(&out), ["abcdef", "ab", "cd", "ef"]);
    }

    #[test]
    fn components_below_the_minimum_subword_size_are_dropped() {
        // Lucene's `testWordComponentWithLessThanMinimumLength`.
        let filter = DictionaryCompoundWordTokenFilter::new(["abc", "d", "efg"]);
        let out = run(&filter, &["abcdefg"]);
        assert_eq!(terms_of(&out), ["abcdefg", "abc", "efg"]);
    }

    #[test]
    fn words_below_the_minimum_word_size_are_left_alone() {
        // `abba` is only four code points, under the default minimum of five.
        let filter = DictionaryCompoundWordTokenFilter::new(["ab", "ba"]);
        assert_eq!(terms_of(&run(&filter, &["abba"])), ["abba"]);
        // At exactly five, it is processed.
        assert_eq!(
            terms_of(&run(&filter, &["abbab"])),
            ["abbab", "ab", "ba", "ab"]
        );
    }

    #[test]
    fn an_empty_term_is_passed_through() {
        // Lucene's `testEmptyTerm`.
        let filter = DictionaryCompoundWordTokenFilter::new(["a", "e", "i", "o", "u", "y"]);
        assert_eq!(terms_of(&run(&filter, &[""])), [""]);
    }

    #[test]
    fn a_word_with_illegal_offsets_still_decomposes() {
        // Lucene's `testInvalidOffsets`, minus the char filter: `ü` has been
        // folded to `ue` upstream, so the term and the offsets disagree in
        // length. The subword keeps the corrected offsets.
        let filter = DictionaryCompoundWordTokenFilter::new(["fall"]);
        let tokens = vec![Token {
            term: "bankueberfall".to_string(),
            position: 0,
            start_offset: 0,
            end_offset: 12,
            ..Token::default()
        }];
        let out = filter.filter(tokens);
        assert_eq!(terms_of(&out), ["bankueberfall", "fall"]);
        assert_eq!(out[1].start_offset, 0);
        assert_eq!(out[1].end_offset, 12);
    }

    #[test]
    fn a_multi_code_point_term_uses_code_points_not_bytes() {
        // `ü` and `ö` are two UTF-8 bytes but one code point each; the scan must
        // not mistake them for a two-code-point delimiter.
        let filter = DictionaryCompoundWordTokenFilter::new(["übel", "keit"]);
        assert_eq!(
            terms_of(&run(&filter, &["übelkeit"])),
            ["übelkeit", "übel", "keit"]
        );
    }
}
