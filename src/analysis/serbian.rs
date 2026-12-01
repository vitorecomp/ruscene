//! The Serbian normalization filter, Lucene's
//! `org.apache.lucene.analysis.sr` package.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Rewrites a term to "bald" Latin, Lucene's
/// `SerbianNormalizationFilter` mapping.
///
/// Cyrillic is transliterated to Latin first; the Latin diacritics are then
/// removed, except that `ђ`/`đ` becomes `dj`, `љ` becomes `lj`, `њ` becomes
/// `nj` and `џ` becomes `dz`.
fn normalize(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for c in term.chars() {
        match c {
            'а' => out.push('a'),
            'б' => out.push('b'),
            'в' => out.push('v'),
            'г' => out.push('g'),
            'д' => out.push('d'),
            'ђ' | 'đ' => out.push_str("dj"),
            'е' => out.push('e'),
            'ж' | 'з' | 'ž' => out.push('z'),
            'и' => out.push('i'),
            'ј' => out.push('j'),
            'к' => out.push('k'),
            'л' => out.push('l'),
            'љ' => out.push_str("lj"),
            'м' => out.push('m'),
            'н' => out.push('n'),
            'њ' => out.push_str("nj"),
            'о' => out.push('o'),
            'п' => out.push('p'),
            'р' => out.push('r'),
            'с' => out.push('s'),
            'т' => out.push('t'),
            'ћ' | 'ц' | 'ч' | 'č' | 'ć' => out.push('c'),
            'у' => out.push('u'),
            'ф' => out.push('f'),
            'х' => out.push('h'),
            'џ' => out.push_str("dz"),
            'ш' | 'š' => out.push('s'),
            other => out.push(other),
        }
    }
    out
}

/// Normalizes the Serbian Cyrillic and Latin characters to "bald" Latin,
/// Lucene's `SerbianNormalizationFilter`.
///
/// Cyrillic characters are first converted to Latin; then, Latin characters
/// have their diacritics removed, with the exception of `đ`, which is converted
/// to `dj`. Input is expected to be lowercased.
#[derive(Clone, Copy, Debug, Default)]
pub struct SerbianNormalizationFilter;

impl SerbianNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        SerbianNormalizationFilter
    }
}

impl TokenFilter for SerbianNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = normalize(&token.term);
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
    use crate::analysis::WhitespaceTokenizer;
    use crate::analysis::tokenizer::Tokenizer;

    fn normalize_term(term: &str) -> String {
        SerbianNormalizationFilter::new().filter(WhitespaceTokenizer::new().tokenize(term))[0]
            .term
            .clone()
    }

    #[test]
    fn cyrillic_is_transliterated() {
        assert_eq!(normalize_term("ђорђе"), "djordje");
        assert_eq!(normalize_term("љубав"), "ljubav");
        assert_eq!(normalize_term("њњ"), "njnj");
        assert_eq!(normalize_term("џеп"), "dzep");
        assert_eq!(normalize_term("жеља"), "zelja");
    }

    #[test]
    fn latin_diacritics_are_removed() {
        assert_eq!(normalize_term("đak"), "djak");
        assert_eq!(normalize_term("žena"), "zena");
        assert_eq!(normalize_term("čaće"), "cace");
        assert_eq!(normalize_term("šuma"), "suma");
        assert_eq!(normalize_term("abc"), "abc");
    }
}
