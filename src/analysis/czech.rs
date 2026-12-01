//! The Czech stemmer, Lucene's `org.apache.lucene.analysis.cz.CzechStemmer`.
//!
//! A single rule-based pass that conflates the case endings, possessive
//! suffixes and final soft consonants of Czech nouns and adjectives:
//!
//! 1. [`remove_case`] strips one plural/oblique case ending,
//! 2. [`remove_possessives`] strips one `-ov`/`-in`/`-ův` possessive suffix,
//! 3. [`normalize`] maps the remaining final consonant onto a common one
//!    (`č`→`k`, `ž`→`h`, `čt`→`ck`, `št`→`sk`) and drops a final `e`.
//!
//! The stemmer expects lowercased input *with* its diacritics; the analyzer
//! [`CzechStemFilter`] is placed after the lowercase and stop filters for this
//! reason.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Whether `word` ends with `suffix`.
fn ends_with(word: &[char], suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    word.len() >= suffix.len() && word[word.len() - suffix.len()..] == suffix[..]
}

/// Stems Czech words, Lucene's `CzechStemmer`.
pub struct CzechStemmer;

impl CzechStemmer {
    /// The three-character case endings.
    const CASE_3: [&'static str; 25] = [
        "ech", "ich", "ích", "ého", "ěmi", "emi", "ému", "ěte", "ete", "ěti", "eti", "ího", "iho",
        "ími", "ímu", "imu", "ách", "ata", "aty", "ých", "ama", "ami", "ové", "ovi", "ými",
    ];

    /// The two-character case endings.
    const CASE_2: [&'static str; 12] = [
        "em", "es", "ém", "ím", "ům", "at", "ám", "os", "us", "ým", "mi", "ou",
    ];

    /// Stems `word` in place.
    pub fn stem(word: &mut Vec<char>) {
        remove_case(word);
        remove_possessives(word);
        if !word.is_empty() {
            normalize(word);
        }
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        Self::stem(&mut chars);
        chars.into_iter().collect()
    }
}

/// Strips a single case ending, Lucene's `CzechStemmer.removeCase`.
fn remove_case(word: &mut Vec<char>) {
    let len = word.len();
    if len > 7 && ends_with(word, "atech") {
        word.truncate(len - 5);
        return;
    }
    if len > 6 && (ends_with(word, "ětem") || ends_with(word, "etem") || ends_with(word, "atům"))
    {
        word.truncate(len - 4);
        return;
    }
    if len > 5
        && CzechStemmer::CASE_3
            .iter()
            .any(|suffix| ends_with(word, suffix))
    {
        word.truncate(len - 3);
        return;
    }
    if len > 4
        && CzechStemmer::CASE_2
            .iter()
            .any(|suffix| ends_with(word, suffix))
    {
        word.truncate(len - 2);
        return;
    }
    if len > 3
        && matches!(
            word[len - 1],
            'a' | 'e' | 'i' | 'o' | 'u' | 'ů' | 'y' | 'á' | 'é' | 'í' | 'ý' | 'ě'
        )
    {
        word.truncate(len - 1);
    }
}

/// Strips a possessive suffix, Lucene's `CzechStemmer.removePossessives`.
fn remove_possessives(word: &mut Vec<char>) {
    let len = word.len();
    if len > 5 && (ends_with(word, "ov") || ends_with(word, "in") || ends_with(word, "ův")) {
        word.truncate(len - 2);
    }
}

/// Normalizes the final consonant, Lucene's `CzechStemmer.normalize`.
fn normalize(word: &mut Vec<char>) {
    let len = word.len();
    if ends_with(word, "čt") {
        // čt -> ck
        word[len - 2] = 'c';
        word[len - 1] = 'k';
        return;
    }
    if ends_with(word, "št") {
        // št -> sk
        word[len - 2] = 's';
        word[len - 1] = 'k';
        return;
    }
    match word[len - 1] {
        // [cč] -> k
        'c' | 'č' => {
            word[len - 1] = 'k';
            return;
        }
        // [zž] -> h
        'z' | 'ž' => {
            word[len - 1] = 'h';
            return;
        }
        _ => {}
    }
    if len > 1 && word[len - 2] == 'e' {
        // e* -> *
        word[len - 2] = word[len - 1];
        word.truncate(len - 1);
        return;
    }
    if len > 2 && word[len - 2] == 'ů' {
        // *ů* -> *o*
        word[len - 2] = 'o';
    }
}

/// Stems every token with [`CzechStemmer`], Lucene's `CzechStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CzechStemFilter;

impl CzechStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        CzechStemFilter
    }
}

impl TokenFilter for CzechStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = CzechStemmer::stem_str(&token.term);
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
    fn czech_stemmer_conflates_case_endings() {
        check_all(
            CzechStemmer::stem_str,
            &[
                // animate and inanimate masculine nouns
                ("pán", "pán"),
                ("páni", "pán"),
                ("pánové", "pán"),
                ("pánů", "pán"),
                ("hrad", "hrad"),
                ("hrady", "hrad"),
                ("hradům", "hrad"),
                // soft consonants normalize to a common one
                ("muž", "muh"),
                ("mužů", "muh"),
                ("stroj", "stroj"),
                ("stroji", "stroj"),
                // feminine nouns
                ("kost", "kost"),
                ("kostmi", "kost"),
                ("růže", "růh"),
                ("růžích", "růh"),
                ("žena", "žn"),
                ("ženou", "žn"),
                // neuter nouns
                ("město", "měst"),
                ("městy", "měst"),
                ("stavení", "stavn"),
            ],
        );
    }

    #[test]
    fn czech_stemmer_handles_possessives_and_normalizes() {
        check_all(
            CzechStemmer::stem_str,
            &[
                ("karlův", "karl"),
                ("jazykový", "jazyk"),
                // final soft consonants map onto hard ones
                ("kniha", "knih"),
                ("knize", "knih"),
                ("mazat", "mah"),
                ("mažu", "mah"),
                ("kluk", "kluk"),
                ("klucích", "kluk"),
                ("hezký", "hezk"),
                ("hezčí", "hezk"),
                ("anglický", "anglick"),
                ("angličtí", "anglick"),
                // `ů` in the penultimate position becomes `o`
                ("hůl", "hol"),
                ("hole", "hol"),
                // an `e` in the penultimate position is dropped
                ("deska", "desk"),
                ("desek", "desk"),
                // very short words are left alone
                ("e", "e"),
                ("zi", "zi"),
                ("", ""),
            ],
        );
    }

    #[test]
    fn czech_stem_filter_skips_keyword_tokens() {
        let filter = CzechStemFilter::new();
        let tokens = filter.filter(vec![token("pánové"), token("hrady")]);
        assert_eq!(tokens[0].term, "pán");
        assert_eq!(tokens[1].term, "hrad");

        let marked = Token {
            keyword: true,
            ..token("pánové")
        };
        assert_eq!(filter.filter(vec![marked])[0].term, "pánové");
    }
}
