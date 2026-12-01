//! Tokens, the tokenizer contract, and the standard tokenizers.
//!
//! Lucene streams tokens through `TokenStream`/`TokenStreamComponents` and
//! splits tokenization from filtering: a [`Tokenizer`] turns raw text into
//! tokens, then [`TokenFilter`s](super::TokenFilter) reshape them. This port
//! mirrors that split with an owned `Vec<Token>` at each step; a streaming
//! interface can be layered on later without changing the on-disk terms.

use std::collections::BTreeSet;
use std::fmt;

use crate::util::BytesRef;

/// One analyzed term, with its position, character offsets, and the optional
/// attributes Lucene carries alongside the term text (position length, payload,
/// and token type).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// The normalized term text.
    pub term: String,
    /// The position of this term within the field (0-based).
    pub position: i32,
    /// Byte offset of the term's first character in the source text.
    pub start_offset: usize,
    /// Byte offset one past the term's last character.
    pub end_offset: usize,
    /// How many positions this token spans; `1` except for multi-token graphs
    /// such as shingles and common grams (Lucene's `PositionLengthAttribute`).
    pub position_length: i32,
    /// An optional single-payload byte sequence (Lucene's `PayloadAttribute`).
    pub payload: Option<BytesRef>,
    /// The token's category, e.g. `"word"` or `"num"` (Lucene's
    /// `TypeAttribute`, defaulting to `"word"`).
    pub token_type: String,
    /// Whether the token is protected from stemming (Lucene's
    /// [`KeywordAttribute`](https://lucene.apache.org/core/10_0_0/core/org/apache/lucene/analysis/tokenattributes/KeywordAttribute.html)).
    ///
    /// Keyword marker filters set it, and stemmers such as
    /// [`PorterStemFilter`](super::token_filter::PorterStemFilter) skip tokens
    /// that carry it.
    pub keyword: bool,
}

impl Default for Token {
    /// A token with no text or position, `position_length` of `1`, no payload,
    /// the `"word"` type, and no keyword attribute — the attribute defaults
    /// Lucene starts from.
    fn default() -> Self {
        Token {
            term: String::new(),
            position: 0,
            start_offset: 0,
            end_offset: 0,
            position_length: 1,
            payload: None,
            token_type: "word".to_string(),
            keyword: false,
        }
    }
}

impl Token {
    /// Creates a token from the required core fields, filling the optional
    /// attributes with their defaults.
    pub fn new(term: String, position: i32, start_offset: usize, end_offset: usize) -> Self {
        Token {
            term,
            position,
            start_offset,
            end_offset,
            ..Token::default()
        }
    }

    /// Sets the position length (how many positions the token spans).
    ///
    /// Lucene requires at least `1`; a smaller value would corrupt phrase
    /// matching, so it is only checked in debug builds.
    pub fn with_position_length(mut self, position_length: i32) -> Self {
        debug_assert!(position_length >= 1, "position_length must be at least 1");
        self.position_length = position_length;
        self
    }

    /// Attaches a payload to the token.
    pub fn with_payload(mut self, payload: BytesRef) -> Self {
        self.payload = Some(payload);
        self
    }

    /// Sets the token's category.
    pub fn with_token_type(mut self, token_type: impl Into<String>) -> Self {
        self.token_type = token_type.into();
        self
    }

    /// Marks or clears the keyword attribute, protecting the token from
    /// stemming.
    pub fn with_keyword(mut self, keyword: bool) -> Self {
        self.keyword = keyword;
        self
    }

    /// Whether the token is protected from stemming.
    pub fn is_keyword(&self) -> bool {
        self.keyword
    }
}

/// Splits raw text into a first draft of tokens.
pub trait Tokenizer: fmt::Debug + Send + Sync {
    /// Tokenizes `text`, in order, assigning positions and offsets.
    fn tokenize(&self, text: &str) -> Vec<Token>;

    /// Duplicates this tokenizer.
    fn clone_box(&self) -> Box<dyn Tokenizer>;
}

impl Clone for Box<dyn Tokenizer> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// An empty-text guard shared by the tokenizers: no text, no tokens.
fn none_if_empty(text: &str) -> bool {
    text.is_empty()
}

