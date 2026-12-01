//! The Latvian light stemmer, Lucene's `org.apache.lucene.analysis.lv.LatvianStemmer`.
//!
//! A light version of Karlis Kreslin's algorithm: it only strips the primary
//! noun and adjective inflectional suffixes (case/number, plus gender and
//! definitiveness for adjectives) and undoes the palatalization that the
//! genitive-plural declensions introduce. Verbs and other parts of speech are
//! deliberately left alone.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Whether `word` ends with `suffix`.
fn ends_with(word: &[char], suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    word.len() >= suffix.len() && word[word.len() - suffix.len()..] == suffix[..]
}

/// The primary inflectional suffixes, in the order Lucene tries them. The
/// second field is the smallest vowel count the *whole word* must have for the
/// suffix to be stripped; the third says whether the suffix's removal triggers
/// an un-palatalization.
const AFFIXES: [(&str, usize, bool); 38] = [
    ("ajiem", 3, false),
    ("ajai", 3, false),
    ("ajam", 2, false),
    ("ajām", 2, false),
    ("ajos", 2, false),
    ("ajās", 2, false),
    ("iem", 2, true),
    ("ajā", 2, false),
    ("ais", 2, false),
    ("ai", 2, false),
    ("ei", 2, false),
    ("ām", 1, false),
    ("am", 1, false),
    ("ēm", 1, false),
    ("īm", 1, false),
    ("im", 1, false),
    ("um", 1, false),
    ("us", 1, true),
    ("as", 1, false),
    ("ās", 1, false),
    ("es", 1, false),
    ("os", 1, true),
    ("ij", 1, false),
    ("īs", 1, false),
    ("ēs", 1, false),
    ("is", 1, false),
    ("ie", 1, false),
    ("u", 1, true),
    ("a", 1, true),
    ("i", 1, true),
    ("e", 1, false),
    ("ā", 1, false),
    ("ē", 1, false),
    ("ī", 1, false),
    ("ū", 1, false),
    ("o", 1, false),
    ("s", 0, false),
    ("š", 0, false),
];

/// Stems Latvian words, Lucene's `LatvianStemmer`.
pub struct LatvianStemmer;

impl LatvianStemmer {
    /// Stems `s` in place, returning the new length. `s` keeps its characters
    /// past the returned length, exactly as Lucene's oversized buffer does.
    pub fn stem(s: &mut [char], len: usize) -> usize {
        let vowels = num_vowels(s, len);
        for &(affix, min_vowels, palatalizes) in &AFFIXES {
            let affix_len = affix.chars().count();
            if vowels > min_vowels && len >= affix_len + 3 && ends_with(&s[..len], affix) {
                let len = len - affix_len;
                return if palatalizes {
                    unpalatalize(s, len)
                } else {
                    len
                };
            }
        }
        len
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        let len = chars.len();
        let new_len = Self::stem(&mut chars, len);
        chars.truncate(new_len);
        chars.into_iter().collect()
    }
}

/// Undoes the palatalization a removed declension suffix introduced, Lucene's
/// `LatvianStemmer.unpalatalize`.
///
/// The ambiguous `s`/`t` → `š` and `d`/`z` → `ž` cases are intentionally not
/// handled.
fn unpalatalize(s: &mut [char], len: usize) -> usize {
    // If the char removed was `u`, the suffix was one of 2nd, 5th or 6th
    // declension genitive plural, the only cases where these two apply.
    if s[len] == 'u' {
        // kš -> kst
        if ends_with(&s[..len], "kš") {
            let len = len + 1;
            s[len - 2] = 's';
            s[len - 1] = 't';
            return len;
        }
        // ņņ -> nn
        if ends_with(&s[..len], "ņņ") {
            s[len - 2] = 'n';
            s[len - 1] = 'n';
            return len;
        }
    }
    if ends_with(&s[..len], "pj")
        || ends_with(&s[..len], "bj")
        || ends_with(&s[..len], "mj")
        || ends_with(&s[..len], "vj")
    {
        // A labial consonant plus j simply loses the j.
        return len - 1;
    }
    if ends_with(&s[..len], "šņ") {
        s[len - 2] = 's';
        s[len - 1] = 'n';
        return len;
    }
    if ends_with(&s[..len], "žņ") {
        s[len - 2] = 'z';
        s[len - 1] = 'n';
        return len;
    }
    if ends_with(&s[..len], "šļ") {
        s[len - 2] = 's';
        s[len - 1] = 'l';
        return len;
    }
    if ends_with(&s[..len], "žļ") {
        s[len - 2] = 'z';
        s[len - 1] = 'l';
        return len;
    }
    if ends_with(&s[..len], "ļņ") {
        s[len - 2] = 'l';
        s[len - 1] = 'n';
        return len;
    }
    if ends_with(&s[..len], "ļļ") {
        s[len - 2] = 'l';
        s[len - 1] = 'l';
        return len;
    }
    match s[len - 1] {
        'č' => s[len - 1] = 'c',
        'ļ' => s[len - 1] = 'l',
        'ņ' => s[len - 1] = 'n',
        _ => {}
    }
    len
}

