//! The Indonesian stemmer, Lucene's `org.apache.lucene.analysis.id.IndonesianStemmer`.
//!
//! Implements the algorithm of Fadillah Z Tala, *A Study of Stemming Effects on
//! Information Retrieval in Bahasa Indonesia*. It removes, in order: particles
//! (`-kah`/`-lah`/`-pun`), possessive pronouns (`-ku`/`-mu`/`-nya`), an optional
//! first-order prefix (`meng-`, `di-`, `ter-`, `ke-`, …) with its suffix, and
//! the matching second-order prefix (`ber-`, `per-`, `pe-`). Every step is
//! gated on the word having more than two syllables, and the prefix/suffix
//! interplay is tracked with bit flags so that, for example, `-kan` is not
//! stripped after `ke-` or `pe-`.
//!
//! [`IndonesianStemFilter`] exposes Lucene's `stemDerivational` switch: when
//! `false`, only the inflectional particles and possessive pronouns are
//! stripped.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Whether `word` starts with `prefix`.
fn starts_with(word: &[char], prefix: &str) -> bool {
    let prefix: Vec<char> = prefix.chars().collect();
    word.len() >= prefix.len() && word[..prefix.len()] == prefix[..]
}

/// Whether `word` ends with `suffix`.
fn ends_with(word: &[char], suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    word.len() >= suffix.len() && word[word.len() - suffix.len()..] == suffix[..]
}

/// Removes `n` characters at `pos`, Lucene's `StemmerUtil.deleteN`.
fn delete_n(s: &mut [char], pos: usize, len: usize, n: usize) -> usize {
    s.copy_within(pos + n..len, pos);
    len - n
}

/// Whether `ch` is one of the five Indonesian vowels.
fn is_vowel(ch: char) -> bool {
    matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u')
}

const REMOVED_KE: u32 = 1;
const REMOVED_PENG: u32 = 2;
const REMOVED_DI: u32 = 4;
const REMOVED_MENG: u32 = 8;
const REMOVED_TER: u32 = 16;
const REMOVED_BER: u32 = 32;
const REMOVED_PE: u32 = 64;

/// The mutable bookkeeping the removal steps share.
struct State {
    flags: u32,
    syllables: usize,
}

impl State {
    /// Records a removed prefix (or nothing) and consumes a syllable.
    fn removed(&mut self, flag: u32) {
        self.flags |= flag;
        self.syllables -= 1;
    }
}

/// Stems Indonesian words, Lucene's `IndonesianStemmer`.
pub struct IndonesianStemmer;

impl IndonesianStemmer {
    /// Stems `text[..length]` in place, returning the new length.
    ///
    /// With `stem_derivational` set, the full algorithm runs; otherwise only
    /// the inflectional particles and possessive pronouns are removed.
    pub fn stem(text: &mut [char], length: usize, stem_derivational: bool) -> usize {
        let mut state = State {
            flags: 0,
            syllables: text[..length].iter().filter(|ch| is_vowel(**ch)).count(),
        };

        let mut length = length;
        if state.syllables > 2 {
            length = remove_particle(&mut state, text, length);
        }
        if state.syllables > 2 {
            length = remove_possessive_pronoun(&mut state, text, length);
        }
        if stem_derivational {
            length = stem_derivational_pass(&mut state, text, length);
        }
        length
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str, stem_derivational: bool) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        let len = chars.len();
        let new_len = Self::stem(&mut chars, len, stem_derivational);
        chars.truncate(new_len);
        chars.into_iter().collect()
    }
}

/// The derivational step, Lucene's `IndonesianStemmer.stemDerivational`.
fn stem_derivational_pass(state: &mut State, text: &mut [char], length: usize) -> usize {
    let mut length = length;
    let old_length = length;
    if state.syllables > 2 {
        length = remove_first_order_prefix(state, text, length);
    }
    if old_length != length {
        // A prefix was removed: the suffix may only come after it, and then the
        // second-order prefix after that.
        let after_prefix = length;
        if state.syllables > 2 {
            length = remove_suffix(state, text, length);
        }
        if after_prefix != length && state.syllables > 2 {
            length = remove_second_order_prefix(state, text, length);
        }
    } else {
        if state.syllables > 2 {
            length = remove_second_order_prefix(state, text, length);
        }
        if state.syllables > 2 {
            length = remove_suffix(state, text, length);
        }
    }
    length
}