/// Builds a token spanning `text[start..end]` with the given term text.
fn token(term: String, start: usize, end: usize, position: i32) -> Token {
    Token::new(term, position, start, end)
}

/// Splits text on whitespace, preserving case.
///
/// Lucene's `WhitespaceTokenizer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WhitespaceTokenizer;

impl WhitespaceTokenizer {
    /// Creates a whitespace tokenizer.
    pub const fn new() -> Self {
        WhitespaceTokenizer
    }
}

impl Tokenizer for WhitespaceTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut position = 0i32;
        let mut start: Option<usize> = None;
        for (offset, ch) in text.char_indices() {
            if ch.is_whitespace() {
                if let Some(begin) = start.take() {
                    tokens.push(token(
                        text[begin..offset].to_string(),
                        begin,
                        offset,
                        position,
                    ));
                    position += 1;
                }
            } else if start.is_none() {
                start = Some(offset);
            }
        }
        if let Some(begin) = start {
            tokens.push(token(
                text[begin..].to_string(),
                begin,
                text.len(),
                position,
            ));
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// Splits text into runs of alphabetic characters, preserving case.
///
/// Lucene's `LetterTokenizer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LetterTokenizer;

impl LetterTokenizer {
    /// Creates a letter tokenizer.
    pub const fn new() -> Self {
        LetterTokenizer
    }
}

impl Tokenizer for LetterTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        run_tokenizer(text, |ch| ch.is_alphabetic(), |term| term.to_string())
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// [`LetterTokenizer`] followed by lowercasing.
///
/// Lucene's `LowerCaseTokenizer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LowerCaseTokenizer;

impl LowerCaseTokenizer {
    /// Creates a lowercasing letter tokenizer.
    pub const fn new() -> Self {
        LowerCaseTokenizer
    }
}

impl Tokenizer for LowerCaseTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        run_tokenizer(text, |ch| ch.is_alphabetic(), |term| term.to_lowercase())
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// Shared implementation for the character-class tokenizers.
fn run_tokenizer(
    text: &str,
    keep: impl Fn(char) -> bool,
    normalize: impl Fn(&str) -> String,
) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut position = 0i32;
    let mut start: Option<usize> = None;
    for (offset, ch) in text.char_indices() {
        if keep(ch) {
            if start.is_none() {
                start = Some(offset);
            }
        } else if let Some(begin) = start.take() {
            tokens.push(token(
                normalize(&text[begin..offset]),
                begin,
                offset,
                position,
            ));
            position += 1;
        }
    }
    if let Some(begin) = start {
        tokens.push(token(
            normalize(&text[begin..]),
            begin,
            text.len(),
            position,
        ));
    }
    tokens
}

/// Emits the entire value as a single, unmodified token.
///
/// Lucene's `KeywordTokenizer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeywordTokenizer;

impl KeywordTokenizer {
    /// Creates a keyword tokenizer.
    pub const fn new() -> Self {
        KeywordTokenizer
    }
}

impl Tokenizer for KeywordTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        if none_if_empty(text) {
            return Vec::new();
        }
        vec![token(text.to_string(), 0, text.len(), 0)]
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// Splits on a set of single-character delimiters, preserving case.
///
/// Lucene's `CharGroupTokenizer`: any listed character ends the current token
/// and is itself dropped.
#[derive(Clone, Debug, Default)]
pub struct CharGroupTokenizer {
    delimiters: BTreeSet<char>,
}

impl CharGroupTokenizer {
    /// Creates a tokenizer splitting on `delimiters`.
    pub fn new(delimiters: impl IntoIterator<Item = char>) -> Self {
        CharGroupTokenizer {
            delimiters: delimiters.into_iter().collect(),
        }
    }
}

impl Tokenizer for CharGroupTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        run_tokenizer(
            text,
            |ch| !self.delimiters.contains(&ch),
            |term| term.to_string(),
        )
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(self.clone())
    }
}

/// Emits every `[min, max]`-length character n-gram of the whole text.
///
/// Lucene's `NGramTokenizer`. Each gram is a separate token and advances the
/// position by one; offsets point at the covered characters.
#[derive(Clone, Copy, Debug)]
pub struct NGramTokenizer {
    min: usize,
    max: usize,
}