/// Counts the Latvian vowels in `s[..len]`.
fn num_vowels(s: &[char], len: usize) -> usize {
    s[..len]
        .iter()
        .filter(|ch| matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'ā' | 'ī' | 'ē' | 'ū'))
        .count()
}

/// Stems every token with [`LatvianStemmer`], Lucene's `LatvianStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LatvianStemFilter;

impl LatvianStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        LatvianStemFilter
    }
}

impl TokenFilter for LatvianStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = LatvianStemmer::stem_str(&token.term);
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

    fn check_all(stem: fn(&str) -> String, pairs: &[(&str, &str)]) {
        for (word, expected) in pairs {
            assert_eq!(&stem(word), expected, "stemming {word:?}");
        }
    }

    fn token(term: &str) -> Token {
        Token {
            term: term.to_string(),
            ..Token::default()
        }
    }

    #[test]
    fn latvian_stemmer_strips_declension_endings() {
        check_all(
            LatvianStemmer::stem_str,
            &[
                // declension I
                ("tēvs", "tēv"),
                ("tēvus", "tēv"),
                ("tēvos", "tēv"),
                // declension II with palatalization
                ("lācis", "lāc"),
                ("lāču", "lāc"),
                ("akmeņu", "akmen"),
                ("akmeņiem", "akmen"),
                // declension III
                ("lietus", "liet"),
                ("lietum", "liet"),
                // declension IV
                ("lapa", "lap"),
                ("puikām", "puik"),
                // declension V
                ("egļu", "egl"),
                // declension VI
                ("govju", "gov"),
                // adjectives
                ("zilais", "zil"),
                ("zilajiem", "zil"),
            ],
        );
    }

    #[test]
    fn latvian_stemmer_unpalatalizes_but_keeps_ambiguity() {
        check_all(
            LatvianStemmer::stem_str,
            &[
                ("krāšņu", "krāsn"),
                ("zvaigžņu", "zvaigzn"),
                ("kāpšļu", "kāpsl"),
                ("zižļu", "zizl"),
                ("viļņu", "viln"),
                ("leļļu", "lell"),
                ("piņņu", "pinn"),
                ("rīkšu", "rīkst"),
            ],
        );
    }

    #[test]
    fn latvian_stemmer_requires_a_long_enough_stem_with_a_vowel() {
        check_all(
            LatvianStemmer::stem_str,
            &[
                // too short once the suffix is dropped
                ("usa", "usa"),
                // the stem has no vowel
                ("60ms", "60ms"),
                ("", ""),
            ],
        );
    }

    #[test]
    fn latvian_stem_filter_skips_keyword_tokens() {
        let filter = LatvianStemFilter::new();
        let tokens = filter.filter(vec![token("tēvus"), token("lācim")]);
        assert_eq!(tokens[0].term, "tēv");
        assert_eq!(tokens[1].term, "lāc");

        let marked = Token {
            keyword: true,
            ..token("tēvus")
        };
        assert_eq!(filter.filter(vec![marked])[0].term, "tēvus");
    }
}
