//! The suggesting stop filter, Lucene's `suggest.analyzing.SuggestStopFilter`.
//!
//! A query analyzer removes stop words so a query "find the popsicle" searches
//! for `find` and `popsicle`. That is wrong when the stop word is what the user
//! is still typing: "find the" should suggest completions of "fin" and "the",
//! not of "fin" alone. This filter therefore keeps a **final** stop word and
//! marks it a keyword, so the stemmer leaves it alone either; an *interior*
//! stop word is dropped exactly as [`StopFilter`] would drop it.
//!
//! Lucene decides "is this the final token, or was it followed by a separator?"
//! by comparing the token stream's final end offset with the token's. A ruscene
//! filter receives a `Vec` of tokens with no reader to ask, so
//! [`TokenFilter::filter`] takes the simpler reading and always keeps a trailing
//! stop word; [`SuggestStopFilter::filter_with_final_offset`] reproduces
//! Lucene's exact decision when the caller does know the stream's end offset.
//!
//! Position gaps come for free here: a dropped token simply is not in the
//! result, and the surviving tokens keep the positions they were tokenized at,
//! where Lucene has to fold the skipped increments into the next token.

use std::collections::BTreeSet;

use crate::analysis::token_filter::{ENGLISH_STOP_WORDS, TokenFilter};
use crate::analysis::tokenizer::Token;

/// Like [`StopFilter`], but keeps a trailing stop word instead of removing it.
///
/// [`StopFilter`]: crate::analysis::token_filter::StopFilter
#[derive(Clone, Debug, Default)]
pub struct SuggestStopFilter {
    words: BTreeSet<String>,
}

impl SuggestStopFilter {
    /// Creates a filter keeping the trailing word when it is in `words`.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SuggestStopFilter {
            words: words.into_iter().map(Into::into).collect(),
        }
    }

    /// Creates a filter whose words are compared case-insensitively, as when
    /// Lucene's `CharArraySet` was built with `ignoreCase`.
    ///
    /// The words are lowercased here; the tokens are expected to have been
    /// lowercased already by an upstream
    /// [`LowerCaseFilter`](crate::analysis::token_filter::LowerCaseFilter), just
    /// as [`StopFilter::new_ignore_case`](crate::analysis::token_filter::StopFilter::new_ignore_case)
    /// expects.
    pub fn new_ignore_case<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SuggestStopFilter {
            words: words
                .into_iter()
                .map(|word| word.into().to_lowercase())
                .collect(),
        }
    }

    /// The standard English stop word set, the same list
    /// [`StopFilter::english`](crate::analysis::token_filter::StopFilter::english)
    /// uses.
    pub fn english() -> Self {
        SuggestStopFilter::new(ENGLISH_STOP_WORDS)
    }

    /// Whether `word` is one of the stopped words.
    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(word)
    }

    /// Filters `tokens`, knowing the source text ended at `final_end_offset`.
    ///
    /// This is Lucene's exact decision: a final stop word is kept only when
    /// nothing followed it in the source — that is, when its own end offset
    /// reaches the stream's. Text after it means it *was* followed by a
    /// separator, so it is dropped like any other stop word.
    pub fn filter_with_final_offset(
        &self,
        tokens: Vec<Token>,
        final_end_offset: usize,
    ) -> Vec<Token> {
        self.run(tokens, Some(final_end_offset))
    }

    /// The shared implementation; `final_end_offset` of `None` keeps a trailing
    /// stop word unconditionally.
    fn run(&self, tokens: Vec<Token>, final_end_offset: Option<usize>) -> Vec<Token> {
        let last = tokens.len().saturating_sub(1);
        let mut kept = Vec::with_capacity(tokens.len());
        for (index, mut token) in tokens.into_iter().enumerate() {
            if !self.contains(&token.term) {
                kept.push(token);
                continue;
            }
            if index != last {
                // An interior stop word: dropped, leaving its position gap.
                continue;
            }
            // The stream's last token looks like a stop word. Keep it — the
            // user may still be typing it — unless the source continued past
            // it, which means it was a real stop word after all.
            let followed_by_a_separator =
                final_end_offset.is_some_and(|end| end > token.end_offset);
            if !followed_by_a_separator {
                token.keyword = true;
                kept.push(token);
            }
        }
        kept
    }
}

