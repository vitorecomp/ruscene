//! Automaton-driven pattern tokenizers, Lucene's
//! `org.apache.lucene.analysis.pattern`.
//!
//! [`SimplePatternTokenizer`] treats each match of a regular expression as a
//! token; [`SimplePatternSplitTokenizer`] treats each match as a separator and
//! emits the text between matches. Both compile the pattern with the crate's
//! automaton [`regexp`](crate::util::regexp) compiler and match greedily: at
//! each position the longest accepting run wins, and matches never overlap.
//!
//! A pattern that matches the empty string is rejected, because a match would
//! then consume nothing and never advance.

use std::fmt;

use crate::error::{Error, Result};
use crate::util::RunAutomaton;
use crate::util::regexp;

use super::tokenizer::{Token, Tokenizer};

/// Compiles `pattern` into a run automaton that does not accept the empty
/// string.
fn compile(pattern: &str) -> Result<RunAutomaton> {
    let automaton = regexp::compile(pattern)?;
    let run = RunAutomaton::new(automaton);
    if run.is_accept(run.start()) {
        return Err(Error::illegal_argument(
            "pattern tokenizer pattern must not match the empty string",
        ));
    }
    Ok(run)
}

/// The longest prefix of `chars[start..]` the automaton accepts, in characters.
///
/// Returns `None` when no non-empty prefix is accepted. Because
/// [`compile`] rejects an automaton that accepts the empty string, any match is
/// at least one character long.
fn longest_match(automaton: &RunAutomaton, chars: &[char], start: usize) -> Option<usize> {
    let mut state = automaton.start();
    let mut best = None;
    for (offset, &ch) in chars[start..].iter().enumerate() {
        state = automaton.step(state, ch as i32);
        if state < 0 {
            break;
        }
        if automaton.is_accept(state) {
            best = Some(offset + 1);
        }
    }
    best
}

/// The byte offset of each character, plus a final entry for the end of text.
fn char_offsets(chars: &[char]) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(chars.len() + 1);
    let mut offset = 0usize;
    for ch in chars {
        offsets.push(offset);
        offset += ch.len_utf8();
    }
    offsets.push(offset);
    offsets
}

/// A tokenizer that emits each match of a pattern as a token.
///
/// Lucene's `SimplePatternTokenizer`: matches are non-overlapping and greedy, so
/// a longer match always wins over a shorter one starting at the same position.
#[derive(Clone, Debug)]
pub struct SimplePatternTokenizer {
    automaton: RunAutomaton,
}

impl SimplePatternTokenizer {
    /// Compiles `pattern` into a tokenizing automaton.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `pattern` is malformed or matches
    /// the empty string.
    pub fn new(pattern: &str) -> Result<Self> {
        Ok(SimplePatternTokenizer {
            automaton: compile(pattern)?,
        })
    }
}

impl Tokenizer for SimplePatternTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        if text.is_empty() {
            return Vec::new();
        }
        let chars: Vec<char> = text.chars().collect();
        let offsets = char_offsets(&chars);

        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut start = 0usize;
        while start < chars.len() {
            match longest_match(&self.automaton, &chars, start) {
                Some(length) => {
                    let end = start + length;
                    tokens.push(Token::new(
                        chars[start..end].iter().collect(),
                        position,
                        offsets[start],
                        offsets[end],
                    ));
                    position += 1;
                    start = end;
                }
                None => start += 1,
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(self.clone())
    }
}

/// A tokenizer that splits text on a pattern, emitting the text between
/// matches.
///
/// Lucene's `SimplePatternSplitTokenizer`: each (greedy, non-overlapping) match
/// of the pattern is a separator and the text between separators becomes a
/// token. A separator at the start or end of the text, or two adjacent
/// separators, produce no empty token.
#[derive(Clone, Debug)]
pub struct SimplePatternSplitTokenizer {
    automaton: RunAutomaton,
}

impl SimplePatternSplitTokenizer {
    /// Compiles `pattern` into a splitting automaton.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `pattern` is malformed or matches
    /// the empty string.
    pub fn new(pattern: &str) -> Result<Self> {
        Ok(SimplePatternSplitTokenizer {
            automaton: compile(pattern)?,
        })
    }
}

