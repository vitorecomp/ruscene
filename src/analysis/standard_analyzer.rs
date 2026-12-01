//! Lucene's `StandardAnalyzer`, the default analyzer.
//!
//! The full analyzer applies Unicode text segmentation, lowercasing and a stop
//! word filter. This port's implementation is deliberately simple but
//! compatible in spirit: text is split into runs of alphanumeric characters and
//! lowercased, with an apostrophe kept inside a word when it falls between two
//! alphanumeric characters. Positions advance by one per token and character
//! offsets are preserved.

use super::tokenizer::Token;

/// Splits and normalises text into indexable terms.
#[derive(Clone, Copy, Debug, Default)]
pub struct StandardAnalyzer;

impl StandardAnalyzer {
    /// Creates a new analyzer with the default (empty) stop word set.
    pub const fn new() -> Self {
        StandardAnalyzer
    }

    /// Splits `text` into lowercased alphanumeric tokens.
    ///
    /// Runs of `char::is_alphanumeric` characters become tokens; everything
    /// else separates them. An apostrophe (`'` or `’`) is part of the run when
    /// it sits between two alphanumeric characters, so `l'avion`, `don't` and
    /// `aujourd’hui` stay whole — Lucene's `StandardTokenizer` does the same,
    /// and the elision filters of the Romance analyzers depend on it.
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut start: Option<usize> = None;
        let mut previous_was_alphanumeric = false;

        for (index, &(offset, ch)) in chars.iter().enumerate() {
            let is_word = ch.is_alphanumeric()
                || (matches!(ch, '\'' | '\u{2019}')
                    && previous_was_alphanumeric
                    && chars
                        .get(index + 1)
                        .is_some_and(|&(_, next)| next.is_alphanumeric()));
            if is_word {
                if start.is_none() {
                    start = Some(offset);
                }
                previous_was_alphanumeric = ch.is_alphanumeric();
            } else if let Some(begin) = start.take() {
                tokens.push(make_token(text, begin, offset, position));
                position += 1;
                previous_was_alphanumeric = false;
            }
        }
        if let Some(begin) = start {
            tokens.push(make_token(text, begin, text.len(), position));
        }

        tokens
    }
}

fn make_token(text: &str, start: usize, end: usize, position: i32) -> Token {
    Token {
        term: text[start..end].to_lowercase(),
        position,
        start_offset: start,
        end_offset: end,
        ..Token::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_on_non_alphanumeric_and_lowercases() {
        let analyzer = StandardAnalyzer::new();
        let tokens = analyzer.tokenize("The Quick, brown-fox!");
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["the", "quick", "brown", "fox"]);

        let positions: Vec<i32> = tokens.iter().map(|token| token.position).collect();
        assert_eq!(positions, [0, 1, 2, 3]);
    }

    #[test]
    fn keeps_an_apostrophe_inside_a_word() {
        let analyzer = StandardAnalyzer::new();
        let terms = |text: &str| -> Vec<String> {
            analyzer
                .tokenize(text)
                .into_iter()
                .map(|token| token.term)
                .collect()
        };
        assert_eq!(terms("l'avion"), ["l'avion"]);
        assert_eq!(terms("aujourd\u{2019}hui"), ["aujourd\u{2019}hui"]);
        assert_eq!(terms("don't stop"), ["don't", "stop"]);
        // A leading or trailing apostrophe is still a separator.
        assert_eq!(terms("'quoted'"), ["quoted"]);
    }

    #[test]
    fn records_offsets() {
        let analyzer = StandardAnalyzer::new();
        let tokens = analyzer.tokenize("hi there");
        assert_eq!(tokens[0].start_offset, 0);
        assert_eq!(tokens[0].end_offset, 2);
        assert_eq!(tokens[1].start_offset, 3);
        assert_eq!(tokens[1].end_offset, 8);
    }

    #[test]
    fn empty_text_has_no_tokens() {
        assert!(StandardAnalyzer::new().tokenize("   ").is_empty());
        assert!(StandardAnalyzer::new().tokenize("").is_empty());
    }
}