impl TokenFilter for SuggestStopFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        self.run(tokens, None)
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(term: &str, position: i32, start: usize, end: usize) -> Token {
        Token {
            term: term.to_string(),
            position,
            start_offset: start,
            end_offset: end,
            ..Token::default()
        }
    }

    /// "find the": two tokens, the last ending exactly at the text's end.
    fn find_the() -> Vec<Token> {
        vec![token("find", 0, 0, 4), token("the", 1, 5, 8)]
    }

    /// "find the popsicle": the stop word sits between two words.
    fn find_the_popsicle() -> Vec<Token> {
        vec![
            token("find", 0, 0, 4),
            token("the", 1, 5, 8),
            token("popsicle", 2, 9, 17),
        ]
    }

    #[test]
    fn an_interior_stop_word_is_dropped() {
        let filter = SuggestStopFilter::english();
        let kept = filter.filter(find_the_popsicle());
        let terms: Vec<&str> = kept.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, vec!["find", "popsicle"]);
        // The dropped token left its gap: positions still skip 1.
        assert_eq!(kept[1].position, 2);
        assert!(kept.iter().all(|token| !token.keyword));
    }

    #[test]
    fn a_trailing_stop_word_is_kept_and_marked_keyword() {
        let filter = SuggestStopFilter::english();
        let kept = filter.filter(find_the());
        let terms: Vec<&str> = kept.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, vec!["find", "the"]);
        assert!(!kept[0].keyword);
        assert!(kept[1].keyword, "stemmers must skip the trailing stop word");
    }

    #[test]
    fn a_trailing_stop_word_followed_by_a_separator_is_dropped() {
        let filter = SuggestStopFilter::english();
        // "find the " — the stream ends at 9, one past the token's 8.
        let kept = filter.filter_with_final_offset(find_the(), 9);
        let terms: Vec<&str> = kept.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, vec!["find"]);

        // Without the trailing separator, the same tokens keep the stop word.
        let kept = filter.filter_with_final_offset(find_the(), 8);
        assert_eq!(kept.len(), 2);
        assert!(kept[1].keyword);
    }

    #[test]
    fn trailing_punctuation_does_not_count_as_a_separator_suffix() {
        let filter = SuggestStopFilter::english();
        // "find the" typed with the cursor before punctuation: the stream ends
        // exactly at the token, so it stays.
        let kept = filter.filter_with_final_offset(find_the(), 8);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn a_non_stop_word_is_untouched() {
        let filter = SuggestStopFilter::english();
        let kept = filter.filter(vec![token("popsicle", 0, 0, 8)]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].term, "popsicle");
        assert!(!kept[0].keyword);
    }

    #[test]
    fn a_single_token_that_is_a_stop_word_is_kept() {
        let filter = SuggestStopFilter::english();
        let kept = filter.filter(vec![token("the", 0, 0, 3)]);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].keyword);
    }

    #[test]
    fn several_interior_stop_words_are_all_dropped() {
        let filter = SuggestStopFilter::new(["the", "of", "and"]);
        let tokens = vec![
            token("the", 0, 0, 3),
            token("of", 1, 4, 6),
            token("and", 2, 7, 10),
            token("rust", 3, 11, 15),
        ];
        let kept = filter.filter(tokens);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].term, "rust");
        assert_eq!(kept[0].position, 3);
    }

    #[test]
    fn case_insensitive_words_match_a_lowercased_token() {
        // `new_ignore_case` lowercases the words, so it pairs with an upstream
        // LowerCaseFilter, exactly like `StopFilter::new_ignore_case`.
        let filter = SuggestStopFilter::new_ignore_case(["THE"]);
        assert!(filter.contains("the"));
        let kept = filter.filter(vec![token("the", 0, 0, 3)]);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].keyword);
    }

    #[test]
    fn empty_input_is_empty_output() {
        let filter = SuggestStopFilter::english();
        assert!(filter.filter(Vec::new()).is_empty());
        assert!(filter.filter_with_final_offset(Vec::new(), 0).is_empty());
    }

    #[test]
    fn the_shared_english_list_is_the_stop_analyzer_list() {
        let filter = SuggestStopFilter::english();
        assert!(filter.contains("the"));
        assert!(filter.contains("with"));
        assert!(!filter.contains("popsicle"));
        assert_eq!(ENGLISH_STOP_WORDS.len(), 33);
    }
}