/// Removes a particle suffix, Lucene's `removeParticle`.
fn remove_particle(state: &mut State, text: &[char], length: usize) -> usize {
    if ends_with(&text[..length], "kah")
        || ends_with(&text[..length], "lah")
        || ends_with(&text[..length], "pun")
    {
        state.syllables -= 1;
        return length - 3;
    }
    length
}

/// Removes a possessive pronoun suffix, Lucene's `removePossessivePronoun`.
fn remove_possessive_pronoun(state: &mut State, text: &[char], length: usize) -> usize {
    if ends_with(&text[..length], "ku") || ends_with(&text[..length], "mu") {
        state.syllables -= 1;
        return length - 2;
    }
    if ends_with(&text[..length], "nya") {
        state.syllables -= 1;
        return length - 3;
    }
    length
}

/// Removes a first-order prefix, Lucene's `removeFirstOrderPrefix`.
fn remove_first_order_prefix(state: &mut State, text: &mut [char], length: usize) -> usize {
    if starts_with(&text[..length], "meng") {
        state.removed(REMOVED_MENG);
        return delete_n(text, 0, length, 4);
    }
    if starts_with(&text[..length], "meny") && length > 4 && is_vowel(text[4]) {
        state.removed(REMOVED_MENG);
        text[3] = 's';
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "men") {
        state.removed(REMOVED_MENG);
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "mem") {
        state.removed(REMOVED_MENG);
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "me") {
        state.removed(REMOVED_MENG);
        return delete_n(text, 0, length, 2);
    }
    if starts_with(&text[..length], "peng") {
        state.removed(REMOVED_PENG);
        return delete_n(text, 0, length, 4);
    }
    if starts_with(&text[..length], "peny") && length > 4 && is_vowel(text[4]) {
        state.removed(REMOVED_PENG);
        text[3] = 's';
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "peny") {
        state.removed(REMOVED_PENG);
        return delete_n(text, 0, length, 4);
    }
    if starts_with(&text[..length], "pen") && length > 3 && is_vowel(text[3]) {
        state.removed(REMOVED_PENG);
        text[2] = 't';
        return delete_n(text, 0, length, 2);
    }
    if starts_with(&text[..length], "pen") {
        state.removed(REMOVED_PENG);
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "pem") {
        state.removed(REMOVED_PENG);
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "di") {
        state.removed(REMOVED_DI);
        return delete_n(text, 0, length, 2);
    }
    if starts_with(&text[..length], "ter") {
        state.removed(REMOVED_TER);
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "ke") {
        state.removed(REMOVED_KE);
        return delete_n(text, 0, length, 2);
    }
    length
}

/// Removes a second-order prefix, Lucene's `removeSecondOrderPrefix`.
fn remove_second_order_prefix(state: &mut State, text: &mut [char], length: usize) -> usize {
    if starts_with(&text[..length], "ber") {
        state.removed(REMOVED_BER);
        return delete_n(text, 0, length, 3);
    }
    if length == 7 && starts_with(&text[..length], "belajar") {
        state.removed(REMOVED_BER);
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "be")
        && length > 4
        && !is_vowel(text[2])
        && text[3] == 'e'
        && text[4] == 'r'
    {
        state.removed(REMOVED_BER);
        return delete_n(text, 0, length, 2);
    }
    if starts_with(&text[..length], "per") {
        state.syllables -= 1;
        return delete_n(text, 0, length, 3);
    }
    if length == 7 && starts_with(&text[..length], "pelajar") {
        state.syllables -= 1;
        return delete_n(text, 0, length, 3);
    }
    if starts_with(&text[..length], "pe") {
        state.removed(REMOVED_PE);
        return delete_n(text, 0, length, 2);
    }
    length
}

