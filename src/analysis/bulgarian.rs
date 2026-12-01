//! The Bulgarian light stemmer, Lucene's `org.apache.lucene.analysis.bg.BulgarianStemmer`.
//!
//! Implements the algorithm of *Searching Strategies for the Bulgarian
//! Language* (Savoy): a small set of rules that conflate the plural, the
//! definite article and a few exceptional consonant rewrites (`ци`→`к`,
//! `зи`→`г`, `си`→`х`, `ен`→`н`), plus the deletion of a `ъ` in the penultimate
//! position. The stemmer is deliberately conservative — words shorter than four
//! characters are returned untouched.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Whether `word` ends with `suffix`.
fn ends_with(word: &[char], suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    word.len() >= suffix.len() && word[word.len() - suffix.len()..] == suffix[..]
}

/// Stems Bulgarian words, Lucene's `BulgarianStemmer`.
pub struct BulgarianStemmer;

impl BulgarianStemmer {
    /// Stems `s[..len]` in place, returning the new length. The characters past
    /// the returned length are left untouched, as Lucene's oversized buffer is.
    pub fn stem(s: &mut [char], len: usize) -> usize {
        if len < 4 {
            return len;
        }
        if len > 5 && ends_with(&s[..len], "ища") {
            return len - 3;
        }
        let mut len = remove_article(&s[..len], len);
        len = remove_plural(s, len);
        if len > 3 {
            if ends_with(&s[..len], "я") {
                len -= 1;
            }
            if ends_with(&s[..len], "а") || ends_with(&s[..len], "о") || ends_with(&s[..len], "е")
            {
                len -= 1;
            }
        }
        // The paper duplicates the `ен -> н` rule; Lucene fixes the duplication.
        if len > 4 && ends_with(&s[..len], "ен") {
            s[len - 2] = 'н';
            len -= 1;
        }
        if len > 5 && s[len - 2] == 'ъ' {
            // Replace `ъN` with `N`.
            s[len - 2] = s[len - 1];
            len -= 1;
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

/// Removes the definite article, Lucene's `BulgarianStemmer.removeArticle`.
fn remove_article(s: &[char], len: usize) -> usize {
    if len > 6 && ends_with(&s[..len], "ият") {
        return len - 3;
    }
    if len > 5
        && (ends_with(&s[..len], "ът")
            || ends_with(&s[..len], "то")
            || ends_with(&s[..len], "те")
            || ends_with(&s[..len], "та")
            || ends_with(&s[..len], "ия"))
    {
        return len - 2;
    }
    if len > 4 && ends_with(&s[..len], "ят") {
        return len - 2;
    }
    len
}

/// Removes the plural, Lucene's `BulgarianStemmer.removePlural`.
fn remove_plural(s: &mut [char], len: usize) -> usize {
    if len > 6 {
        if ends_with(&s[..len], "овци") {
            return len - 3; // replace with о
        }
        if ends_with(&s[..len], "ове") {
            return len - 3;
        }
        if ends_with(&s[..len], "еве") {
            s[len - 3] = 'й'; // replace with й
            return len - 2;
        }
    }
    if len > 5 {
        if ends_with(&s[..len], "ища") {
            return len - 3;
        }
        if ends_with(&s[..len], "та") {
            return len - 2;
        }
        if ends_with(&s[..len], "ци") {
            s[len - 2] = 'к'; // replace with к
            return len - 1;
        }
        if ends_with(&s[..len], "зи") {
            s[len - 2] = 'г'; // replace with г
            return len - 1;
        }
        if s[len - 3] == 'е' && s[len - 1] == 'и' {
            s[len - 3] = 'я'; // replace е with я, remove и
            return len - 1;
        }
    }
    if len > 4 {
        if ends_with(&s[..len], "си") {
            s[len - 2] = 'х'; // replace with х
            return len - 1;
        }
        if ends_with(&s[..len], "и") {
            return len - 1;
        }
    }
    len
}

/// Stems every token with [`BulgarianStemmer`], Lucene's `BulgarianStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BulgarianStemFilter;

impl BulgarianStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        BulgarianStemFilter
    }
}

impl TokenFilter for BulgarianStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = BulgarianStemmer::stem_str(&token.term);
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

    fn check_all(pairs: &[(&str, &str)]) {
        for (word, expected) in pairs {
            assert_eq!(
                &BulgarianStemmer::stem_str(word),
                expected,
                "stemming {word:?}"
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
    fn bulgarian_stemmer_conflates_masculine_nouns() {
        check_all(&[
            ("град", "град"),
            ("града", "град"),
            ("градът", "град"),
            ("градове", "град"),
            ("градовете", "град"),
            // -ища pattern
            ("пътят", "път"),
            ("пътища", "път"),
            ("пътищата", "път"),
            // -чета pattern
            ("градовце", "градовц"),
            ("градовцете", "градовц"),
            // -овци pattern
            ("дядо", "дяд"),
            ("дядовци", "дяд"),
            // too short to remove -ът
            ("мъжът", "мъжът"),
        ]);
    }

    #[test]
    fn bulgarian_stemmer_handles_feminine_and_neuter_nouns() {
        check_all(&[
            ("вестта", "вест"),
            ("вести", "вест"),
            ("дървото", "дърв"),
            ("дърветата", "дърв"),
            ("морето", "мор"),
            ("моретата", "мор"),
            ("изключение", "изключени"),
            ("изключението", "изключени"),
        ]);
    }

    #[test]
    fn bulgarian_stemmer_rewrites_consonants() {
        check_all(&[
            // ци -> к
            ("собственици", "собственик"),
            // зи -> г
            ("подлози", "подлог"),
            // си -> х
            ("кожуси", "кожух"),
            // ъ deletion
            ("център", "центр"),
            ("центрове", "центр"),
            // е*и -> я*
            ("промени", "промян"),
            // ен -> н
            ("песен", "песн"),
            ("песни", "песн"),
            // -еве -> й
            ("строеве", "строй"),
        ]);
    }

    #[test]
    fn bulgarian_stem_filter_skips_keyword_tokens() {
        let filter = BulgarianStemFilter::new();
        assert_eq!(filter.filter(vec![token("градовете")])[0].term, "град");

        let marked = Token {
            keyword: true,
            ..token("градовете")
        };
        assert_eq!(filter.filter(vec![marked])[0].term, "градовете");

        // Very short terms and the empty term pass through untouched.
        assert_eq!(BulgarianStemmer::stem_str(""), "");
        assert_eq!(BulgarianStemmer::stem_str("тя"), "тя");
    }
}