impl Tokenizer for SimplePatternSplitTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        if text.is_empty() {
            return Vec::new();
        }
        let chars: Vec<char> = text.chars().collect();
        let offsets = char_offsets(&chars);

        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut start = 0usize;
        let mut upto = 0usize;
        while upto < chars.len() {
            match longest_match(&self.automaton, &chars, upto) {
                Some(length) => {
                    if upto > start {
                        tokens.push(Token::new(
                            chars[start..upto].iter().collect(),
                            position,
                            offsets[start],
                            offsets[upto],
                        ));
                        position += 1;
                    }
                    upto += length;
                    start = upto;
                }
                None => upto += 1,
            }
        }
        if start < chars.len() {
            tokens.push(Token::new(
                chars[start..].iter().collect(),
                position,
                offsets[start],
                offsets[chars.len()],
            ));
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(self.clone())
    }
}

impl fmt::Display for SimplePatternTokenizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SimplePatternTokenizer")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|token| token.term.as_str()).collect()
    }

    #[test]
    fn pattern_tokenizer_emits_each_match() {
        let tokenizer = SimplePatternTokenizer::new("[a-z]+").unwrap();
        let tokens = tokenizer.tokenize("abc123def");
        assert_eq!(terms(&tokens), ["abc", "def"]);
        assert_eq!(tokens[0].position, 0);
        assert_eq!(tokens[1].position, 1);
        assert_eq!((tokens[0].start_offset, tokens[0].end_offset), (0, 3));
        assert_eq!((tokens[1].start_offset, tokens[1].end_offset), (6, 9));
    }

    #[test]
    fn pattern_tokenizer_matches_greedily() {
        // The longest accepted run wins, so `a+` swallows the whole run.
        let tokenizer = SimplePatternTokenizer::new("a+").unwrap();
        assert_eq!(terms(&tokenizer.tokenize("aaabaaa")), ["aaa", "aaa"]);
    }

    #[test]
    fn pattern_tokenizer_alternation_is_leftmost_longest() {
        let tokenizer = SimplePatternTokenizer::new("(foo|bar)").unwrap();
        assert_eq!(terms(&tokenizer.tokenize("foobar baz")), ["foo", "bar"]);
    }

    #[test]
    fn split_tokenizer_emits_text_between_matches() {
        let tokenizer = SimplePatternSplitTokenizer::new("[ \t\r\n]+").unwrap();
        assert_eq!(
            terms(&tokenizer.tokenize("  hello   world ")),
            ["hello", "world"]
        );
    }

    #[test]
    fn split_tokenizer_skips_empty_runs() {
        let tokenizer = SimplePatternSplitTokenizer::new(",").unwrap();
        let tokens = tokenizer.tokenize("a,b,,c");
        assert_eq!(terms(&tokens), ["a", "b", "c"]);
        assert_eq!(tokens[1].position, 1);
        assert_eq!(tokens[2].position, 2);
        assert_eq!((tokens[2].start_offset, tokens[2].end_offset), (5, 6));
    }

    #[test]
    fn empty_string_matching_patterns_are_rejected() {
        assert!(matches!(
            SimplePatternTokenizer::new("a*"),
            Err(Error::IllegalArgument(_))
        ));
        assert!(matches!(
            SimplePatternSplitTokenizer::new("[a-z]*"),
            Err(Error::IllegalArgument(_))
        ));
    }

    #[test]
    fn empty_text_yields_no_tokens() {
        let tokenizer = SimplePatternTokenizer::new("[a-z]+").unwrap();
        assert!(tokenizer.tokenize("").is_empty());
        let splitter = SimplePatternSplitTokenizer::new(",").unwrap();
        assert!(splitter.tokenize("").is_empty());
    }

    #[test]
    fn split_tokenizer_handles_multibyte_offsets() {
        let tokenizer = SimplePatternSplitTokenizer::new(":").unwrap();
        let tokens = tokenizer.tokenize("é:ß");
        assert_eq!(terms(&tokens), ["é", "ß"]);
        // "é" is two bytes, so the second token starts at byte 3.
        assert_eq!((tokens[1].start_offset, tokens[1].end_offset), (3, 5));
    }

    #[test]
    fn pattern_tokenizer_composes_with_filters() {
        use super::super::analyzer::{Analyzer, TokenizerAnalyzer};
        use super::super::token_filter::LowerCaseFilter;

        let analyzer = TokenizerAnalyzer::new(SimplePatternTokenizer::new("[A-Za-z]+").unwrap())
            .with_filter(LowerCaseFilter::new());
        let tokens = analyzer.analyze("body", "Foo BAR");
        assert_eq!(terms(&tokens), ["foo", "bar"]);
    }
}
