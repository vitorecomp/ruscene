//! Lucene's `StandardAnalyzer`, the default analyzer.
//!
//! The full analyzer applies Unicode text segmentation, lowercasing and a stop
//! word filter. This port's implementation is deliberately simple but
//! compatible in spirit: text is split into runs of alphanumeric characters and
//! lowercased. Positions advance by one per token and character offsets are
//! preserved.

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
    /// else separates them.
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut start: Option<usize> = None;

        for (offset, ch) in text.char_indices() {
            if ch.is_alphanumeric() {
                if start.is_none() {
                    start = Some(offset);
                }
            } else if let Some(begin) = start.take() {
                tokens.push(make_token(text, begin, offset, position));
                position += 1;
            }
        }
        if let Some(begin) = start {
            tokens.push(make_token(text, begin, text.len(), position));
        }

        tokens
    }

    /// Splits `text` and collects just the term strings.
    pub fn terms(&self, text: &str) -> Vec<String> {
        self.tokenize(text)
            .into_iter()
            .map(|token| token.term)
            .collect()
    }
}

fn make_token(text: &str, start: usize, end: usize, position: i32) -> Token {
    Token {
        term: text[start..end].to_lowercase(),
        position,
        start_offset: start,
        end_offset: end,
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