impl NGramTokenizer {
    /// Creates a tokenizer emitting grams of length `min` to `max`.
    pub const fn new(min: usize, max: usize) -> Self {
        NGramTokenizer { min, max }
    }
}

impl Tokenizer for NGramTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut tokens = Vec::new();
        let mut position = 0i32;
        for start in 0..chars.len() {
            for length in self.min..=self.max {
                let end = start + length;
                if end > chars.len() {
                    break;
                }
                let term: String = chars[start..end].iter().map(|&(_, ch)| ch).collect();
                let end_offset = offset_after(&chars, end, text.len());
                tokens.push(token(term, chars[start].0, end_offset, position));
                position += 1;
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// Emits n-grams anchored at the start (or end) of the whole text.
///
/// Lucene's `EdgeNGramTokenizer`.
#[derive(Clone, Copy, Debug)]
pub struct EdgeNGramTokenizer {
    min: usize,
    max: usize,
    from_end: bool,
}

impl EdgeNGramTokenizer {
    /// Creates a tokenizer emitting leading edge grams of length `[min, max]`.
    pub const fn new(min: usize, max: usize) -> Self {
        EdgeNGramTokenizer {
            min,
            max,
            from_end: false,
        }
    }

    /// Anchors the grams at the end of the text instead of the start.
    pub const fn from_end(min: usize, max: usize) -> Self {
        EdgeNGramTokenizer {
            min,
            max,
            from_end: true,
        }
    }
}

impl Tokenizer for EdgeNGramTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut tokens = Vec::new();
        for (position, length) in (self.min..=self.max).enumerate() {
            if length > chars.len() {
                break;
            }
            let (start, end) = if self.from_end {
                (chars.len() - length, chars.len())
            } else {
                (0, length)
            };
            let term: String = chars[start..end].iter().map(|&(_, ch)| ch).collect();
            let end_offset = offset_after(&chars, end, text.len());
            tokens.push(token(term, chars[start].0, end_offset, position as i32));
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// The byte offset one past `chars[index]`, or `fallback` at the end.
fn offset_after(chars: &[(usize, char)], index: usize, fallback: usize) -> usize {
    if index < chars.len() {
        chars[index].0
    } else {
        fallback
    }
}

/// Emits progressively longer path prefixes, Lucene's `PathHierarchyTokenizer`.
///
/// Given `delimiter` (for example `/`), the path `"a/b/c"` yields `"a"`,
/// `"a/b"` and `"a/b/c"`. `skip` drops the first that many prefixes, and
/// `replacement` (default: the delimiter) replaces the separator inside each
/// prefix.
#[derive(Clone, Copy, Debug)]
pub struct PathHierarchyTokenizer {
    delimiter: char,
    replacement: char,
    skip: usize,
}

impl PathHierarchyTokenizer {
    /// Creates a tokenizer splitting on `delimiter`.
    pub const fn new(delimiter: char) -> Self {
        PathHierarchyTokenizer {
            delimiter,
            replacement: delimiter,
            skip: 0,
        }
    }

    /// Replaces the separator inside tokens with `replacement`.
    pub const fn with_replacement(mut self, replacement: char) -> Self {
        self.replacement = replacement;
        self
    }

    /// Skips the first `skip` (shortest) prefixes.
    pub const fn with_skip(mut self, skip: usize) -> Self {
        self.skip = skip;
        self
    }
}

impl Tokenizer for PathHierarchyTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        if text.is_empty() {
            return Vec::new();
        }

        let mut prefixes: Vec<(String, usize)> = Vec::new();
        for (offset, ch) in text.char_indices() {
            if ch == self.delimiter && offset > 0 {
                prefixes.push((text[..offset].to_string(), offset));
            }
        }
        prefixes.push((text.to_string(), text.len()));

        let replace = self.replacement != self.delimiter;
        let replacement = self.replacement.to_string();
        prefixes
            .into_iter()
            .enumerate()
            .skip(self.skip)
            .map(|(position, (raw, end))| {
                let term = if replace {
                    raw.replace(self.delimiter, &replacement)
                } else {
                    raw
                };
                token(term, 0, end, position as i32)
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

/// Emits progressively shorter suffix paths, Lucene's
/// `ReversePathHierarchyTokenizer`.
///
/// Given `delimiter` (for example `/`), the path `"a/b/c"` yields `"a/b/c"`,
/// `"b/c"` and `"c"` — the mirror image of [`PathHierarchyTokenizer`], useful
/// for domain-like hierarchies where the right-most labels are the most
/// specific. `skip` drops the first that many (longest) suffixes, and
/// `replacement` (default: the delimiter) replaces the separator inside each
/// suffix.
#[derive(Clone, Copy, Debug)]
pub struct ReversePathHierarchyTokenizer {
    delimiter: char,
    replacement: char,
    skip: usize,
}

impl ReversePathHierarchyTokenizer {
    /// Creates a tokenizer splitting on `delimiter`.
    pub const fn new(delimiter: char) -> Self {
        ReversePathHierarchyTokenizer {
            delimiter,
            replacement: delimiter,
            skip: 0,
        }
    }

    /// Replaces the separator inside tokens with `replacement`.
    pub const fn with_replacement(mut self, replacement: char) -> Self {
        self.replacement = replacement;
        self
    }

    /// Skips the first `skip` (longest) suffixes.
    pub const fn with_skip(mut self, skip: usize) -> Self {
        self.skip = skip;
        self
    }
}

impl Tokenizer for ReversePathHierarchyTokenizer {
    fn tokenize(&self, text: &str) -> Vec<Token> {
        if text.is_empty() {
            return Vec::new();
        }

        // The byte offset of each character, plus a sentinel for the end, so
        // the (character-based) Lucene positions can be reported as byte
        // offsets, matching the rest of the crate.
        let mut offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
        offsets.push(text.len());

        // Lucene walks the input once: it records the character position
        // *after* each delimiter and rewrites delimiters to `replacement` as it
        // goes, so `starts` holds the character index each suffix begins at.
        let mut starts: Vec<usize> = vec![0];
        let mut buffer: Vec<char> = Vec::new();
        let mut length = 0usize;
        for ch in text.chars() {
            length += 1;
            if ch == self.delimiter {
                starts.push(length);
                buffer.push(self.replacement);
            } else {
                buffer.push(ch);
            }
        }
        // If the input does not end on a delimiter, the whole length closes the
        // final suffix.
        if starts[starts.len() - 1] < length {
            starts.push(length);
        }

        // Every suffix runs to the same end position; earlier ones are skipped
        // whole, so `end = count - 1 - skip` and there are `end` tokens.
        let count = starts.len();
        let end = (count as isize - 1 - self.skip as isize).max(0) as usize;
        if end == 0 {
            return Vec::new();
        }
        let end_position = starts[end];

        (0..end)
            .map(|skipped| {
                let start = starts[skipped];
                let term: String = buffer[start..end_position].iter().collect();
                token(term, offsets[start], offsets[end_position], skipped as i32)
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn Tokenizer> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(tokenizer: &dyn Tokenizer, text: &str) -> Vec<String> {
        tokenizer
            .tokenize(text)
            .into_iter()
            .map(|t| t.term)
            .collect()
    }

    #[test]
    fn whitespace_preserves_case() {
        assert_eq!(
            terms(&WhitespaceTokenizer::new(), "The  Quick Fox"),
            ["The", "Quick", "Fox"]
        );
    }

    #[test]
    fn letter_and_lowercase_tokenizers() {
        assert_eq!(terms(&LetterTokenizer::new(), "ab12cd"), ["ab", "cd"]);
        assert_eq!(terms(&LowerCaseTokenizer::new(), "AB12CD"), ["ab", "cd"]);
    }

    #[test]
    fn keyword_keeps_whole_value() {
        assert_eq!(
            terms(&KeywordTokenizer::new(), "Hello World"),
            ["Hello World"]
        );
        assert!(terms(&KeywordTokenizer::new(), "").is_empty());
    }

    #[test]
    fn char_group_splits_on_delimiters() {
        let tokenizer = CharGroupTokenizer::new([',', ';']);
        assert_eq!(terms(&tokenizer, "a,b;c"), ["a", "b", "c"]);
    }

    #[test]
    fn ngram_tokenizer_emits_all_grams() {
        assert_eq!(terms(&NGramTokenizer::new(1, 2), "ab"), ["a", "ab", "b"]);
        let tokens = NGramTokenizer::new(2, 2).tokenize("abc");
        // Offsets cover the source characters.
        assert_eq!(tokens[0].start_offset, 0);
        assert_eq!(tokens[0].end_offset, 2);
        assert_eq!(tokens[1].end_offset, 3);
    }

    #[test]
    fn edge_ngram_tokenizer_anchors_grams() {
        assert_eq!(
            terms(&EdgeNGramTokenizer::new(1, 3), "abcd"),
            ["a", "ab", "abc"]
        );
        assert_eq!(
            terms(&EdgeNGramTokenizer::from_end(1, 3), "abcd"),
            ["d", "cd", "bcd"]
        );
    }

    #[test]
    fn path_hierarchy_tokenizer_emits_prefixes() {
        let tokenizer = PathHierarchyTokenizer::new('/');
        let tokens = tokenizer.tokenize("a/b/c");
        let terms: Vec<&str> = tokens.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, ["a", "a/b", "a/b/c"]);
        assert_eq!(tokens[1].position, 1);
        assert_eq!(tokens[1].end_offset, 3);

        // Skipping drops the shortest prefixes but keeps positions.
        let skipped = PathHierarchyTokenizer::new('/').with_skip(1);
        let tokens = skipped.tokenize("a/b/c");
        let terms: Vec<&str> = tokens.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, ["a/b", "a/b/c"]);
        assert_eq!(tokens[0].position, 1);

        // A replacement character rewrites the separator.
        let replaced = PathHierarchyTokenizer::new('/').with_replacement('\\');
        let tokens = replaced.tokenize("a/b/c");
        let terms: Vec<&str> = tokens.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, ["a", "a\\b", "a\\b\\c"]);
    }

    #[test]
    fn reverse_path_hierarchy_tokenizer_emits_suffixes() {
        let tokenizer = ReversePathHierarchyTokenizer::new('/');
        let tokens = tokenizer.tokenize("/a/b/c");
        let terms: Vec<&str> = tokens.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, ["/a/b/c", "a/b/c", "b/c", "c"]);
        assert_eq!(tokens[0].start_offset, 0);
        assert_eq!(tokens[0].end_offset, 6);
        assert_eq!(tokens[1].start_offset, 1);
        assert_eq!(tokens[3].start_offset, 5);

        // A trailing delimiter is kept in every suffix.
        let tokens = tokenizer.tokenize("a/b/c/");
        let terms: Vec<&str> = tokens.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, ["a/b/c/", "b/c/", "c/"]);
        assert_eq!(tokens[0].end_offset, 6);

        // Skipping drops the longest suffixes but keeps positions.
        let skipped = ReversePathHierarchyTokenizer::new('/').with_skip(1);
        let tokens = skipped.tokenize("/a/b/c/");
        let terms: Vec<&str> = tokens.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, ["/a/b/", "a/b/", "b/"]);
        assert_eq!(tokens[0].position, 0);
        assert_eq!(tokens[0].end_offset, 5);

        // Replacing the separator rewrites each suffix.
        let replaced = ReversePathHierarchyTokenizer::new('/').with_replacement('\\');
        let terms: Vec<String> = replaced
            .tokenize("a/b/c")
            .into_iter()
            .map(|t| t.term)
            .collect();
        assert_eq!(terms, ["a\\b\\c", "b\\c", "c"]);
    }

    #[test]
    fn reverse_path_hierarchy_tokenizer_edge_cases() {
        let tokenizer = ReversePathHierarchyTokenizer::new('/');
        assert_eq!(terms(&tokenizer, "abc"), ["abc"]);
        assert_eq!(terms(&tokenizer, "/"), ["/"]);
        assert_eq!(terms(&tokenizer, "//"), ["//", "/"]);
        assert!(terms(&tokenizer, "").is_empty());

        // Skipping past the available suffixes yields nothing.
        let skip1 = ReversePathHierarchyTokenizer::new('/').with_skip(1);
        assert!(terms(&skip1, "/").is_empty());
        assert_eq!(terms(&skip1, "//"), ["/"]);
        let skip2 = ReversePathHierarchyTokenizer::new('/').with_skip(2);
        assert_eq!(terms(&skip2, "/a/b/c/"), ["/a/", "a/"]);
    }
}