/// Removes a suffix, Lucene's `removeSuffix`.
fn remove_suffix(state: &mut State, text: &[char], length: usize) -> usize {
    let s = &text[..length];
    if ends_with(s, "kan")
        && state.flags & REMOVED_KE == 0
        && state.flags & REMOVED_PENG == 0
        && state.flags & REMOVED_PE == 0
    {
        state.syllables -= 1;
        return length - 3;
    }
    if ends_with(s, "an")
        && state.flags & REMOVED_DI == 0
        && state.flags & REMOVED_MENG == 0
        && state.flags & REMOVED_TER == 0
    {
        state.syllables -= 1;
        return length - 2;
    }
    if ends_with(s, "i")
        && !ends_with(s, "si")
        && state.flags & REMOVED_BER == 0
        && state.flags & REMOVED_KE == 0
        && state.flags & REMOVED_PENG == 0
    {
        state.syllables -= 1;
        return length - 1;
    }
    length
}

/// Stems every token with [`IndonesianStemmer`], Lucene's `IndonesianStemFilter`.
#[derive(Clone, Copy, Debug)]
pub struct IndonesianStemFilter {
    stem_derivational: bool,
}

impl Default for IndonesianStemFilter {
    fn default() -> Self {
        IndonesianStemFilter::new()
    }
}

impl IndonesianStemFilter {
    /// Creates a filter running the full algorithm.
    pub const fn new() -> Self {
        IndonesianStemFilter {
            stem_derivational: true,
        }
    }

    /// Creates a filter that only strips inflectional particles and possessive
    /// pronouns when `stem_derivational` is `false`.
    pub const fn with_stem_derivational(stem_derivational: bool) -> Self {
        IndonesianStemFilter { stem_derivational }
    }

    /// Whether the filter runs the full derivational algorithm.
    pub const fn stem_derivational(&self) -> bool {
        self.stem_derivational
    }
}

impl TokenFilter for IndonesianStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = IndonesianStemmer::stem_str(&token.term, self.stem_derivational);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_all(pairs: &[(&str, &str)], stem_derivational: bool) {
        for (word, expected) in pairs {
            assert_eq!(
                &IndonesianStemmer::stem_str(word, stem_derivational),
                expected,
                "stemming {word:?} (derivational={stem_derivational})"
            );
        }
    }

    fn token(term: &str) -> Token {
        Token {
            term: term.to_string(),
            ..Token::default()
        }
    }

    #[test]
    fn indonesian_stemmer_matches_the_paper_examples() {
        check_all(
            &[
                ("bukukah", "buku"),
                ("adalah", "ada"),
                ("bukupun", "buku"),
                ("bukuku", "buku"),
                ("bukunya", "buku"),
                ("mengukur", "ukur"),
                ("menyapu", "sapu"),
                ("menduga", "duga"),
                ("menuduh", "uduh"),
                ("membaca", "baca"),
                ("merusak", "rusak"),
                ("pengukur", "ukur"),
                ("penyapu", "sapu"),
                ("pembaca", "baca"),
                ("diukur", "ukur"),
                ("tersapu", "sapu"),
                ("kekasih", "kasih"),
                ("berlari", "lari"),
                ("belajar", "ajar"),
                ("bekerja", "kerja"),
                ("perjelas", "jelas"),
                ("pelajar", "ajar"),
                ("pekerja", "kerja"),
                ("tarikkan", "tarik"),
                ("ambilkan", "ambil"),
                ("mengambilkan", "ambil"),
                ("makanan", "makan"),
                ("janjian", "janji"),
                ("tandai", "tanda"),
                ("gigi", "gigi"),
            ],
            true,
        );
    }

    #[test]
    fn indonesian_stemmer_supports_inflectional_only_stemming() {
        check_all(
            &[
                ("bukunya", "buku"),
                ("bukukah", "buku"),
                ("bukunyakah", "buku"),
                ("dibukukannya", "dibukukan"),
            ],
            false,
        );
    }

    #[test]
    fn indonesian_stem_filter_skips_keyword_tokens() {
        let filter = IndonesianStemFilter::new();
        assert_eq!(filter.filter(vec![token("berlari")])[0].term, "lari");
        assert!(filter.stem_derivational());

        let inflectional = IndonesianStemFilter::with_stem_derivational(false);
        assert_eq!(
            inflectional.filter(vec![token("dibukukannya")])[0].term,
            "dibukukan"
        );
        assert!(!inflectional.stem_derivational());

        let marked = Token {
            keyword: true,
            ..token("berlari")
        };
        assert_eq!(filter.filter(vec![marked])[0].term, "berlari");
    }
}
