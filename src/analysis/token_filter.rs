//! Token filters: post-processing steps over a token stream.
//!
//! Lucene chains a tokenizer and several `TokenFilter`s into an analyzer. This
//! port keeps tokens in a `Vec`, so a [`TokenFilter`] is a function over that
//! vector. Filters that drop tokens (like [`StopFilter`]) leave position gaps
//! intact so phrase queries still see the original spacing.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::error::Result;
use crate::util::BytesRef;
use crate::util::Regex;

use super::tokenizer::Token;

/// Transforms a token stream after tokenization.
pub trait TokenFilter: fmt::Debug + Send + Sync {
    /// Applies the filter, returning the surviving (possibly rewritten) tokens.
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token>;

    /// Duplicates this filter.
    fn clone_box(&self) -> Box<dyn TokenFilter>;
}

impl Clone for Box<dyn TokenFilter> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Lowercases every token's term.
#[derive(Clone, Copy, Debug, Default)]
pub struct LowerCaseFilter;

impl LowerCaseFilter {
    /// Creates a lowercasing filter.
    pub const fn new() -> Self {
        LowerCaseFilter
    }
}

impl TokenFilter for LowerCaseFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = token.term.to_lowercase();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Removes tokens that are in a stop word set.
#[derive(Clone, Debug, Default)]
pub struct StopFilter {
    words: BTreeSet<String>,
}

/// The standard English stop word set, matching Lucene's `StopAnalyzer`.
///
/// Exposed so other filters — the suggesting `SuggestStopFilter`, for one — can
/// share the same list instead of copying it.
pub const ENGLISH_STOP_WORDS: [&str; 33] = [
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "for", "if", "in", "into", "is", "it",
    "no", "not", "of", "on", "or", "such", "that", "the", "their", "then", "there", "these",
    "they", "this", "to", "was", "will", "with",
];

impl StopFilter {
    /// Creates a filter removing every word in `words`.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        StopFilter {
            words: words.into_iter().map(Into::into).collect(),
        }
    }

    /// Creates a filter removing `words`, comparing case-insensitively — as
    /// Lucene's `StopFilter` does whenever its `CharArraySet` was built with
    /// `ignoreCase`.
    pub fn new_ignore_case<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        StopFilter {
            words: words
                .into_iter()
                .map(|word| word.into().to_lowercase())
                .collect(),
        }
    }

    /// The standard English stop word set, matching Lucene's `StopAnalyzer`.
    pub fn english() -> Self {
        StopFilter::new(ENGLISH_STOP_WORDS)
    }

    /// Whether `word` is a stop word.
    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(word)
    }

    /// Removes the stop words and reports the positions skipped *after* the
    /// last surviving token, Lucene's `FilteringTokenFilter.end()`.
    ///
    /// Lucene's token stream resets the position increment when it ends and
    /// then adds the positions it skipped since the last accepted token, so a
    /// stream whose tail was dropped ends with a non-zero increment. The
    /// analyzing suggesters read that to decide whether the text past the last
    /// token becomes a trailing hole: a dropped tail does not, because the
    /// skipped positions already stand for it.
    pub fn filter_with_end(&self, tokens: Vec<Token>) -> (Vec<Token>, i32) {
        // The stream's end position: one past the last input position. The
        // absolute positions this crate uses make the trailing skip the
        // distance from the last surviving token to that end.
        let end = tokens
            .last()
            .map_or(0, |token| token.position + token.position_length.max(1));
        let surviving: Vec<Token> = tokens
            .into_iter()
            .filter(|token| !self.words.contains(&token.term))
            .collect();
        let last = surviving
            .last()
            .map_or(0, |token| token.position + token.position_length.max(1));
        (surviving, (end - last).max(0))
    }
}

impl TokenFilter for StopFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        self.filter_with_end(tokens).0
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Stems every token's term with the Porter algorithm.
///
/// Lucene's `PorterStemFilter`; expects lowercased English tokens. Tokens
/// marked as [keywords](Token::keyword) by a marker filter are left unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct PorterStemFilter;

impl PorterStemFilter {
    /// Creates a Porter stemming filter.
    pub const fn new() -> Self {
        PorterStemFilter
    }
}

impl TokenFilter for PorterStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = super::porter_stemmer::stem(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Stems English tokens with the Snowball (Porter2) algorithm, Lucene's
/// `SnowballFilter` over the generated English stemmer. Tokens marked as
/// [keywords](Token::keyword) are left unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct SnowballFilter;

impl SnowballFilter {
    /// Creates a Snowball English stemming filter.
    pub const fn new() -> Self {
        SnowballFilter
    }
}

impl TokenFilter for SnowballFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = super::snowball::stem(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Drops tokens whose term is shorter than `min` or longer than `max` bytes.
#[derive(Clone, Copy, Debug)]
pub struct LengthFilter {
    min: usize,
    max: usize,
}

impl LengthFilter {
    /// Creates a length filter over `[min, max]` term lengths.
    pub const fn new(min: usize, max: usize) -> Self {
        LengthFilter { min, max }
    }
}

impl TokenFilter for LengthFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .filter(|token| token.term.len() >= self.min && token.term.len() <= self.max)
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Replaces accented Latin characters with their ASCII equivalents.
///
/// Lucene's `ASCIIFoldingFilter`. Non-Latin characters pass through unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct ASCIIFoldingFilter;

impl ASCIIFoldingFilter {
    /// Creates an ASCII folding filter.
    pub const fn new() -> Self {
        ASCIIFoldingFilter
    }

    /// Folds `text` to ASCII where an equivalent exists.
    pub fn fold(text: &str) -> String {
        let mut folded = String::with_capacity(text.len());
        for ch in text.chars() {
            match fold_char(ch) {
                Some(replacement) => folded.push_str(replacement),
                None => folded.push(ch),
            }
        }
        folded
    }
}

impl TokenFilter for ASCIIFoldingFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = ASCIIFoldingFilter::fold(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The ASCII equivalent of one accented Latin character, if any.
fn fold_char(ch: char) -> Option<&'static str> {
    Some(match ch {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => "A",
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'Æ' => "AE",
        'æ' => "ae",
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => "C",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'Ð' | 'Ď' | 'Đ' => "D",
        'ð' | 'ď' | 'đ' => "d",
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => "E",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => "G",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'Ĥ' | 'Ħ' => "H",
        'ĥ' | 'ħ' => "h",
        'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => "I",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'Ĵ' => "J",
        'ĵ' => "j",
        'Ķ' => "K",
        'ķ' => "k",
        'Ĺ' | 'Ļ' | 'Ľ' | 'Ŀ' | 'Ł' => "L",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' => "N",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' => "O",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'Œ' => "OE",
        'œ' => "oe",
        'Ŕ' | 'Ŗ' | 'Ř' => "R",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'Ś' | 'Ŝ' | 'Ş' | 'Š' => "S",
        'ś' | 'ŝ' | 'ş' | 'š' => "s",
        'ß' => "ss",
        'Ţ' | 'Ť' | 'Ŧ' => "T",
        'ţ' | 'ť' | 'ŧ' => "t",
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => "U",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'Ŵ' => "W",
        'ŵ' => "w",
        'Ý' | 'Ŷ' | 'Ÿ' => "Y",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'Ź' | 'Ż' | 'Ž' => "Z",
        'ź' | 'ż' | 'ž' => "z",
        'Þ' => "TH",
        'þ' => "th",
        _ => return None,
    })
}

/// Expands every token into all its n-grams of length `[min, max]`.
///
/// Lucene's `NGramTokenFilter`; all grams of one token share its position.
#[derive(Clone, Copy, Debug)]
pub struct NGramTokenFilter {
    min: usize,
    max: usize,
}

impl NGramTokenFilter {
    /// Creates a filter emitting grams of length `min` to `max` characters.
    pub const fn new(min: usize, max: usize) -> Self {
        NGramTokenFilter { min, max }
    }
}

impl TokenFilter for NGramTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut result = Vec::new();
        for token in tokens {
            let chars: Vec<(usize, char)> = token.term.char_indices().collect();
            for start in 0..chars.len() {
                for length in self.min..=self.max {
                    let end = start + length;
                    if end > chars.len() {
                        break;
                    }
                    let start_offset = token.start_offset + chars[start].0;
                    let end_offset = if end < chars.len() {
                        token.start_offset + chars[end].0
                    } else {
                        token.end_offset
                    };
                    result.push(Token {
                        term: chars[start..end].iter().map(|&(_, ch)| ch).collect(),
                        position: token.position,
                        start_offset,
                        end_offset,
                        ..Token::default()
                    });
                }
            }
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Expands a token into n-grams anchored at its start (or end).
///
/// Lucene's `EdgeNGramTokenFilter`.
#[derive(Clone, Copy, Debug)]
pub struct EdgeNGramTokenFilter {
    min: usize,
    max: usize,
    from_end: bool,
}

impl EdgeNGramTokenFilter {
    /// Creates a leading-edge n-gram filter of length `[min, max]`.
    pub const fn new(min: usize, max: usize) -> Self {
        EdgeNGramTokenFilter {
            min,
            max,
            from_end: false,
        }
    }

    /// Anchors the grams at the end of the token instead of the start.
    pub const fn from_end(min: usize, max: usize) -> Self {
        EdgeNGramTokenFilter {
            min,
            max,
            from_end: true,
        }
    }
}

impl TokenFilter for EdgeNGramTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut result = Vec::new();
        for token in tokens {
            let chars: Vec<(usize, char)> = token.term.char_indices().collect();
            for length in self.min..=self.max {
                if length > chars.len() {
                    break;
                }
                let (start, end) = if self.from_end {
                    (chars.len() - length, chars.len())
                } else {
                    (0, length)
                };
                let start_offset = token.start_offset + chars[start].0;
                let end_offset = if end < chars.len() {
                    token.start_offset + chars[end].0
                } else {
                    token.end_offset
                };
                result.push(Token {
                    term: chars[start..end].iter().map(|&(_, ch)| ch).collect(),
                    position: token.position,
                    start_offset,
                    end_offset,
                    ..Token::default()
                });
            }
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The filler term inserted where a position has no token.
pub const DEFAULT_FILLER_TOKEN: &str = "_";

/// The token type Lucene gives to multi-token shingles.
pub const DEFAULT_SHINGLE_TOKEN_TYPE: &str = "shingle";

/// One slot of the shingle window: a real token or a filler standing in for a
/// skipped position.
#[derive(Clone, Debug)]
struct WindowToken {
    token: Token,
    filler: bool,
}

/// Joins adjacent tokens into word n-grams ("shingles").
///
/// Lucene's `ShingleFilter`. Unlike the rest of this module's filters, a
/// shingle's position is not copied from the input: Lucene emits position
/// *increments* and this filter rewrites them, so the output is renumbered from
/// zero. A gap in the input — a token whose position jumped because an earlier
/// filter dropped words — is filled with filler tokens (at most `max - 1`, so
/// every shingle still contains a real token), and the stream's trailing
/// position increment is filled the same way.
#[derive(Clone, Debug)]
pub struct ShingleFilter {
    min: usize,
    max: usize,
    separator: String,
    filler: String,
    output_unigrams: bool,
    output_unigrams_if_no_shingles: bool,
    token_type: String,
}

impl ShingleFilter {
    /// Creates a filter combining `[min, max]` adjacent tokens, joined by a
    /// space, with unigrams emitted.
    ///
    /// # Panics
    ///
    /// Panics unless `2 <= min <= max`, as Lucene's setters do.
    pub fn new(min: usize, max: usize) -> Self {
        assert!(max >= 2, "max shingle size must be >= 2");
        assert!(min >= 2, "min shingle size must be >= 2");
        assert!(min <= max, "min shingle size must be <= max shingle size");
        ShingleFilter {
            min,
            max,
            separator: " ".to_string(),
            filler: DEFAULT_FILLER_TOKEN.to_string(),
            output_unigrams: true,
            output_unigrams_if_no_shingles: false,
            token_type: DEFAULT_SHINGLE_TOKEN_TYPE.to_string(),
        }
    }

    /// Sets the string inserted between shingled terms.
    pub fn with_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = separator.into();
        self
    }

    /// Sets the term inserted at each skipped position.
    pub fn with_filler(mut self, filler: impl Into<String>) -> Self {
        self.filler = filler.into();
        self
    }

    /// Sets whether the original single tokens are also emitted.
    pub fn with_output_unigrams(mut self, output_unigrams: bool) -> Self {
        self.output_unigrams = output_unigrams;
        self
    }

    /// Sets whether a lone unigram is emitted when the input is too short for
    /// any shingle. Ignored while unigrams are already emitted.
    pub fn with_output_unigrams_if_no_shingles(
        mut self,
        output_unigrams_if_no_shingles: bool,
    ) -> Self {
        self.output_unigrams_if_no_shingles = output_unigrams_if_no_shingles;
        self
    }

    /// Sets the token type given to multi-token shingles.
    pub fn with_token_type(mut self, token_type: impl Into<String>) -> Self {
        self.token_type = token_type.into();
        self
    }

    /// Applies the filter, carrying the analyzer's trailing position increment
    /// through to the result — Lucene's `ShingleFilter` reproduces its input's
    /// end state.
    ///
    /// `final_offset` is the offset one past the last character of the analyzed
    /// text (Lucene's `end()`-time `OffsetAttribute`), which is where the
    /// trailing fillers the end increment calls for are placed.
    pub fn filter_with_end(
        &self,
        tokens: Vec<Token>,
        end_increment: i32,
        final_offset: usize,
    ) -> (Vec<Token>, i32) {
        self.shingle(tokens, end_increment, final_offset)
    }

    /// A filler standing in for the positions skipped before `token`.
    ///
    /// Lucene clones the *following* token's attributes (type, payload,
    /// keyword) onto the filler, and gives it an empty span at that token's
    /// start.
    fn filler_before(&self, token: &Token) -> WindowToken {
        WindowToken {
            token: Token {
                term: self.filler.clone(),
                position: token.position,
                start_offset: token.start_offset,
                end_offset: token.start_offset,
                token_type: token.token_type.clone(),
                payload: token.payload.clone(),
                keyword: token.keyword,
                ..Token::default()
            },
            filler: true,
        }
    }

    /// Expands the input into the window stream: the tokens, the gap fillers,
    /// and the trailing fillers, renumbered to window indices.
    fn expand(
        &self,
        tokens: &[Token],
        end_increment: i32,
        final_offset: usize,
    ) -> Vec<WindowToken> {
        let mut expanded = Vec::new();
        let mut previous = -1i32;
        for token in tokens {
            let increment = token.position - previous;
            previous = token.position;
            if increment > 1 {
                for _ in 0..((increment - 1) as usize).min(self.max - 1) {
                    expanded.push(self.filler_before(token));
                }
            }
            expanded.push(WindowToken {
                token: token.clone(),
                filler: false,
            });
        }
        for _ in 0..((end_increment.max(0)) as usize).min(self.max - 1) {
            expanded.push(WindowToken {
                token: Token {
                    term: self.filler.clone(),
                    start_offset: final_offset,
                    end_offset: final_offset,
                    ..Token::default()
                },
                filler: true,
            });
        }
        // Lucene's positions are emission counts, so renumber the window stream
        // from zero — the input's absolute positions are only used for gaps.
        for (index, slot) in expanded.iter_mut().enumerate() {
            slot.token.position = index as i32;
        }
        expanded
    }

    /// The shingle state machine: a sliding window of at most `max` slots and a
    /// cyclic gram size `1, min..=max` (the `1` only while unigrams are
    /// emitted).
    fn shingle(
        &self,
        tokens: Vec<Token>,
        end_increment: i32,
        final_offset: usize,
    ) -> (Vec<Token>, i32) {
        let expanded = self.expand(&tokens, end_increment, final_offset);
        let mut window: VecDeque<WindowToken> = VecDeque::new();
        let mut cursor = 0usize;
        let mut min_value = if self.output_unigrams { 1 } else { self.min };
        let mut value = min_value;
        let mut builder = String::new();
        let mut no_shingle_output = true;
        let mut result = Vec::new();
        // The number of grams already in `builder`, which persists across
        // iterations until a shift clears it — Lucene's `builtGramSize`.
        let mut built = 0usize;

        // Advances the cyclic gram size, wrapping past `max`.
        macro_rules! advance {
            () => {{
                if value == 1 {
                    value = self.min;
                } else if value == self.max {
                    value = min_value;
                } else {
                    value += 1;
                }
            }};
        }

        loop {
            if value == min_value || window.len() < value {
                // Drop the leftmost slot and refill the window to `max`.
                if !window.is_empty() {
                    window.pop_front();
                }
                while window.len() < self.max && cursor < expanded.len() {
                    window.push_back(expanded[cursor].clone());
                    cursor += 1;
                }
                if self.output_unigrams_if_no_shingles
                    && no_shingle_output
                    && min_value > 1
                    && window.len() < self.min
                {
                    min_value = 1;
                }
                value = min_value;
                builder.clear();
                built = 0;
            }
            if window.len() >= value {
                let mut all_filler = true;
                let mut last_end = None;
                let mut gram_num = 1usize;
                let mut index = 0usize;
                while index < window.len() {
                    if built >= value {
                        break;
                    }
                    let slot = &window[index];
                    last_end = Some(slot.token.end_offset);
                    if built < gram_num {
                        if built > 0 {
                            builder.push_str(&self.separator);
                        }
                        builder.push_str(&slot.token.term);
                        built += 1;
                    }
                    if all_filler && slot.filler {
                        if gram_num == value {
                            advance!();
                        }
                    } else {
                        all_filler = false;
                    }
                    gram_num += 1;
                    index += 1;
                }
                if !all_filler && built == value {
                    let first = &window[0];
                    let mut token = first.token.clone();
                    token.term = builder.clone();
                    if value > 1 {
                        token.token_type = self.token_type.clone();
                        no_shingle_output = false;
                    }
                    token.end_offset = last_end.expect("a window slot was visited");
                    token.position_length = if self.output_unigrams {
                        built as i32
                    } else {
                        (built as i32 - self.min as i32 + 1).max(1)
                    };
                    result.push(token);
                    advance!();
                    continue;
                }
            }
            break;
        }
        (result, end_increment)
    }
}

impl TokenFilter for ShingleFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let final_offset = tokens.last().map_or(0, |token| token.end_offset);
        self.shingle(tokens, 0, final_offset).0
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Adds synonyms as extra tokens sharing the matched token's position.
///
/// Lucene's `SynonymFilter`: every key is replaced by itself plus its listed
/// synonyms, all at the same position so phrase queries treat them as
/// alternatives at that slot.
#[derive(Clone, Debug, Default)]
pub struct SynonymFilter {
    synonyms: BTreeMap<String, Vec<String>>,
}

impl SynonymFilter {
    /// Creates a filter that adds each synonym in `pairs` for its key.
    pub fn new<I, K, V, S>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let synonyms = pairs
            .into_iter()
            .map(|(key, values)| {
                let values: Vec<String> = values.into_iter().map(Into::into).collect();
                (key.into(), values)
            })
            .collect();
        SynonymFilter { synonyms }
    }

    /// Adds `synonyms` for `key`, returning the filter for chaining.
    pub fn with_synonyms<I, S>(mut self, key: impl Into<String>, synonyms: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.synonyms
            .insert(key.into(), synonyms.into_iter().map(Into::into).collect());
        self
    }
}

impl TokenFilter for SynonymFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut result = Vec::new();
        for token in tokens {
            let extras = self.synonyms.get(&token.term);
            result.push(token.clone());
            if let Some(list) = extras {
                for synonym in list {
                    if *synonym == token.term {
                        continue;
                    }
                    result.push(Token {
                        term: synonym.clone(),
                        ..token.clone()
                    });
                }
            }
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Reverses each token's characters.
///
/// Lucene's `ReverseStringFilter`; indexing reversed terms lets a prefix query
/// match suffixes of the original words.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReverseStringFilter;

impl ReverseStringFilter {
    /// Creates a reversing filter.
    pub const fn new() -> Self {
        ReverseStringFilter
    }
}

impl TokenFilter for ReverseStringFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = token.term.chars().rev().collect();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Trims leading and trailing whitespace from each token's term.
///
/// Lucene's `TrimFilter`; tokens that become empty are dropped. Offsets are
/// adjusted so highlighting still points at the trimmed text.
#[derive(Clone, Copy, Debug, Default)]
pub struct TrimFilter;

impl TrimFilter {
    /// Creates a trimming filter.
    pub const fn new() -> Self {
        TrimFilter
    }
}

impl TokenFilter for TrimFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .filter_map(|token| {
                let trimmed = token.term.trim();
                if trimmed.is_empty() {
                    return None;
                }
                let leading = token.term.len() - token.term.trim_start().len();
                let trailing = token.term.len() - token.term.trim_end().len();
                Some(Token {
                    term: trimmed.to_string(),
                    position: token.position,
                    start_offset: token.start_offset + leading,
                    end_offset: token.end_offset.saturating_sub(trailing),
                    ..Token::default()
                })
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Strips a leading article before an apostrophe, as in French elision.
///
/// Lucene's `ElisionFilter`: `"l'avion"` becomes `"avion"` when `l` is in the
/// article set. As in Lucene the apostrophe may be `'` or `’`, the article
/// lookup ignores case (every Lucene article set is built with `ignoreCase`),
/// the term may end up empty (`"l'"`), and the offsets keep covering the whole
/// original word — Lucene rewrites only the term attribute here.
#[derive(Clone, Debug)]
pub struct ElisionFilter {
    articles: BTreeSet<String>,
    delimiters: Vec<char>,
}

impl Default for ElisionFilter {
    fn default() -> Self {
        ElisionFilter::new([
            "l", "m", "t", "qu", "n", "s", "j", "d", "c", "jusqu", "quoiqu", "lorsqu", "puisqu",
        ])
    }
}

impl ElisionFilter {
    /// Creates a filter removing the given articles before an apostrophe.
    pub fn new<I, S>(articles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        ElisionFilter {
            articles: articles
                .into_iter()
                .map(|a| a.into().to_lowercase())
                .collect(),
            delimiters: vec!['\'', '\u{2019}'],
        }
    }

    /// Restricts the filter to a single apostrophe character.
    pub fn with_delimiter(mut self, delimiter: char) -> Self {
        self.delimiters = vec![delimiter];
        self
    }

    /// Whether `article` would be stripped.
    pub fn is_article(&self, article: &str) -> bool {
        self.articles.contains(&article.to_lowercase())
    }
}

impl TokenFilter for ElisionFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .map(|mut token| {
                let Some((index, delimiter)) = token
                    .term
                    .char_indices()
                    .find(|(_, c)| self.delimiters.contains(c))
                else {
                    return token;
                };
                if !self.is_article(&token.term[..index]) {
                    return token;
                }
                token.term = token.term[index + delimiter.len_utf8()..].to_string();
                token
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Keeps only the first `max` tokens of the stream.
///
/// Lucene's `LimitTokenCountFilter`.
#[derive(Clone, Copy, Debug)]
pub struct LimitTokenCountFilter {
    max: usize,
}

impl LimitTokenCountFilter {
    /// Creates a filter keeping at most `max` tokens.
    pub const fn new(max: usize) -> Self {
        LimitTokenCountFilter { max }
    }
}

impl TokenFilter for LimitTokenCountFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        tokens.truncate(self.max);
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The token type a common-grams bigram carries, Lucene's
/// `CommonGramsFilter.GRAM_TYPE`.
pub const GRAM_TYPE: &str = "gram";

/// Emits bigrams around common words, keeping the original tokens.
///
/// Lucene's `CommonGramsFilter`: a bigram `"common_next"` is produced whenever
/// either side of the pair is a common word. The bigram is emitted between the
/// two unigrams with a position increment of zero, so it sits at the previous
/// token's position spanning two positions, and its offsets span both words.
/// Lucene joins the words with `_`.
#[derive(Clone, Debug, Default)]
pub struct CommonGramsFilter {
    words: BTreeSet<String>,
    output_unigrams: bool,
}

impl CommonGramsFilter {
    /// Creates a filter treating `words` as the common grams.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        CommonGramsFilter {
            words: words.into_iter().map(Into::into).collect(),
            output_unigrams: true,
        }
    }

    /// Sets whether the original single tokens are also emitted.
    pub fn with_output_unigrams(mut self, output_unigrams: bool) -> Self {
        self.output_unigrams = output_unigrams;
        self
    }

    /// Whether `word` is a common gram.
    pub fn is_common(&self, word: &str) -> bool {
        self.words.contains(word)
    }
}

impl TokenFilter for CommonGramsFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut result = Vec::new();
        let mut previous_was_common = false;
        for (index, token) in tokens.iter().enumerate() {
            // A bigram is overlaid on the previous token whenever either side of
            // the pair is a common word, and it comes between the two unigrams
            // with a position increment of zero, so it sits at the previous
            // token's position.
            if index > 0 && (previous_was_common || self.is_common(&token.term)) {
                let previous = &tokens[index - 1];
                result.push(Token {
                    term: format!("{}_{}", previous.term, token.term),
                    position: previous.position,
                    start_offset: previous.start_offset,
                    end_offset: token.end_offset,
                    // The bigram spans the previous and current positions.
                    position_length: 2,
                    token_type: GRAM_TYPE.to_string(),
                    ..Token::default()
                });
            }
            if self.output_unigrams {
                result.push(token.clone());
            }
            previous_was_common = self.is_common(&token.term);
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Rewrites a [`CommonGramsFilter`]'s output for querying, Lucene's
/// `CommonGramsQueryFilter`.
///
/// Indexing keeps both the unigrams and the bigrams so a query can match either
/// form; a *query* only needs one token per position, so this keeps the bigram
/// and drops the unigrams it contains. A unigram is kept only where no bigram
/// covers it, and a trailing unigram is dropped when the token before it was a
/// bigram.
///
/// Input `"the", "the_fox", "fox"` becomes just `"the_fox"`; input
/// `"the", "the_quick", "quick", "brown"` becomes
/// `"the_quick", "quick", "brown"`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CommonGramsQueryFilter;

impl CommonGramsQueryFilter {
    /// Creates a common-grams query filter.
    pub const fn new() -> Self {
        CommonGramsQueryFilter
    }
}

/// Whether `token` is a common-grams bigram.
fn is_gram(token: &Token) -> bool {
    token.token_type == GRAM_TYPE
}

impl TokenFilter for CommonGramsQueryFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut result: Vec<Token> = Vec::new();
        let mut pending: Option<&Token> = None;
        // Whether the last token this filter emitted was a bigram; a trailing
        // unigram is dropped when it was.
        let mut last_emitted_was_gram = false;

        for token in &tokens {
            if let Some(previous) = pending
                && !is_gram(token)
            {
                last_emitted_was_gram = is_gram(previous);
                result.push(previous.clone());
            }
            pending = Some(token);
        }

        if let Some(previous) = pending
            && !last_emitted_was_gram
        {
            result.push(previous.clone());
        }

        // Every emitted token advances the position by one, Lucene's
        // `posIncAttribute.setPositionIncrement(1)` for the bigrams and the
        // tokenizer's own increment for the surviving unigrams.
        for (position, token) in result.iter_mut().enumerate() {
            token.position = position as i32;
            token.position_length = 1;
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Uppercases every token's term.
#[derive(Clone, Copy, Debug, Default)]
pub struct UpperCaseFilter;

impl UpperCaseFilter {
    /// Creates an uppercasing filter.
    pub const fn new() -> Self {
        UpperCaseFilter
    }
}

impl TokenFilter for UpperCaseFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = token.term.to_uppercase();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Shortens terms longer than `max` characters.
///
/// Lucene's `TruncateTokenFilter`.
#[derive(Clone, Copy, Debug)]
pub struct TruncateTokenFilter {
    max: usize,
}

impl TruncateTokenFilter {
    /// Creates a filter truncating every term to at most `max` characters.
    pub const fn new(max: usize) -> Self {
        TruncateTokenFilter { max }
    }
}

impl TokenFilter for TruncateTokenFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if token.term.chars().count() > self.max {
                token.term = token.term.chars().take(self.max).collect();
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Keeps only tokens whose term appears in a word list.
///
/// Lucene's `KeepWordFilter`.
#[derive(Clone, Debug, Default)]
pub struct KeepWordFilter {
    words: BTreeSet<String>,
}

impl KeepWordFilter {
    /// Creates a filter keeping only the words in `words`.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        KeepWordFilter {
            words: words.into_iter().map(Into::into).collect(),
        }
    }

    /// Whether `word` is kept by this filter.
    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(word)
    }
}

impl TokenFilter for KeepWordFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .filter(|token| self.words.contains(&token.term))
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Joins tokens split across a trailing hyphen.
///
/// Lucene's `HyphenatedWordsFilter`: when a token ends with `-` it is joined to
/// the next token, so `"well-"` followed by `"known"` becomes `"wellknown"`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HyphenatedWordsFilter;

impl HyphenatedWordsFilter {
    /// Creates a hyphen-joining filter.
    pub const fn new() -> Self {
        HyphenatedWordsFilter
    }
}

impl TokenFilter for HyphenatedWordsFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut result: Vec<Token> = Vec::new();
        for token in tokens {
            match result.last_mut() {
                Some(previous) if previous.term.ends_with('-') => {
                    previous.term.pop();
                    previous.term.push_str(&token.term);
                    previous.end_offset = token.end_offset;
                }
                _ => result.push(token),
            }
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Rewrites each token's term with a regular expression.
///
/// Lucene's `PatternReplaceFilter`: every match of `pattern` is replaced with
/// `replacement`. When `replace_all` is false only the first match in each term
/// is replaced.
#[derive(Clone, Debug)]
pub struct PatternReplaceFilter {
    pattern: Regex,
    replacement: String,
    replace_all: bool,
}

impl PatternReplaceFilter {
    /// Creates a filter replacing matches of `pattern` in every term.
    pub fn new(
        pattern: &str,
        replacement: impl Into<String>,
        replace_all: bool,
    ) -> Result<PatternReplaceFilter> {
        Ok(PatternReplaceFilter {
            pattern: Regex::new(pattern)?,
            replacement: replacement.into(),
            replace_all,
        })
    }
}

impl TokenFilter for PatternReplaceFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = if self.replace_all {
                self.pattern.replace_all(&token.term, &self.replacement)
            } else {
                self.pattern.replace_first(&token.term, &self.replacement)
            };
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Collapses all tokens into one sorted, deduplicated fingerprint.
///
/// Lucene's `FingerprintFilter`: the terms are sorted, deduplicated and joined
/// with `separator`, and the result is truncated at a separator boundary so it
/// never exceeds `max_output_size` bytes. The single output token sits at
/// position `0` with empty offsets.
#[derive(Clone, Debug)]
pub struct FingerprintFilter {
    separator: char,
    max_output_size: usize,
}

impl FingerprintFilter {
    /// Creates a fingerprint filter using `separator` between terms.
    pub fn new(separator: char, max_output_size: usize) -> Self {
        FingerprintFilter {
            separator,
            max_output_size,
        }
    }
}

impl Default for FingerprintFilter {
    fn default() -> Self {
        FingerprintFilter::new(' ', 255)
    }
}

impl TokenFilter for FingerprintFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut terms: Vec<String> = tokens.into_iter().map(|token| token.term).collect();
        terms.sort();
        terms.dedup();

        let mut fingerprint = String::new();
        for term in terms {
            let mut candidate = fingerprint.clone();
            if !candidate.is_empty() {
                candidate.push(self.separator);
            }
            candidate.push_str(&term);
            if candidate.len() > self.max_output_size {
                break;
            }
            fingerprint = candidate;
        }

        if fingerprint.is_empty() {
            return Vec::new();
        }
        vec![Token {
            term: fingerprint,
            position: 0,
            start_offset: 0,
            end_offset: 0,
            ..Token::default()
        }]
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Halfwidth katakana `U+FF65..=U+FF9D` mapped to their fullwidth forms.
const HALFWIDTH_KATAKANA: [char; 57] = [
    '\u{30FB}', '\u{30F2}', '\u{30A1}', '\u{30A3}', '\u{30A5}', '\u{30A7}', '\u{30A9}', '\u{30E3}',
    '\u{30E5}', '\u{30E7}', '\u{30C3}', '\u{30FC}', '\u{30A2}', '\u{30A4}', '\u{30A6}', '\u{30A8}',
    '\u{30AA}', '\u{30AB}', '\u{30AD}', '\u{30AF}', '\u{30B1}', '\u{30B3}', '\u{30B5}', '\u{30B7}',
    '\u{30B9}', '\u{30BB}', '\u{30BD}', '\u{30BF}', '\u{30C1}', '\u{30C4}', '\u{30C6}', '\u{30C8}',
    '\u{30CA}', '\u{30CB}', '\u{30CC}', '\u{30CD}', '\u{30CE}', '\u{30CF}', '\u{30D2}', '\u{30D5}',
    '\u{30D8}', '\u{30DB}', '\u{30DE}', '\u{30DF}', '\u{30E0}', '\u{30E1}', '\u{30E2}', '\u{30E4}',
    '\u{30E6}', '\u{30E8}', '\u{30E9}', '\u{30EA}', '\u{30EB}', '\u{30EC}', '\u{30ED}', '\u{30EF}',
    '\u{30F3}',
];

/// Kana that gain a dakuten when followed by a voiced sound mark.
const VOICED_KANA: [(char, char); 26] = [
    ('\u{30A6}', '\u{30F4}'),
    ('\u{30AB}', '\u{30AC}'),
    ('\u{30AD}', '\u{30AE}'),
    ('\u{30AF}', '\u{30B0}'),
    ('\u{30B1}', '\u{30B2}'),
    ('\u{30B3}', '\u{30B4}'),
    ('\u{30B5}', '\u{30B6}'),
    ('\u{30B7}', '\u{30B8}'),
    ('\u{30B9}', '\u{30BA}'),
    ('\u{30BB}', '\u{30BC}'),
    ('\u{30BD}', '\u{30BE}'),
    ('\u{30BF}', '\u{30C0}'),
    ('\u{30C1}', '\u{30C2}'),
    ('\u{30C4}', '\u{30C5}'),
    ('\u{30C6}', '\u{30C7}'),
    ('\u{30C8}', '\u{30C9}'),
    ('\u{30CF}', '\u{30D0}'),
    ('\u{30D2}', '\u{30D3}'),
    ('\u{30D5}', '\u{30D6}'),
    ('\u{30D8}', '\u{30D9}'),
    ('\u{30DB}', '\u{30DC}'),
    ('\u{30EF}', '\u{30F7}'),
    ('\u{30F0}', '\u{30F8}'),
    ('\u{30F1}', '\u{30F9}'),
    ('\u{30F2}', '\u{30FA}'),
    ('\u{30FD}', '\u{30FE}'),
];

/// Kana that gain a handakuten when followed by a semi-voiced sound mark.
const SEMI_VOICED_KANA: [(char, char); 5] = [
    ('\u{30CF}', '\u{30D1}'),
    ('\u{30D2}', '\u{30D4}'),
    ('\u{30D5}', '\u{30D7}'),
    ('\u{30D8}', '\u{30DA}'),
    ('\u{30DB}', '\u{30DD}'),
];

/// Combines `base` with a halfwidth voiced (`U+FF9E`) or semi-voiced (`U+FF9F`)
/// sound mark, or returns `None` when `base` has no such combined form.
fn combine_kana(base: char, mark: char) -> Option<char> {
    let table: &[(char, char)] = if mark == '\u{FF9E}' {
        &VOICED_KANA
    } else {
        &SEMI_VOICED_KANA
    };
    table
        .iter()
        .find(|(kana, _)| *kana == base)
        .map(|(_, combined)| *combined)
}

/// Applies half- and full-width normalization, keeping characters without a
/// width variant unchanged.
fn width_normalize(text: &str) -> String {
    let mut output: Vec<char> = Vec::with_capacity(text.chars().count());
    for ch in text.chars() {
        match ch {
            '\u{FF01}'..='\u{FF5E}' => {
                // Fullwidth ASCII variants collapse back to ASCII.
                output.push(char::from_u32(ch as u32 - 0xFEE0).expect("ASCII range"));
            }
            '\u{FF65}'..='\u{FF9D}' => {
                output.push(HALFWIDTH_KATAKANA[ch as usize - 0xFF65]);
            }
            '\u{FF9E}' | '\u{FF9F}' => {
                if let Some(last) = output.last_mut()
                    && let Some(combined) = combine_kana(*last, ch)
                {
                    *last = combined;
                    continue;
                }
                // No kana to attach to: emit the standalone combining mark.
                output.push(if ch == '\u{FF9E}' {
                    '\u{3099}'
                } else {
                    '\u{309A}'
                });
            }
            _ => output.push(ch),
        }
    }
    output.into_iter().collect()
}

/// Normalizes halfwidth and fullwidth forms, Lucene's `CJKWidthFilter`.
///
/// Fullwidth ASCII (`U+FF01..=U+FF5E`) becomes halfwidth, and halfwidth
/// katakana (`U+FF65..=U+FF9F`) becomes fullwidth. A halfwidth voiced sound mark combines
/// with the kana before it (`ｶﾞ` -> `ガ`); when it cannot combine it falls back
/// to the standalone combining mark (`U+3099`/`U+309A`). Offsets still index the
/// original text, so they are preserved even when the term shrinks.
#[derive(Clone, Copy, Debug, Default)]
pub struct CJKWidthFilter;

impl CJKWidthFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        CJKWidthFilter
    }
}

impl TokenFilter for CJKWidthFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .map(|mut token| {
                token.term = width_normalize(&token.term);
                token
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Strips English possessives and acronym dots.
///
/// Lucene's `ClassicFilter`: `"dog's"` and `"dogs'"` become `"dog"` and
/// `"dogs"`, and `"U.S.A."` becomes `"USA"`. A trailing `'s` is only removed
/// when at least one more character precedes it, matching Lucene.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassicFilter;

impl ClassicFilter {
    /// Creates a classic filter.
    pub const fn new() -> Self {
        ClassicFilter
    }

    /// Rewrites one term.
    pub fn rewrite(term: &str) -> String {
        let bytes = term.as_bytes();
        let length = bytes.len();
        if length > 2 {
            if bytes[length - 1] == b's' && bytes[length - 2] == b'\'' {
                return term[..length - 2].to_string();
            }
        } else if length > 0 && bytes[length - 1] == b'\'' {
            return term[..length - 1].to_string();
        }
        term.replace('.', "")
    }
}

impl TokenFilter for ClassicFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = ClassicFilter::rewrite(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Truncates each term at the first apostrophe.
///
/// Lucene's `ApostropheFilter`: `"O'Brien"` becomes `"O"`. Terms without an
/// apostrophe are unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct ApostropheFilter;

impl ApostropheFilter {
    /// Creates an apostrophe filter.
    pub const fn new() -> Self {
        ApostropheFilter
    }

    /// Truncates one term at its first apostrophe.
    pub fn rewrite(term: &str) -> &str {
        match term.find('\'') {
            Some(index) => &term[..index],
            None => term,
        }
    }
}

impl TokenFilter for ApostropheFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = ApostropheFilter::rewrite(&token.term).to_string();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The first code point of each Unicode decimal-digit (`Nd`) block.
///
/// A block is ten consecutive code points, `zero..zero + 10`. This mirrors
/// `Character.digit(codePoint, 10)`, which Lucene's `DecimalDigitFilter` relies
/// on; Rust's `char::to_digit` only knows ASCII.
const DECIMAL_DIGIT_ZEROS: &[u32] = &[
    0x0030,  // DIGIT ZERO
    0x0660,  // ARABIC-INDIC
    0x06F0,  // EXTENDED ARABIC-INDIC
    0x07C0,  // NKO
    0x0966,  // DEVANAGARI
    0x09E6,  // BENGALI
    0x0A66,  // GURMUKHI
    0x0AE6,  // GUJARATI
    0x0B66,  // ORIYA
    0x0BE6,  // TAMIL
    0x0C66,  // TELUGU
    0x0CE6,  // KANNADA
    0x0D66,  // MALAYALAM
    0x0DE6,  // SINHALA LITH
    0x0E50,  // THAI
    0x0ED0,  // LAO
    0x0F20,  // TIBETAN
    0x1040,  // MYANMAR
    0x1090,  // MYANMAR SHAN
    0x17E0,  // KHMER
    0x1810,  // MONGOLIAN
    0x1946,  // LIMBU
    0x19D0,  // NEW TAI LUE
    0x1A80,  // TAI THAM HORA
    0x1A90,  // TAI THAM THAM
    0x1B50,  // BALINESE
    0x1BB0,  // SUNDANESE
    0x1C40,  // LEPCHA
    0x1C50,  // OL CHIKI
    0xA620,  // VAI
    0xA8D0,  // SAURASHTRA
    0xA900,  // KAYAH LI
    0xA9D0,  // JAVANESE
    0xA9F0,  // MYANMAR TAI LAING
    0xAA50,  // CHAM
    0xABF0,  // MEETEI MAYEK
    0xFF10,  // FULLWIDTH
    0x104A0, // OSMANYA
    0x10D30, // HANIFI ROHINGYA
    0x11066, // BRAHMI
    0x110F0, // SORA SOMPENG
    0x11136, // CHAKMA
    0x111D0, // SHARADA
    0x112F0, // KHUDAWADI
    0x11450, // NEWA
    0x114D0, // TIRHUTA
    0x11650, // MODI
    0x116C0, // TAKRI
    0x11730, // AHOM
    0x118E0, // WARANG CITI
    0x11950, // DIVES AKURU
    0x11C50, // BHAIKSUKI
    0x11D50, // MASARAM GONDI
    0x11DA0, // GUNJALA GONDI
    0x16A60, // MRO
    0x16B50, // PAHAWH HMONG
    0x1D7CE, // MATHEMATICAL BOLD
    0x1D7D8, // MATHEMATICAL DOUBLE-STRUCK
    0x1D7E2, // MATHEMATICAL SANS-SERIF
    0x1D7EC, // MATHEMATICAL SANS-SERIF BOLD
    0x1D7F6, // MATHEMATICAL MONOSPACE
    0x1E140, // NYIAKENG PUACHUE HMONG
    0x1E2F0, // WANCHO
    0x1E950, // ADLAM
    0x1FBF0, // SEGMENTED DIGITS
];

/// The decimal value (`0..=9`) of a Unicode decimal digit, if any.
fn decimal_digit_value(character: char) -> Option<u32> {
    let code = character as u32;
    DECIMAL_DIGIT_ZEROS
        .iter()
        .find(|&&zero| code >= zero && code < zero + 10)
        .map(|&zero| code - zero)
}

/// Maps every Unicode decimal digit to its ASCII digit.
///
/// Lucene's `DecimalDigitFilter`: Arabic-Indic `"٣"`, Devanagari `"३"` and the
/// like become `"3"`, so numeric terms match whatever script they were written
/// in. Characters with no decimal digit value are left alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct DecimalDigitFilter;

impl DecimalDigitFilter {
    /// Creates a decimal digit filter.
    pub const fn new() -> Self {
        DecimalDigitFilter
    }

    /// Maps the decimal digits in `text` to ASCII digits.
    pub fn rewrite(text: &str) -> String {
        text.chars()
            .map(|character| match decimal_digit_value(character) {
                Some(digit) => char::from(b'0' + digit as u8),
                None => character,
            })
            .collect()
    }
}

impl TokenFilter for DecimalDigitFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = DecimalDigitFilter::rewrite(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Drops a token whose term repeats the previous kept token's term.
///
/// Lucene's `UniqueTokenFilter`. With `on_same_position`, only tokens that also
/// share the previous token's position are dropped, which pairs with synonym or
/// keyword-repeat filters.
#[derive(Clone, Copy, Debug, Default)]
pub struct UniqueTokenFilter {
    only_on_same_position: bool,
}

impl UniqueTokenFilter {
    /// Creates a unique filter that deduplicates by term alone.
    pub const fn new() -> Self {
        UniqueTokenFilter {
            only_on_same_position: false,
        }
    }

    /// Restricts deduplication to tokens at the same position.
    pub const fn on_same_position(mut self, only_on_same_position: bool) -> Self {
        self.only_on_same_position = only_on_same_position;
        self
    }
}

impl TokenFilter for UniqueTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut kept: Vec<Token> = Vec::with_capacity(tokens.len());
        for token in tokens {
            let duplicate = kept.last().is_some_and(|previous| {
                previous.term == token.term
                    && (!self.only_on_same_position || previous.position == token.position)
            });
            if !duplicate {
                kept.push(token);
            }
        }
        kept
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Emits each token twice: once as a keyword and once plain.
///
/// Lucene's `KeywordRepeatFilter`. The first copy carries the
/// [keyword](Token::keyword) attribute, so a following stemmer leaves it
/// unchanged while it stems the second copy. Pairing it with
/// [`UniqueTokenFilter::on_same_position`] indexes both the original and the
/// stemmed form at the same position.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeywordRepeatFilter;

impl KeywordRepeatFilter {
    /// Creates a keyword repeat filter.
    pub const fn new() -> Self {
        KeywordRepeatFilter
    }
}

impl TokenFilter for KeywordRepeatFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut repeated = Vec::with_capacity(tokens.len() * 2);
        for token in tokens {
            let mut keyword = token.clone();
            keyword.keyword = true;
            // Lucene emits the keyword copy first, then the plain copy.
            repeated.push(keyword);
            repeated.push(token);
        }
        repeated
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Marks tokens whose term is in a set as keywords.
///
/// Lucene's `SetKeywordMarkerFilter`: the marked tokens carry the
/// [keyword](Token::keyword) attribute, so a later [`PorterStemFilter`] leaves
/// them unchanged. Useful for protecting proper nouns and product names from
/// stemming.
#[derive(Clone, Debug)]
pub struct SetKeywordMarkerFilter {
    words: BTreeSet<String>,
}

impl SetKeywordMarkerFilter {
    /// Creates a marker that protects `words` from stemming.
    pub fn new<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SetKeywordMarkerFilter {
            words: words.into_iter().map(Into::into).collect(),
        }
    }

    /// The protected terms, in sorted order.
    pub fn words(&self) -> Vec<&str> {
        self.words.iter().map(String::as_str).collect()
    }

    /// Whether `term` is protected.
    pub fn contains(&self, term: &str) -> bool {
        self.words.contains(term)
    }
}

impl TokenFilter for SetKeywordMarkerFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if self.words.contains(&token.term) {
                token.keyword = true;
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Marks tokens whose term matches a pattern as keywords.
///
/// Lucene's `PatternKeywordMarkerFilter`; the pattern must match the whole
/// term, as Lucene's `Regex` anchoring requires.
#[derive(Clone, Debug)]
pub struct PatternKeywordMarkerFilter {
    pattern: Regex,
}

impl PatternKeywordMarkerFilter {
    /// Creates a marker that protects terms matching `pattern`.
    pub fn new(pattern: impl Into<String>) -> Result<Self> {
        Ok(PatternKeywordMarkerFilter {
            pattern: Regex::new(&pattern.into())?,
        })
    }
}

impl TokenFilter for PatternKeywordMarkerFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if self.pattern.is_match(&token.term) {
                token.keyword = true;
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Keeps or removes tokens by their `token_type`.
///
/// Lucene's `TypeTokenFilter` in whitelist or blacklist mode.
#[derive(Clone, Debug)]
pub struct TypeTokenFilter {
    types: BTreeSet<String>,
    whitelist: bool,
}

impl TypeTokenFilter {
    /// Keeps only tokens whose type is in `types`.
    pub fn keep<I, S>(types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        TypeTokenFilter {
            types: types.into_iter().map(Into::into).collect(),
            whitelist: true,
        }
    }

    /// Removes tokens whose type is in `types`.
    pub fn remove<I, S>(types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        TypeTokenFilter {
            types: types.into_iter().map(Into::into).collect(),
            whitelist: false,
        }
    }
}

impl TokenFilter for TypeTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .filter(|token| self.types.contains(&token.token_type) == self.whitelist)
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Strips a trailing English possessive (`'s`) from every token.
///
/// Lucene's `EnglishPossessiveFilter`. The apostrophe may be the ASCII `'`, the
/// typographic `’` (U+2019), or the fullwidth `＇` (U+FF07), and the trailing
/// `s` may be either case. A bare trailing apostrophe, or an apostrophe not
/// followed by `s`, is left in place, so `dogs'` is unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnglishPossessiveFilter;

impl EnglishPossessiveFilter {
    /// Creates a possessive-stripping filter.
    pub const fn new() -> Self {
        EnglishPossessiveFilter
    }
}

impl TokenFilter for EnglishPossessiveFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            let chars: Vec<char> = token.term.chars().collect();
            let length = chars.len();
            if length >= 2
                && matches!(chars[length - 2], '\'' | '\u{2019}' | '\u{FF07}')
                && matches!(chars[length - 1], 's' | 'S')
            {
                token.term = chars[..length - 2].iter().collect();
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Normalizes German spelling, Lucene's `GermanNormalizationFilter`.
///
/// `ß` becomes `ss`; `ä`, `ö`, `ü` become `a`, `o`, `u`; `ae` and `oe` collapse
/// to `a` and `o`; and `ue` collapses to `u` unless the `u` follows a vowel or
/// `q`. The look-back is a three-state machine (`N` ordinary, `U` after a
/// folding `a`/`o`/`u`, `V` after anything else that blocks folding).
#[derive(Clone, Copy, Debug, Default)]
pub struct GermanNormalizationFilter;

impl GermanNormalizationFilter {
    /// Creates a German-normalizing filter.
    pub const fn new() -> Self {
        GermanNormalizationFilter
    }
}

impl TokenFilter for GermanNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        /// The three states of the folding look-back machine.
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum State {
            /// Ordinary position.
            Ordinary,
            /// After a folding `a`, `o` or `u`: a following `e` is dropped.
            Umlaut,
            /// After a vowel, `q`, `i`, `y`, `e`, or a folded umlaut: blocks folding.
            Blocked,
        }

        for token in &mut tokens {
            let mut state = State::Ordinary;
            let mut output = String::with_capacity(token.term.len());
            for c in token.term.chars() {
                match c {
                    'a' | 'o' => {
                        output.push(c);
                        state = State::Umlaut;
                    }
                    'u' => {
                        output.push(c);
                        state = if state == State::Ordinary {
                            State::Umlaut
                        } else {
                            State::Blocked
                        };
                    }
                    'e' => {
                        // Drop the `e` that would expand a preceding umlaut.
                        if state != State::Umlaut {
                            output.push('e');
                        }
                        state = State::Blocked;
                    }
                    'i' | 'q' | 'y' => {
                        output.push(c);
                        state = State::Blocked;
                    }
                    'ä' => {
                        output.push('a');
                        state = State::Blocked;
                    }
                    'ö' => {
                        output.push('o');
                        state = State::Blocked;
                    }
                    'ü' => {
                        output.push('u');
                        state = State::Blocked;
                    }
                    'ß' => {
                        output.push_str("ss");
                        state = State::Ordinary;
                    }
                    other => {
                        output.push(other);
                        state = State::Ordinary;
                    }
                }
            }
            token.term = output;
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Normalizes Romanian spelling, Lucene's `RomanianNormalizationFilter`.
///
/// The cedilla forms of `ș`/`ț` — U+015E, U+015F, U+0162, U+0163 — are folded
/// to the preferred comma-below forms U+0218, U+0219, U+021A, U+021B. The
/// length never changes, so the offsets are untouched.
#[derive(Clone, Copy, Debug, Default)]
pub struct RomanianNormalizationFilter;

impl RomanianNormalizationFilter {
    /// Creates a Romanian-normalizing filter.
    pub const fn new() -> Self {
        RomanianNormalizationFilter
    }
}

impl TokenFilter for RomanianNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if token
                .term
                .chars()
                .any(|c| matches!(c, '\u{015e}' | '\u{015f}' | '\u{0162}' | '\u{0163}'))
            {
                token.term = token
                    .term
                    .chars()
                    .map(|c| match c {
                        '\u{015e}' => '\u{0218}',
                        '\u{015f}' => '\u{0219}',
                        '\u{0162}' => '\u{021a}',
                        '\u{0163}' => '\u{021b}',
                        other => other,
                    })
                    .collect();
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Folds Scandinavian characters, Lucene's `ScandinavianFoldingFilter`.
///
/// `å`, `ä`, `æ` fold to `a` (`Å`, `Ä`, `Æ` to `A`) and `ø`, `ö` fold to `o`
/// (`Ø`, `Ö` to `O`). A spelled-out doubling is reduced as well: a vowel after
/// `a`/`A` or a vowel other than `a` after `o`/`O` is dropped, so `aa`, `ae` and
/// `ao` become `a` and `oe` and `oo` become `o`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScandinavianFoldingFilter;

impl ScandinavianFoldingFilter {
    /// Creates a Scandinavian-folding filter.
    pub const fn new() -> Self {
        ScandinavianFoldingFilter
    }
}

impl TokenFilter for ScandinavianFoldingFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            let mut chars: Vec<char> = token.term.chars().collect();
            let mut index = 0;
            while index < chars.len() {
                let current = chars[index];
                if matches!(current, 'å' | 'ä' | 'æ') {
                    chars[index] = 'a';
                } else if matches!(current, 'Å' | 'Ä' | 'Æ') {
                    chars[index] = 'A';
                } else if matches!(current, 'ø' | 'ö') {
                    chars[index] = 'o';
                } else if matches!(current, 'Ø' | 'Ö') {
                    chars[index] = 'O';
                } else if index + 1 < chars.len() {
                    let next = chars[index + 1];
                    let drop_next = if matches!(current, 'a' | 'A') {
                        matches!(next, 'a' | 'A' | 'e' | 'E' | 'o' | 'O')
                    } else {
                        matches!(current, 'o' | 'O') && matches!(next, 'e' | 'E' | 'o' | 'O')
                    };
                    if drop_next {
                        chars.remove(index + 1);
                        index += 1;
                        continue;
                    }
                }
                index += 1;
            }
            token.term = chars.into_iter().collect();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// A folding rule [`ScandinavianNormalizer`] can apply to a doubled spelling.
///
/// Lucene's `ScandinavianNormalizer.Foldings`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Foldings {
    /// `aa` or `aA`/`Aa`/`AA` folds to a ring (`å`/`Å`).
    Aa,
    /// `ao` (any case) folds to a ring (`å`/`Å`).
    Ao,
    /// `ae` (any case) folds to an ash (`æ`/`Æ`).
    Ae,
    /// `oe` (any case) folds to an o-slash (`ø`/`Ø`).
    Oe,
    /// `oo` (any case) folds to an o-slash (`ø`/`Ø`).
    Oo,
}

impl Foldings {
    /// Every folding, Lucene's `ALL_FOLDINGS`.
    pub const ALL: [Foldings; 5] = [
        Foldings::Aa,
        Foldings::Ao,
        Foldings::Ae,
        Foldings::Oe,
        Foldings::Oo,
    ];
}

/// Folds interchangeable Scandinavian spellings in a token term.
///
/// Lucene's `ScandinavianNormalizer`. The `ä`/`ö` variants collapse to their
/// Norwegian/Danish counterparts unconditionally, and the doubled spellings
/// (`aa`, `ao`, `ae`, `oe`, `oo`) collapse according to the enabled
/// [`Foldings`], preserving case. [`ScandinavianNormalizationFilter`] uses every
/// folding.
#[derive(Clone, Debug)]
pub struct ScandinavianNormalizer {
    foldings: BTreeSet<Foldings>,
}

impl Default for ScandinavianNormalizer {
    fn default() -> Self {
        ScandinavianNormalizer::new(Foldings::ALL)
    }
}

impl ScandinavianNormalizer {
    /// Creates a normalizer applying the given `foldings`.
    pub fn new(foldings: impl IntoIterator<Item = Foldings>) -> Self {
        ScandinavianNormalizer {
            foldings: foldings.into_iter().collect(),
        }
    }

    /// The enabled foldings, in order.
    pub fn foldings(&self) -> Vec<Foldings> {
        self.foldings.iter().copied().collect()
    }

    /// Whether `folding` is enabled.
    pub fn folds(&self, folding: Foldings) -> bool {
        self.foldings.contains(&folding)
    }

    /// Folds `term`, returning the normalized string.
    ///
    /// A convenience over [`process`](Self::process) for callers that hold a
    /// term rather than a character buffer.
    pub fn process_str(&self, term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        self.process(&mut chars);
        chars.into_iter().collect()
    }

    /// Folds `chars` in place, Lucene's `processToken`.
    ///
    /// A doubled spelling consumes its second character and is replaced by the
    /// matching one-character form, so the caller must pass an owned buffer that
    /// may shrink.
    pub fn process(&self, chars: &mut Vec<char>) {
        let mut index = 0;
        while index < chars.len() {
            let current = chars[index];
            if current == 'ä' {
                chars[index] = 'æ';
            } else if current == 'Ä' {
                chars[index] = 'Æ';
            } else if current == 'ö' {
                chars[index] = 'ø';
            } else if current == 'Ö' {
                chars[index] = 'Ø';
            } else if index + 1 < chars.len() {
                let next = chars[index + 1];
                // `aa`/`ao` fold to a ring, `ae` to an ash, `oe`/`oo` to an
                // o-slash; case is preserved.
                let fold = match current {
                    'a' | 'A'
                        if (self.folds(Foldings::Aa) && matches!(next, 'a' | 'A'))
                            || (self.folds(Foldings::Ao) && matches!(next, 'o' | 'O')) =>
                    {
                        Some(('å', 'Å'))
                    }
                    'a' | 'A' if self.folds(Foldings::Ae) && matches!(next, 'e' | 'E') => {
                        Some(('æ', 'Æ'))
                    }
                    'o' | 'O'
                        if (self.folds(Foldings::Oe) && matches!(next, 'e' | 'E'))
                            || (self.folds(Foldings::Oo) && matches!(next, 'o' | 'O')) =>
                    {
                        Some(('ø', 'Ø'))
                    }
                    _ => None,
                };
                if let Some((lower, upper)) = fold {
                    chars[index] = if current.is_ascii_uppercase() {
                        upper
                    } else {
                        lower
                    };
                    chars.remove(index + 1);
                    index += 1;
                    continue;
                }
            }
            index += 1;
        }
    }
}

/// Normalizes interchangeable Scandinavian characters, Lucene's
/// `ScandinavianNormalizationFilter`.
///
/// Like [`ScandinavianFoldingFilter`] it understands that `æ`/`ä` and `ø`/`ö` are
/// interchangeable and that `aa`, `ao`, `ae`, `oe` and `oo` are keyboard
/// spellings, but it keeps the distinguishing letters instead of flattening to
/// `a`/`o`: `ä` becomes `æ`, `ö` becomes `ø`, and the doubled spellings become
/// `å` (`aa`, `ao`), `æ` (`ae`) or `ø` (`oe`, `oo`). Ring-a (`å`) itself is left
/// alone, so a Swedish `blåbærsyltetøj` and its folded forms converge.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScandinavianNormalizationFilter;

impl ScandinavianNormalizationFilter {
    /// Creates a Scandinavian-normalizing filter using every folding.
    pub const fn new() -> Self {
        ScandinavianNormalizationFilter
    }
}

impl TokenFilter for ScandinavianNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        let normalizer = ScandinavianNormalizer::default();
        for token in &mut tokens {
            let mut chars: Vec<char> = token.term.chars().collect();
            normalizer.process(&mut chars);
            token.term = chars.into_iter().collect();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Lowercases Greek token text, Lucene's `GreekLowerCaseFilter`.
///
/// Besides lowercasing, it removes the tonos and dialytika accents from the
/// Greek vowels — mapping both accented forms and final sigma to their base
/// lowercase letters (`ά`→`α`, `ϊ`→`ι`, `ς`→`σ`) — so that differently accented
/// spellings index to the same term.
#[derive(Clone, Copy, Debug, Default)]
pub struct GreekLowerCaseFilter;

impl GreekLowerCaseFilter {
    /// Creates a Greek-lowercasing filter.
    pub const fn new() -> Self {
        GreekLowerCaseFilter
    }
}

/// Lowercases one Greek code point, folding the accented forms and final sigma.
fn greek_lower(c: char) -> char {
    match c {
        // Both lowercase sigmas standardize to small sigma.
        '\u{03C2}' => '\u{03C3}',
        // Alpha.
        '\u{0386}' | '\u{03AC}' => '\u{03B1}',
        // Epsilon.
        '\u{0388}' | '\u{03AD}' => '\u{03B5}',
        // Eta.
        '\u{0389}' | '\u{03AE}' => '\u{03B7}',
        // Iota, with tonos and/or dialytika.
        '\u{038A}' | '\u{03AA}' | '\u{03AF}' | '\u{03CA}' | '\u{0390}' => '\u{03B9}',
        // Upsilon, with tonos and/or dialytika.
        '\u{038E}' | '\u{03AB}' | '\u{03CD}' | '\u{03CB}' | '\u{03B0}' => '\u{03C5}',
        // Omicron.
        '\u{038C}' | '\u{03CC}' => '\u{03BF}',
        // Omega.
        '\u{038F}' | '\u{03CE}' => '\u{03C9}',
        // Reserved code point kept as final sigma for old-index compatibility.
        '\u{03A2}' => '\u{03C2}',
        other => other.to_lowercase().next().unwrap_or(other),
    }
}

impl TokenFilter for GreekLowerCaseFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = token.term.chars().map(greek_lower).collect();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Lowercases Irish token text, Lucene's `IrishLowerCaseFilter`.
///
/// When a word starts with `n` or `t` before an upper-case vowel, the t-prothesis
/// or n-eclipsis is marked with a hyphen (`nAthair` → `n-athair`) before the rest
/// is lowercased.
#[derive(Clone, Copy, Debug, Default)]
pub struct IrishLowerCaseFilter;

impl IrishLowerCaseFilter {
    /// Creates an Irish-lowercasing filter.
    pub const fn new() -> Self {
        IrishLowerCaseFilter
    }
}

/// Whether `c` is an upper-case Irish vowel, including the acute-accented fada.
fn is_upper_irish_vowel(c: char) -> bool {
    matches!(
        c,
        'A' | 'E'
            | 'I'
            | 'O'
            | 'U'
            | '\u{00C1}'
            | '\u{00C9}'
            | '\u{00CD}'
            | '\u{00D3}'
            | '\u{00DA}'
    )
}

impl TokenFilter for IrishLowerCaseFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            let chars: Vec<char> = token.term.chars().collect();
            let mut output = String::with_capacity(token.term.len() + 1);
            let mut start = 0;
            if chars.len() > 1 && matches!(chars[0], 'n' | 't') && is_upper_irish_vowel(chars[1]) {
                output.push(chars[0]);
                output.push('-');
                start = 1;
            }
            for c in &chars[start..] {
                output.extend(c.to_lowercase());
            }
            token.term = output;
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Lowercases Turkish token text, Lucene's `TurkishLowerCaseFilter`.
///
/// Turkish has two kinds of `i`: the dotted `i`/`İ` and the dotless `ı`/`I`.
/// An `I` followed by U+0307 COMBINING DOT ABOVE (possibly with other combining
/// marks in between) becomes `i` and the dot is removed; any other `I` becomes
/// `ı`. Every other code point takes its simple lowercase, as Java's
/// `Character.toLowerCase` gives it — notably `İ` (U+0130) becomes a plain `i`
/// rather than the `i` + U+0307 a full case mapping would produce.
#[derive(Clone, Copy, Debug, Default)]
pub struct TurkishLowerCaseFilter;

impl TurkishLowerCaseFilter {
    /// Creates a Turkish-lowercasing filter.
    pub const fn new() -> Self {
        TurkishLowerCaseFilter
    }
}

/// U+0307 COMBINING DOT ABOVE, the mark Turkish treats as an integral part of
/// a dotted `i`.
const COMBINING_DOT_ABOVE: char = '\u{0307}';

/// Whether `c` is a Unicode non-spacing mark.
///
/// Rust's standard library exposes no general-category data, so this covers the
/// combining-mark blocks a word can actually contain; U+0307, the mark this
/// filter acts on, is in the first of them.
fn is_combining_mark(c: char) -> bool {
    matches!(c,
        '\u{0300}'..='\u{036F}'
        | '\u{1AB0}'..='\u{1AFF}'
        | '\u{1DC0}'..='\u{1DFF}'
        | '\u{20D0}'..='\u{20FF}')
}

/// Whether a combining dot above follows `chars[start..]`, skipping over any
/// other non-spacing marks, as Lucene's `isBeforeDot`.
fn is_before_dot(chars: &[char], start: usize) -> bool {
    for &c in &chars[start.min(chars.len())..] {
        if !is_combining_mark(c) {
            return false;
        }
        if c == COMBINING_DOT_ABOVE {
            return true;
        }
    }
    false
}

/// The simple lowercase of `code_point`, which is what Java's
/// `Character.toLowerCase(int)` returns.
fn simple_lowercase(code_point: char) -> char {
    if code_point == '\u{0130}' {
        return 'i';
    }
    code_point.to_lowercase().next().unwrap_or(code_point)
}

impl TokenFilter for TurkishLowerCaseFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            let mut chars: Vec<char> = token.term.chars().collect();
            let mut index = 0;
            // Set when the current position follows an `I`, so the combining
            // dot above that makes it a dotted `i` is handled here.
            let mut after_i = false;
            while index < chars.len() {
                let c = chars[index];
                after_i = c == 'I' || (after_i && is_combining_mark(c));
                if after_i {
                    if c == COMBINING_DOT_ABOVE {
                        // Mirrors composed lowercasing: drop the dot entirely.
                        chars.remove(index);
                        continue;
                    }
                    if c == 'I' {
                        if is_before_dot(&chars, index + 1) {
                            chars[index] = 'i';
                        } else {
                            chars[index] = '\u{0131}';
                            after_i = false;
                        }
                        index += 1;
                        continue;
                    }
                }
                chars[index] = simple_lowercase(c);
                index += 1;
            }
            token.term = chars.into_iter().collect();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Applies title-case capitalization rules to tokens, Lucene's
/// `CapitalizationFilter`.
///
/// Each word inside a token (words are separated by a character `<= ' '` or a
/// `.`) gets its first letter upper-cased and the rest lower-cased, unless the
/// word is shorter than `min_word_length`, appears in the `keep` set, or starts
/// with one of the `ok_prefix` strings. With `only_first_word` only the first
/// word of a token is capitalized and the remaining words are lower-cased. A
/// token containing more than `max_word_count` words is restored unchanged, and a
/// token at least `max_token_length` characters long is skipped.
#[derive(Clone, Debug)]
pub struct CapitalizationFilter {
    only_first_word: bool,
    keep: BTreeSet<String>,
    force_first_letter: bool,
    ok_prefix: Vec<String>,
    min_word_length: usize,
    max_word_count: usize,
    max_token_length: usize,
}

impl Default for CapitalizationFilter {
    fn default() -> Self {
        CapitalizationFilter {
            only_first_word: true,
            keep: BTreeSet::new(),
            force_first_letter: true,
            ok_prefix: Vec::new(),
            min_word_length: 0,
            max_word_count: usize::MAX,
            max_token_length: usize::MAX,
        }
    }
}

impl CapitalizationFilter {
    /// Creates a filter with Lucene's default parameters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether only the first word of each token is capitalized.
    pub fn only_first_word(mut self, only_first_word: bool) -> Self {
        self.only_first_word = only_first_word;
        self
    }

    /// Sets the words that keep their original capitalization.
    pub fn keep<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keep = words.into_iter().map(Into::into).collect();
        self
    }

    /// Sets whether a kept first word still gets a capitalized first letter.
    pub fn force_first_letter(mut self, force_first_letter: bool) -> Self {
        self.force_first_letter = force_first_letter;
        self
    }

    /// Sets the prefixes that suppress capitalization.
    pub fn ok_prefix<I, S>(mut self, prefixes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.ok_prefix = prefixes.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the shortest word that will be capitalized.
    pub fn min_word_length(mut self, min_word_length: usize) -> Self {
        self.min_word_length = min_word_length;
        self
    }

    /// Sets the word count above which a token is left unchanged.
    pub fn max_word_count(mut self, max_word_count: usize) -> Self {
        self.max_word_count = max_word_count.max(1);
        self
    }

    /// Sets the token length (in characters) at or above which a token is
    /// skipped.
    pub fn max_token_length(mut self, max_token_length: usize) -> Self {
        self.max_token_length = max_token_length.max(1);
        self
    }

    /// Capitalizes one word living at `offset..offset + length` in `chars`.
    fn process_word(&self, chars: &mut [char], offset: usize, length: usize, word_count: usize) {
        if length < 1 {
            return;
        }
        if self.only_first_word && word_count > 0 {
            for c in &mut chars[offset..offset + length] {
                *c = c.to_lowercase().next().unwrap_or(*c);
            }
            return;
        }
        let word: String = chars[offset..offset + length].iter().collect();
        if self.keep.contains(&word) {
            if word_count == 0 && self.force_first_letter {
                chars[offset] = chars[offset].to_uppercase().next().unwrap_or(chars[offset]);
            }
            return;
        }
        if length < self.min_word_length {
            return;
        }
        if self
            .ok_prefix
            .iter()
            .any(|prefix| word.starts_with(prefix.as_str()))
        {
            return;
        }
        chars[offset] = chars[offset].to_uppercase().next().unwrap_or(chars[offset]);
        for c in &mut chars[offset + 1..offset + length] {
            *c = c.to_lowercase().next().unwrap_or(*c);
        }
    }
}

impl TokenFilter for CapitalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            let mut chars: Vec<char> = token.term.chars().collect();
            let length = chars.len();
            if length >= self.max_token_length {
                continue;
            }
            let backup = chars.clone();
            let mut word_count = 0usize;
            let mut last_word_start = 0usize;
            let mut i = 0usize;
            while i < length {
                if chars[i] <= ' ' || chars[i] == '.' {
                    let word_length = i - last_word_start;
                    if word_length > 0 {
                        self.process_word(&mut chars, last_word_start, word_length, word_count);
                        word_count += 1;
                        last_word_start = i + 1;
                        i += 1;
                    }
                }
                i += 1;
            }
            if last_word_start < length {
                self.process_word(
                    &mut chars,
                    last_word_start,
                    length - last_word_start,
                    word_count,
                );
                word_count += 1;
            }
            if word_count > self.max_word_count {
                chars = backup;
            }
            token.term = chars.into_iter().collect();
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Keeps only the leading tokens whose 1-based position does not exceed
/// `max_position`, Lucene's `LimitTokenPositionFilter`.
///
/// Lucene counts the position of the first token as `1` and adds each token's
/// position increment thereafter; the first token beyond the limit, and every
/// token after it, is dropped. Lucene's `consumeAllTokens` option has no effect
/// in this port because the whole token vector is already materialized.
#[derive(Clone, Copy, Debug)]
pub struct LimitTokenPositionFilter {
    max_position: i32,
}

impl LimitTokenPositionFilter {
    /// Creates a filter accepting positions up to and including `max_position`.
    ///
    /// # Panics
    ///
    /// Panics when `max_position` is below `1`, matching Lucene.
    pub fn new(max_position: i32) -> Self {
        assert!(
            max_position >= 1,
            "maxTokenPosition must be greater than zero"
        );
        LimitTokenPositionFilter { max_position }
    }
}

impl TokenFilter for LimitTokenPositionFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut kept = Vec::new();
        let mut token_position: i32 = 0;
        let mut previous: Option<i32> = None;
        for token in tokens {
            let increment = match previous {
                None => 1,
                Some(position) => token.position - position,
            };
            token_position += increment;
            if token_position <= self.max_position {
                previous = Some(token.position);
                kept.push(token);
            } else {
                break;
            }
        }
        kept
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Encodes an `f32` payload the way Lucene's `PayloadHelper.encodeFloat` does:
/// four big-endian bytes.
pub fn encode_float_payload(payload: f32) -> [u8; 4] {
    payload.to_be_bytes()
}

/// Encodes an `i32` payload the way Lucene's `PayloadHelper.encodeInt` does:
/// four big-endian bytes.
pub fn encode_int_payload(payload: i32) -> [u8; 4] {
    payload.to_be_bytes()
}

/// Decodes a payload written by [`encode_float_payload`].
///
/// # Panics
///
/// Panics when fewer than four bytes are given, mirroring Lucene's
/// `PayloadHelper.decodeFloat` contract ("the length of the array must be at
/// least offset + 4 long").
pub fn decode_float_payload(bytes: &[u8]) -> f32 {
    let chunk: [u8; 4] = bytes[..4].try_into().expect("float payload needs 4 bytes");
    f32::from_be_bytes(chunk)
}

/// Decodes a payload written by [`encode_int_payload`].
///
/// # Panics
///
/// Panics when fewer than four bytes are given, mirroring Lucene's
/// `PayloadHelper.decodeInt` contract.
pub fn decode_int_payload(bytes: &[u8]) -> i32 {
    let chunk: [u8; 4] = bytes[..4].try_into().expect("int payload needs 4 bytes");
    i32::from_be_bytes(chunk)
}

/// How a delimited payload's text becomes bytes, Lucene's `PayloadEncoder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadEncoder {
    /// The payload text's UTF-8 bytes, Lucene's `IdentityEncoder`.
    Identity,
    /// The payload text parsed as an `f32`, Lucene's `FloatEncoder`.
    Float,
    /// The payload text parsed as an `i32`, Lucene's `IntegerEncoder`.
    Integer,
}

impl PayloadEncoder {
    /// Encodes `text`, or returns `None` when a numeric payload cannot be
    /// parsed (Lucene throws instead; this port drops the payload).
    fn encode(self, text: &str) -> Option<BytesRef> {
        match self {
            PayloadEncoder::Identity => Some(BytesRef::from_slice(text.as_bytes())),
            PayloadEncoder::Float => text
                .parse::<f32>()
                .ok()
                .map(|value| BytesRef::from_slice(&encode_float_payload(value))),
            PayloadEncoder::Integer => text
                .parse::<i32>()
                .ok()
                .map(|value| BytesRef::from_slice(&encode_int_payload(value))),
        }
    }
}

/// Splits each token at the first `delimiter`, leaving the text before it as the
/// term and encoding the text after it into the payload, Lucene's
/// `DelimitedPayloadTokenFilter`.
///
/// A token containing no delimiter has its payload cleared. The tokenizer must
/// not split on the delimiter for this to work.
#[derive(Clone, Copy, Debug)]
pub struct DelimitedPayloadTokenFilter {
    delimiter: char,
    encoder: PayloadEncoder,
}

impl DelimitedPayloadTokenFilter {
    /// Creates a filter that splits on `|` with the given encoder.
    pub fn new(encoder: PayloadEncoder) -> Self {
        DelimitedPayloadTokenFilter {
            delimiter: '|',
            encoder,
        }
    }

    /// Creates a filter that splits on `delimiter` with the given encoder.
    pub fn with_delimiter(delimiter: char, encoder: PayloadEncoder) -> Self {
        DelimitedPayloadTokenFilter { delimiter, encoder }
    }
}

impl TokenFilter for DelimitedPayloadTokenFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            match token.term.find(self.delimiter) {
                Some(index) => {
                    let payload = &token.term[index + self.delimiter.len_utf8()..];
                    token.payload = self.encoder.encode(payload);
                    token.term.truncate(index);
                }
                None => token.payload = None,
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// A read-only map of stemmer overrides, Lucene's
/// `StemmerOverrideFilter.StemmerOverrideMap`.
///
/// Lucene backs this with a `BYTE4` FST carrying byte-sequence outputs; this
/// port uses an exact-key map instead. The two are observationally equivalent
/// because Lucene's lookup walks every code point of the token and only accepts
/// a final arc, i.e. an exact whole-token match.
#[derive(Clone, Debug, Default)]
pub struct StemmerOverrideMap {
    entries: BTreeMap<String, String>,
    ignore_case: bool,
}

impl StemmerOverrideMap {
    /// Creates a map from already-normalized `(term, override)` entries.
    pub fn new(entries: BTreeMap<String, String>, ignore_case: bool) -> Self {
        StemmerOverrideMap {
            entries,
            ignore_case,
        }
    }

    /// Whether lookups ignore case.
    pub fn ignores_case(&self) -> bool {
        self.ignore_case
    }

    /// The override for `term`, if the map has one.
    pub fn get(&self, term: &str) -> Option<&str> {
        if self.ignore_case {
            let lower = lower_case_code_points(term);
            self.entries.get(&lower).map(String::as_str)
        } else {
            self.entries.get(term).map(String::as_str)
        }
    }
}

/// Lowercases `text` one code point at a time, mirroring `Character.toLowerCase`.
fn lower_case_code_points(text: &str) -> String {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// Builds a [`StemmerOverrideMap`], Lucene's `StemmerOverrideFilter.Builder`.
#[derive(Clone, Debug, Default)]
pub struct StemmerOverrideFilterBuilder {
    entries: BTreeMap<String, String>,
    ignore_case: bool,
}

impl StemmerOverrideFilterBuilder {
    /// Creates a builder that respects case.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a builder that lowercases keys and lookups.
    pub fn with_ignore_case(ignore_case: bool) -> Self {
        StemmerOverrideFilterBuilder {
            entries: BTreeMap::new(),
            ignore_case,
        }
    }

    /// Adds `input -> output`.
    ///
    /// Returns `false` when `input` was already added (the first wins), matching
    /// Lucene's `BytesRefHash` behaviour.
    pub fn add(&mut self, input: &str, output: &str) -> bool {
        let key = if self.ignore_case {
            lower_case_code_points(input)
        } else {
            input.to_string()
        };
        if self.entries.contains_key(&key) {
            return false;
        }
        self.entries.insert(key, output.to_string());
        true
    }

    /// Finishes the map.
    pub fn build(self) -> StemmerOverrideMap {
        StemmerOverrideMap {
            entries: self.entries,
            ignore_case: self.ignore_case,
        }
    }
}

/// Overrides a downstream keyword-aware stemmer with custom dictionary stems,
/// Lucene's `StemmerOverrideFilter`.
///
/// A token whose term is in the dictionary is replaced by its override and
/// marked as a [keyword](Token::keyword), so a later stemmer leaves it alone.
/// Tokens already marked as keywords, and tokens absent from the dictionary, are
/// untouched.
#[derive(Clone, Debug)]
pub struct StemmerOverrideFilter {
    map: StemmerOverrideMap,
}

impl StemmerOverrideFilter {
    /// Creates the filter over `map`.
    pub fn new(map: StemmerOverrideMap) -> Self {
        StemmerOverrideFilter { map }
    }

    /// The dictionary this filter consults.
    pub fn map(&self) -> &StemmerOverrideMap {
        &self.map
    }
}

impl TokenFilter for StemmerOverrideFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if token.keyword {
                continue;
            }
            if let Some(stem) = self.map.get(&token.term) {
                token.term = stem.to_string();
                token.keyword = true;
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Copies each token's type into its payload, Lucene's
/// `TypeAsPayloadTokenFilter`.
///
/// The payload is the type's UTF-8 bytes; an empty type leaves the payload
/// untouched.
#[derive(Clone, Copy, Debug, Default)]
pub struct TypeAsPayloadTokenFilter;

impl TypeAsPayloadTokenFilter {
    /// Creates the filter.
    pub fn new() -> Self {
        TypeAsPayloadTokenFilter
    }
}

impl TokenFilter for TypeAsPayloadTokenFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.token_type.is_empty() {
                token.payload = Some(BytesRef::from_slice(token.token_type.as_bytes()));
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Assigns a fixed numeric payload to every token whose type matches, Lucene's
/// `NumericPayloadTokenFilter`.
///
/// The payload is four big-endian bytes ([`encode_float_payload`]). Tokens of
/// any other type keep whatever payload they already had.
#[derive(Clone, Debug)]
pub struct NumericPayloadTokenFilter {
    payload: f32,
    type_match_name: String,
}

impl NumericPayloadTokenFilter {
    /// Creates a filter that stamps `payload` onto tokens typed `type_match`.
    ///
    /// # Panics
    ///
    /// Panics when `type_match` is empty, matching Lucene's
    /// `Objects.requireNonNull`.
    pub fn new(payload: f32, type_match: impl Into<String>) -> Self {
        let type_match_name = type_match.into();
        assert!(!type_match_name.is_empty(), "typeMatch must not be null");
        NumericPayloadTokenFilter {
            payload,
            type_match_name,
        }
    }
}

impl TokenFilter for NumericPayloadTokenFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        let encoded = encode_float_payload(self.payload);
        for token in &mut tokens {
            if token.token_type == self.type_match_name {
                token.payload = Some(BytesRef::from_slice(&encoded));
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Writes each token's start and end offset into its payload, Lucene's
/// `TokenOffsetPayloadTokenFilter`.
///
/// The payload is eight bytes: the start offset as a big-endian `i32` followed
/// by the end offset as a big-endian `i32`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TokenOffsetPayloadTokenFilter;

impl TokenOffsetPayloadTokenFilter {
    /// Creates the filter.
    pub fn new() -> Self {
        TokenOffsetPayloadTokenFilter
    }
}

impl TokenFilter for TokenOffsetPayloadTokenFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            let mut data = [0u8; 8];
            data[..4].copy_from_slice(&encode_int_payload(token.start_offset as i32));
            data[4..].copy_from_slice(&encode_int_payload(token.end_offset as i32));
            token.payload = Some(BytesRef::from_slice(&data));
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Drops tokens whose term holds too few or too many Unicode code points,
/// Lucene's `CodepointCountFilter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodepointCountFilter {
    min: usize,
    max: usize,
}

impl CodepointCountFilter {
    /// Creates a filter accepting code-point counts in `min..=max`.
    ///
    /// # Panics
    ///
    /// Panics when `min` is non-zero and `min > max`, matching Lucene's
    /// `IllegalArgumentException`s.
    pub fn new(min: usize, max: usize) -> Self {
        assert!(
            min <= max,
            "maximum length must not be less than minimum length"
        );
        CodepointCountFilter { min, max }
    }
}

impl TokenFilter for CodepointCountFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        // Lucene first compares the UTF-16 length to narrow the range, then
        // counts code points. Counting directly is observationally equivalent
        // because the code-point count always lies in
        // `[length / 2, length]`.
        tokens
            .into_iter()
            .filter(|token| {
                let count = token.term.chars().count();
                count >= self.min && count <= self.max
            })
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Passes tokens until one starts past a limit, Lucene's
/// `LimitTokenOffsetFilter`.
///
/// The first token whose start offset exceeds `max_start_offset` and every token
/// after it are dropped. Lucene's `consumeAllTokens` option has no effect in
/// this port because the whole token vector is already materialized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitTokenOffsetFilter {
    max_start_offset: i32,
}

impl LimitTokenOffsetFilter {
    /// Creates a filter accepting tokens starting at or before
    /// `max_start_offset`.
    ///
    /// # Panics
    ///
    /// Panics when `max_start_offset` is negative, matching Lucene's
    /// `IllegalArgumentException`.
    pub fn new(max_start_offset: i32) -> Self {
        assert!(max_start_offset >= 0, "maxStartOffset must be >= zero");
        LimitTokenOffsetFilter { max_start_offset }
    }
}

impl TokenFilter for LimitTokenOffsetFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut kept = Vec::new();
        for token in tokens {
            if token.start_offset as i32 <= self.max_start_offset {
                kept.push(token);
            } else {
                break;
            }
        }
        kept
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Removes tokens duplicating the term text of an earlier token at the same
/// position, Lucene's `RemoveDuplicatesTokenFilter`.
///
/// The set of seen terms is reset whenever a token carries a positive position
/// increment, so only tokens sharing a position are compared with one another.
#[derive(Clone, Copy, Debug, Default)]
pub struct RemoveDuplicatesTokenFilter;

impl RemoveDuplicatesTokenFilter {
    /// Creates the filter.
    pub fn new() -> Self {
        RemoveDuplicatesTokenFilter
    }
}

impl TokenFilter for RemoveDuplicatesTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut kept = Vec::new();
        let mut previous: BTreeSet<String> = BTreeSet::new();
        let mut previous_position: Option<i32> = None;
        for token in tokens {
            let increment = match previous_position {
                None => 1,
                Some(position) => token.position - position,
            };
            if increment > 0 {
                previous.clear();
            }
            let duplicate = increment == 0 && previous.contains(&token.term);
            previous.insert(token.term.clone());
            previous_position = Some(token.position);
            if !duplicate {
                kept.push(token);
            }
        }
        kept
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Emits each token's type as an extra token at the same position, Lucene's
/// `TypeAsSynonymFilter`.
///
/// For every token whose type is not in `ignore`, a synonym token is produced
/// immediately before it, sharing its position and offsets but carrying
/// [`prefix`](Self::prefix) followed by the type as its term. The original
/// token follows unchanged.
///
/// Lucene also propagates a flags attribute (masked by `synFlagsMask`); this
/// port has no flags attribute on [`Token`], so that option has no effect.
#[derive(Clone, Debug, Default)]
pub struct TypeAsSynonymFilter {
    prefix: String,
    ignore: BTreeSet<String>,
}

impl TypeAsSynonymFilter {
    /// Creates a filter with no prefix that emits every type.
    pub fn new() -> Self {
        Self::default()
    }

    /// Prepends `prefix` to each emitted synonym.
    pub fn with_prefix(prefix: impl Into<String>) -> Self {
        TypeAsSynonymFilter {
            prefix: prefix.into(),
            ignore: BTreeSet::new(),
        }
    }

    /// Sets the types that are left alone (no synonym is emitted).
    pub fn ignore<I, S>(mut self, types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.ignore = types.into_iter().map(Into::into).collect();
        self
    }
}

impl TokenFilter for TypeAsSynonymFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut out = Vec::with_capacity(tokens.len());
        for token in tokens {
            if !self.ignore.contains(&token.token_type) {
                let mut synonym = token.clone();
                synonym.term = format!("{}{}", self.prefix, token.token_type);
                out.push(synonym);
            }
            out.push(token);
        }
        out
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Runs a wrapped [`TokenFilter`] only over selected runs of tokens.
///
/// Lucene's `ConditionalTokenFilter`. The stream is walked left to right; each
/// maximal run of tokens for which [`should_filter`](Self::should_filter) holds
/// is passed through `filter`, and every other token is emitted untouched. This
/// is how Lucene's streaming delegate behaves: the wrapped filter sees only the
/// tokens it is meant to touch, with their original neighbours preserved within
/// the run, and the run's output is spliced back into the stream in place.
pub struct ConditionalTokenFilter {
    wrapped: Box<dyn TokenFilter>,
    should_filter: std::sync::Arc<dyn Fn(&Token) -> bool + Send + Sync>,
}

impl ConditionalTokenFilter {
    /// Creates a filter that applies `wrapped` to the tokens `should_filter`
    /// admits.
    pub fn new(
        wrapped: Box<dyn TokenFilter>,
        should_filter: impl Fn(&Token) -> bool + Send + Sync + 'static,
    ) -> Self {
        ConditionalTokenFilter {
            wrapped,
            should_filter: std::sync::Arc::new(should_filter),
        }
    }
}

impl fmt::Debug for ConditionalTokenFilter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConditionalTokenFilter")
            .field("wrapped", &self.wrapped)
            .finish()
    }
}

impl TokenFilter for ConditionalTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut out = Vec::with_capacity(tokens.len());
        let mut run = Vec::new();
        for token in tokens {
            if (self.should_filter)(&token) {
                run.push(token);
                continue;
            }
            flush_run(&mut out, &mut run, &*self.wrapped);
            out.push(token);
        }
        flush_run(&mut out, &mut run, &*self.wrapped);
        out
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(ConditionalTokenFilter {
            wrapped: self.wrapped.clone(),
            // Sharing the predicate keeps the clone's behaviour identical.
            should_filter: std::sync::Arc::clone(&self.should_filter),
        })
    }
}

/// Applies the wrapped filter to a buffered run and appends its output.
fn flush_run(out: &mut Vec<Token>, run: &mut Vec<Token>, wrapped: &dyn TokenFilter) {
    if run.is_empty() {
        return;
    }
    out.extend(wrapped.filter(std::mem::take(run)));
}

/// Applies a wrapped filter to every token except a protected set.
///
/// Lucene's `ProtectedTermFilter`, a [`ConditionalTokenFilter`] whose predicate
/// admits tokens that are *not* protected terms. Protected terms — dictionary
/// words, for instance — pass through unmodified while everything else is
/// filtered.
#[derive(Clone, Debug)]
pub struct ProtectedTermFilter {
    protected: BTreeSet<String>,
    wrapped: Box<dyn TokenFilter>,
}

impl ProtectedTermFilter {
    /// Creates a filter applying `wrapped` only to unprotected tokens.
    pub fn new<I, S>(protected: I, wrapped: Box<dyn TokenFilter>) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        ProtectedTermFilter {
            protected: protected.into_iter().map(Into::into).collect(),
            wrapped,
        }
    }

    /// The protected terms, in sorted order.
    pub fn protected(&self) -> Vec<&str> {
        self.protected.iter().map(String::as_str).collect()
    }
}

impl TokenFilter for ProtectedTermFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut out = Vec::with_capacity(tokens.len());
        let mut run = Vec::new();
        for token in tokens {
            // Runs are built by hand rather than through `ConditionalTokenFilter`
            // so the predicate borrows `self.protected` without boxing.
            if self.protected.contains(&token.term) {
                flush_run(&mut out, &mut run, &*self.wrapped);
                out.push(token);
            } else {
                run.push(token);
            }
        }
        flush_run(&mut out, &mut run, &*self.wrapped);
        out
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Drops tokens carrying a flag.
///
/// Lucene's `DropIfFlaggedFilter`, which removes a token when all bits of a
/// `dropFlags` mask are set on its `FlagsAttribute`. This port keeps a single
/// boolean flag, [`Token::keyword`], so the filter drops the keyword-flagged
/// tokens that a marker such as [`SetKeywordMarkerFilter`] or
/// [`KeywordRepeatFilter`] produced.
#[derive(Clone, Copy, Debug, Default)]
pub struct DropIfFlaggedFilter;

impl DropIfFlaggedFilter {
    /// Creates a filter dropping keyword-flagged tokens.
    pub const fn new() -> Self {
        DropIfFlaggedFilter
    }
}

impl TokenFilter for DropIfFlaggedFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens.into_iter().filter(|token| !token.keyword).collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// The separator label Lucene joins tokens with, its
/// `ConcatenateGraphFilter.SEP_LABEL` (`TokenStreamToAutomaton.POS_SEP`, `0x1F`).
pub const SEP_LABEL: char = '\u{1f}';

/// Lucene's `ConcatenateGraphFilter.DEFAULT_MAX_GRAPH_EXPANSIONS`.
pub const DEFAULT_MAX_GRAPH_EXPANSIONS: usize = 10_000;

/// Joins every path through the token graph into a single token.
///
/// Lucene's `ConcatenateGraphFilter`. The token stream is a graph: tokens
/// arriving at the same position are alternatives, and each token advances by
/// its [`position_length`](Token::position_length). Every distinct path from the
/// start to the last position becomes one output token, its terms joined by
/// `separator`. Plain text yields a single token; synonyms at the same position
/// yield several.
///
/// A gap in the positions — after a [`StopFilter`], say — either becomes an empty
/// step, which shows up as a doubled separator, or is skipped outright, depending
/// on `preserve_position_increments`. When a separator is configured, a
/// [`SEP_LABEL`] inside a term is escaped by doubling it so the output stays
/// unambiguous.
///
/// Lucene determinizes the graph before enumerating and raises
/// `TooComplexToDeterminizeException` past `max_graph_expansions`; this eager port
/// walks the paths directly and stops at the limit.
#[derive(Clone, Debug)]
pub struct ConcatenateGraphFilter {
    separator: Option<char>,
    preserve_position_increments: bool,
    max_graph_expansions: usize,
}

impl Default for ConcatenateGraphFilter {
    fn default() -> Self {
        ConcatenateGraphFilter::new()
    }
}

impl ConcatenateGraphFilter {
    /// Creates a filter using Lucene's defaults: [`SEP_LABEL`] as the separator,
    /// position gaps preserved, and up to
    /// [`DEFAULT_MAX_GRAPH_EXPANSIONS`] paths.
    pub fn new() -> Self {
        ConcatenateGraphFilter {
            separator: Some(SEP_LABEL),
            preserve_position_increments: true,
            max_graph_expansions: DEFAULT_MAX_GRAPH_EXPANSIONS,
        }
    }

    /// Creates a filter with an explicit separator; `None` joins terms with
    /// nothing between them.
    pub fn with_separator(separator: Option<char>) -> Self {
        ConcatenateGraphFilter {
            separator,
            ..ConcatenateGraphFilter::new()
        }
    }

    /// Creates a filter with every option explicit, Lucene's full constructor.
    pub fn with_options(
        separator: Option<char>,
        preserve_position_increments: bool,
        max_graph_expansions: usize,
    ) -> Self {
        ConcatenateGraphFilter {
            separator,
            preserve_position_increments,
            max_graph_expansions,
        }
    }

    /// The separator placed between joined terms, if any.
    pub fn separator(&self) -> Option<char> {
        self.separator
    }

    /// Whether position gaps become empty steps rather than being skipped.
    pub fn preserve_position_increments(&self) -> bool {
        self.preserve_position_increments
    }

    /// The maximum number of paths enumerated.
    pub fn max_graph_expansions(&self) -> usize {
        self.max_graph_expansions
    }

    /// Concatenates every path through `tokens` into one token each.
    ///
    /// The tokens are returned stacked at position `0`, the first with a positive
    /// increment and the rest with none, exactly as the stream Lucene produces.
    /// All of them carry the input's final end offset.
    pub fn concatenate(&self, tokens: &[Token]) -> Vec<Token> {
        if tokens.is_empty() {
            return Vec::new();
        }

        // Tokens sharing a position are alternatives, in stream order.
        let mut starts: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
        let mut max_end = 0;
        let mut end_offset = 0;
        for (index, token) in tokens.iter().enumerate() {
            starts.entry(token.position).or_default().push(index);
            max_end = max_end.max(token.position + token.position_length.max(1));
            end_offset = end_offset.max(token.end_offset);
        }

        let mut walker = GraphWalker {
            separator: self.separator,
            preserve_position_increments: self.preserve_position_increments,
            max_graph_expansions: self.max_graph_expansions,
            escape: self.separator.is_some(),
            tokens,
            starts: &starts,
            max_end,
            path: Vec::new(),
            results: Vec::new(),
            seen: BTreeSet::new(),
        };
        walker.walk(0);

        walker
            .results
            .into_iter()
            .map(|term| Token {
                term,
                end_offset,
                ..Token::default()
            })
            .collect()
    }
}

impl TokenFilter for ConcatenateGraphFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        self.concatenate(&tokens)
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Depth-first walk over the token graph, accumulated in [`ConcatenateGraphFilter`].
struct GraphWalker<'a> {
    separator: Option<char>,
    preserve_position_increments: bool,
    max_graph_expansions: usize,
    escape: bool,
    tokens: &'a [Token],
    starts: &'a BTreeMap<i32, Vec<usize>>,
    max_end: i32,
    path: Vec<String>,
    results: Vec<String>,
    seen: BTreeSet<String>,
}

impl GraphWalker<'_> {
    /// Extends the path starting at `slot` and records it once the end is reached.
    fn walk(&mut self, slot: i32) {
        if self.results.len() >= self.max_graph_expansions {
            return;
        }
        if slot >= self.max_end {
            let joined = join_path(&self.path, self.separator);
            // Determinizing the graph merges identical strings, so they are
            // recorded once.
            if self.seen.insert(joined.clone()) {
                self.results.push(joined);
            }
            return;
        }

        let alternatives = self.starts.get(&slot).cloned();
        match alternatives {
            Some(indices) => {
                for index in indices {
                    if self.results.len() >= self.max_graph_expansions {
                        return;
                    }
                    let token = &self.tokens[index];
                    self.path.push(change_token(&token.term, self.escape));
                    self.walk(slot + token.position_length.max(1));
                    self.path.pop();
                }
            }
            None if self.preserve_position_increments => {
                // A gap contributes an empty step, leaving two separators
                // side by side.
                self.path.push(String::new());
                self.walk(slot + 1);
                self.path.pop();
            }
            None => self.walk(slot + 1),
        }
    }
}

/// Joins `items` with `separator`, Lucene's `ConcatenateGraphFilter`.
fn join_path(items: &[String], separator: Option<char>) -> String {
    let mut joined = String::new();
    for (index, item) in items.iter().enumerate() {
        if index > 0
            && let Some(separator) = separator
        {
            joined.push(separator);
        }
        joined.push_str(item);
    }
    joined
}

/// Escapes the separator label inside a term by doubling it.
///
/// Lucene's `ConcatenateGraphFilter.EscapingTokenStreamToAutomaton.changeToken`.
/// Escaping only happens when a separator is configured.
fn change_token(term: &str, escape: bool) -> String {
    if !escape {
        return term.to_string();
    }
    let mut changed = String::with_capacity(term.len());
    for character in term.chars() {
        if character == SEP_LABEL {
            changed.push(character);
        }
        changed.push(character);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(term: &str, position: i32) -> Token {
        Token {
            term: term.to_string(),
            position,
            start_offset: 0,
            end_offset: 0,
            ..Token::default()
        }
    }

    /// The recorded terms of a token vector, for terser assertions.
    fn terms(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|token| token.term.as_str()).collect()
    }

    #[test]
    fn conditional_filter_applies_the_wrapped_filter_per_run() {
        // Every run is truncated to its first token, so the runs on either side
        // of "STOP" are handled independently and "STOP" is spliced back in
        // place.
        let filter = ConditionalTokenFilter::new(
            Box::new(LimitTokenCountFilter::new(1)),
            |token: &Token| token.term != "STOP",
        );
        let input = vec![
            token("a", 0),
            token("b", 1),
            token("STOP", 2),
            token("c", 3),
            token("d", 4),
        ];
        assert_eq!(terms(&filter.filter(input)), ["a", "STOP", "c"]);

        // A run at the very end is flushed too.
        let trailing = vec![token("x", 0), token("y", 1)];
        assert_eq!(terms(&filter.filter(trailing)), ["x"]);

        // Cloning shares the predicate and the wrapped filter.
        let clone = filter.clone_box();
        assert_eq!(
            terms(&clone.filter(vec![token("p", 0), token("q", 1)])),
            ["p"]
        );

        // The predicate is never consulted for an empty stream.
        assert!(filter.filter(Vec::new()).is_empty());
    }

    #[test]
    fn protected_term_filter_leaves_protected_terms_alone() {
        let filter = ProtectedTermFilter::new(["abcdef"], Box::new(TruncateTokenFilter::new(3)));
        let input = vec![token("abcdef", 0), token("ghijkl", 1), token("mn", 2)];
        // The protected term keeps its length; the others are truncated, and
        // "mn" is untouched because it is already short.
        assert_eq!(terms(&filter.filter(input)), ["abcdef", "ghi", "mn"]);
        assert_eq!(filter.protected(), ["abcdef"]);

        let clone = filter.clone_box();
        assert_eq!(terms(&clone.filter(vec![token("ghijkl", 0)])), ["ghi"]);
    }

    #[test]
    fn drop_if_flagged_filter_removes_keyword_tokens() {
        let mut keyword = token("running", 0);
        keyword.keyword = true;
        let kept = DropIfFlaggedFilter::new().filter(vec![keyword, token("dogs", 1)]);
        assert_eq!(terms(&kept), ["dogs"]);
        assert!(DropIfFlaggedFilter::new().filter(Vec::new()).is_empty());
    }

    #[test]
    fn scandinavian_normalizer_foldings_are_configurable() {
        // Every folding maps the doubled spellings and the Swedish variants.
        let all = ScandinavianNormalizer::default();
        assert_eq!(all.foldings().len(), 5);
        for (input, expected) in [
            ("aa", "å"),
            ("AA", "Å"),
            ("ao", "å"),
            ("ae", "æ"),
            ("oe", "ø"),
            ("oo", "ø"),
            ("blåbærsyltetøj", "blåbærsyltetøj"),
            ("träffa", "træffa"),
            ("tröja", "trøja"),
            ("Träffa", "Træffa"),
        ] {
            assert_eq!(all.process_str(input), expected, "all foldings of {input}");
        }

        // A subset only applies the foldings it was given; the Swedish variants
        // still collapse unconditionally.
        let ae_only = ScandinavianNormalizer::new([Foldings::Ae]);
        assert_eq!(ae_only.foldings(), [Foldings::Ae]);
        assert!(ae_only.folds(Foldings::Ae));
        assert!(!ae_only.folds(Foldings::Aa));
        assert_eq!(ae_only.process_str("aa"), "aa");
        assert_eq!(ae_only.process_str("ae"), "æ");
        assert_eq!(ae_only.process_str("ä"), "æ");
    }

    #[test]
    fn lowercase_rewrites_terms() {
        let tokens = LowerCaseFilter::new().filter(vec![token("Fox", 0), token("DOG", 1)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox", "dog"]);
    }

    #[test]
    fn stop_filter_removes_words_but_keeps_positions() {
        let filter = StopFilter::english();
        let tokens = filter.filter(vec![token("the", 0), token("fox", 1), token("a", 2)]);

        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox"]);
        // The surviving token keeps its original position, leaving a gap.
        assert_eq!(tokens[0].position, 1);
        assert!(filter.contains("the"));
        assert!(!filter.contains("fox"));
    }

    #[test]
    fn stop_filter_reports_how_many_positions_it_skipped_at_the_end() {
        let filter = StopFilter::english();

        // Nothing dropped: the stream ends on a token.
        let (kept, end) = filter.filter_with_end(vec![token("fox", 0), token("dog", 1)]);
        assert_eq!(kept.len(), 2);
        assert_eq!(end, 0);

        // A dropped tail: one position skipped after the last survivor.
        let (kept, end) = filter.filter_with_end(vec![token("fox", 0), token("the", 1)]);
        assert_eq!(kept.len(), 1);
        assert_eq!(end, 1);

        // Two dropped: two positions, and the one removed in the middle is not
        // counted because a token follows it.
        let (kept, end) = filter.filter_with_end(vec![
            token("fox", 0),
            token("the", 1),
            token("dog", 2),
            token("a", 3),
            token("an", 4),
        ]);
        let terms: Vec<&str> = kept.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox", "dog"]);
        assert_eq!(end, 2);

        // Everything dropped: the whole stream is skipped.
        let (kept, end) = filter.filter_with_end(vec![token("the", 0), token("a", 1)]);
        assert!(kept.is_empty());
        assert_eq!(end, 2);
    }

    #[test]
    fn ascii_folding_maps_accents_and_ligatures() {
        assert_eq!(ASCIIFoldingFilter::fold("café"), "cafe");
        assert_eq!(ASCIIFoldingFilter::fold("Æsop Straße"), "AEsop Strasse");
        assert_eq!(ASCIIFoldingFilter::fold("plain"), "plain");
    }

    #[test]
    fn ngram_filter_emits_all_grams() {
        let tokens = NGramTokenFilter::new(1, 2).filter(vec![token("abc", 0)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["a", "ab", "b", "bc", "c"]);
        // Every gram keeps the source token's position.
        assert!(tokens.iter().all(|token| token.position == 0));
    }

    #[test]
    fn edge_ngram_filter_anchors_grams() {
        let leading = EdgeNGramTokenFilter::new(1, 2).filter(vec![token("abcd", 0)]);
        let terms: Vec<&str> = leading.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["a", "ab"]);

        let trailing = EdgeNGramTokenFilter::from_end(1, 2).filter(vec![token("abcd", 0)]);
        let terms: Vec<&str> = trailing.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["d", "cd"]);
    }

    #[test]
    fn shingle_filter_joins_adjacent_tokens() {
        let tokens = ShingleFilter::new(2, 2).filter(vec![
            token("please", 0),
            token("divide", 1),
            token("this", 2),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(
            terms,
            ["please", "please divide", "divide", "divide this", "this"]
        );

        let tokens = ShingleFilter::new(2, 3)
            .with_separator("_")
            .with_output_unigrams(false)
            .filter(vec![token("a", 0), token("b", 1), token("c", 2)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["a_b", "a_b_c", "b_c"]);
    }

    #[test]
    fn shingle_position_length_matches_lucene() {
        // With unigrams (default) the shingle spans its full size.
        let with_unigrams = ShingleFilter::new(2, 3).with_separator("_").filter(vec![
            token("a", 0),
            token("b", 1),
            token("c", 2),
        ]);
        let length_of = |tokens: &[Token], term: &str| {
            tokens
                .iter()
                .find(|token| token.term == term)
                .expect("term present")
                .position_length
        };
        assert_eq!(length_of(&with_unigrams, "a_b"), 2);
        assert_eq!(length_of(&with_unigrams, "a_b_c"), 3);
        // Shingles are typed, matching Lucene.
        assert!(
            with_unigrams
                .iter()
                .filter(|token| token.term.contains('_') || token.term.contains(' '))
                .all(|token| token.token_type == "shingle")
        );

        // Without unigrams the graph starts at `min`, so the span shrinks.
        let without_unigrams = ShingleFilter::new(2, 3)
            .with_separator("_")
            .with_output_unigrams(false)
            .filter(vec![token("a", 0), token("b", 1), token("c", 2)]);
        assert_eq!(length_of(&without_unigrams, "a_b"), 1);
        assert_eq!(length_of(&without_unigrams, "a_b_c"), 2);
        assert_eq!(length_of(&without_unigrams, "b_c"), 1);
    }

    /// A token with a real span, for the offsets the filler rules produce.
    fn spanned(term: &str, position: i32, start: usize, end: usize) -> Token {
        Token {
            term: term.to_string(),
            position,
            start_offset: start,
            end_offset: end,
            ..Token::default()
        }
    }

    /// Renders `term\tposition\tstart\tend\tposition_length\ttype` per token, the
    /// shape the Java oracle prints (verified identical there).
    fn rows(tokens: &[Token]) -> Vec<String> {
        tokens
            .iter()
            .map(|token| {
                format!(
                    "{}\t{}\t{}\t{}\t{}\t{}",
                    token.term,
                    token.position,
                    token.start_offset,
                    token.end_offset,
                    token.position_length,
                    token.token_type
                )
            })
            .collect()
    }

    #[test]
    fn shingle_matches_lucene_on_a_dropped_word() {
        // "cat in dog" with "in" removed by a stop filter: one position is
        // skipped between the survivors, so a filler stands in for it.
        let tokens = ShingleFilter::new(2, 3)
            .filter(vec![spanned("cat", 0, 0, 3), spanned("dog", 2, 7, 10)]);
        assert_eq!(
            rows(&tokens),
            [
                "cat\t0\t0\t3\t1\tword",
                "cat _\t0\t0\t7\t2\tshingle",
                "cat _ dog\t0\t0\t10\t3\tshingle",
                "_ dog\t1\t7\t10\t2\tshingle",
                "dog\t2\t7\t10\t1\tword",
            ]
        );
    }

    #[test]
    fn shingle_trailing_filler_uses_the_final_offset() {
        // "cat sat the" with "the" removed: the trailing skip becomes a filler
        // placed at the analyzed text's end (11), not the last token's end.
        let filter = ShingleFilter::new(2, 4);
        let (tokens, end) = filter.filter_with_end(
            vec![spanned("cat", 0, 0, 3), spanned("sat", 1, 4, 7)],
            1,
            11,
        );
        assert_eq!(end, 1);
        assert_eq!(
            rows(&tokens),
            [
                "cat\t0\t0\t3\t1\tword",
                "cat sat\t0\t0\t7\t2\tshingle",
                "cat sat _\t0\t0\t11\t3\tshingle",
                "sat\t1\t4\t7\t1\tword",
                "sat _\t1\t4\t11\t2\tshingle",
            ]
        );
    }

    #[test]
    fn shingle_emits_a_lone_unigram_only_when_asked() {
        let tokens = ShingleFilter::new(2, 3)
            .with_output_unigrams(false)
            .filter(vec![token("a", 0)]);
        assert!(tokens.is_empty());

        let tokens = ShingleFilter::new(2, 3)
            .with_output_unigrams(false)
            .with_output_unigrams_if_no_shingles(true)
            .filter(vec![token("a", 0)]);
        assert_eq!(terms(&tokens), ["a"]);
        // The lone unigram is typed and sized like Lucene's.
        assert_eq!(tokens[0].position_length, 1);
        assert_eq!(tokens[0].token_type, "word");
    }

    #[test]
    fn shingle_without_unigrams_spans_shrink_from_the_minimum() {
        // "a b c d" with min 2 max 3: each shingle's position length is how many
        // smaller shingles it stands for, so a bigram is 1 and a trigram is 2.
        let tokens = ShingleFilter::new(2, 3)
            .with_output_unigrams(false)
            .filter(vec![
                token("a", 0),
                token("b", 1),
                token("c", 2),
                token("d", 3),
            ]);
        assert_eq!(
            rows(&tokens),
            [
                "a b\t0\t0\t0\t1\tshingle",
                "a b c\t0\t0\t0\t2\tshingle",
                "b c\t1\t0\t0\t1\tshingle",
                "b c d\t1\t0\t0\t2\tshingle",
                "c d\t2\t0\t0\t1\tshingle",
            ]
        );
    }

    #[test]
    fn shingle_respects_a_custom_separator_and_filler() {
        let tokens = ShingleFilter::new(2, 3)
            .with_separator("-")
            .with_filler("*")
            .filter(vec![
                token("a", 0),
                token("b", 1),
                token("c", 2),
                token("d", 3),
            ]);
        assert_eq!(
            terms(&tokens),
            ["a", "a-b", "a-b-c", "b", "b-c", "b-c-d", "c", "c-d", "d"]
        );

        let tokens = ShingleFilter::new(2, 3)
            .with_separator(" ")
            .with_filler("*")
            .filter(vec![token("a", 0), token("b", 2)]);
        assert_eq!(terms(&tokens), ["a", "a *", "a * b", "* b", "b"]);
    }

    #[test]
    fn shingle_emits_nothing_for_an_empty_stream() {
        assert!(ShingleFilter::new(2, 2).filter(Vec::new()).is_empty());
        // A trailing increment with no tokens still yields nothing: a lone
        // filler is an "only hole" shingle, which Lucene never emits.
        let filter = ShingleFilter::new(2, 2);
        let (tokens, _) = filter.filter_with_end(Vec::new(), 2, 5);
        assert!(tokens.is_empty());
    }

    #[test]
    fn shingle_rejects_sizes_below_two() {
        assert!(std::panic::catch_unwind(|| ShingleFilter::new(1, 2)).is_err());
        assert!(std::panic::catch_unwind(|| ShingleFilter::new(2, 1)).is_err());
        assert!(std::panic::catch_unwind(|| ShingleFilter::new(3, 2)).is_err());
        // The valid boundary is accepted.
        assert!(std::panic::catch_unwind(|| ShingleFilter::new(2, 2)).is_ok());
    }

    #[test]
    fn common_grams_bigram_sits_at_the_common_word() {
        let tokens =
            CommonGramsFilter::new(["the"]).filter(vec![token("the", 0), token("quick", 1)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        // The bigram comes between the two unigrams.
        assert_eq!(terms, ["the", "the_quick", "quick"]);
        let bigram = &tokens[1];
        assert_eq!(bigram.position, 0);
        assert_eq!(bigram.position_length, 2);
        assert_eq!(bigram.token_type, "gram");
    }

    #[test]
    fn synonym_filter_adds_alternatives_at_the_same_position() {
        let filter = SynonymFilter::new([("tv", vec!["television", "telly"])]);
        let tokens = filter.filter(vec![token("tv", 0), token("show", 1)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["tv", "television", "telly", "show"]);
        // The synonyms share the source token's position and offsets.
        assert_eq!(tokens[1].position, 0);
        assert_eq!(tokens[0].start_offset, tokens[1].start_offset);
    }

    #[test]
    fn porter_filter_stems_terms() {
        let tokens = PorterStemFilter::new().filter(vec![
            token("running", 0),
            token("caresses", 1),
            token("happy", 2),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["run", "caress", "happi"]);
    }

    #[test]
    fn length_filter_bounds_terms() {
        let tokens = LengthFilter::new(2, 3).filter(vec![
            token("a", 0),
            token("ab", 1),
            token("abc", 2),
            token("abcd", 3),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["ab", "abc"]);
    }

    #[test]
    fn reverse_filter_reverses_terms() {
        let tokens = ReverseStringFilter::new().filter(vec![token("lucene", 0)]);
        assert_eq!(tokens[0].term, "enecul");
    }

    #[test]
    fn trim_filter_trims_and_drops_empty() {
        let tokens =
            TrimFilter::new().filter(vec![token("  fox  ", 0), token("   ", 1), token("dog", 2)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox", "dog"]);
        assert_eq!(tokens[0].start_offset, 2);
    }

    #[test]
    fn elision_filter_strips_french_articles() {
        let filter = ElisionFilter::default();
        let tokens = filter.filter(vec![token("l'avion", 0), token("lune", 1)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["avion", "lune"]);

        // Lucene rewrites only the term: the offsets still cover the article.
        let tokens = filter.filter(vec![Token::new("l'avion".to_string(), 0, 10, 17)]);
        assert_eq!(tokens[0].term, "avion");
        assert_eq!((tokens[0].start_offset, tokens[0].end_offset), (10, 17));

        // The article comparison ignores case, `’` counts as an apostrophe, the
        // default set holds Lucene's French elisions only, and a term that is
        // nothing but an article plus an apostrophe becomes empty.
        let tokens = filter.filter(vec![
            token("L'École", 0),
            token("L\u{2019}école", 1),
            token("un'ami", 2),
            token("l'", 3),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["École", "école", "un'ami", ""]);
        assert!(filter.is_article("JUSQU"));
        assert!(filter.is_article("quoiqu"));
        assert!(!filter.is_article("un"));

        // Catalan, Italian and Irish use their own article sets.
        let catalan = ElisionFilter::new(["d", "l", "m", "n", "s", "t"]);
        assert!(catalan.is_article("l"));
        assert!(!catalan.is_article("qu"));
    }

    #[test]
    fn limit_filter_keeps_the_first_tokens() {
        let tokens =
            LimitTokenCountFilter::new(2).filter(vec![token("a", 0), token("b", 1), token("c", 2)]);
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[1].term, "b");
    }

    /// Runs a chain of `words` common words over `input`, returning the terms
    /// the indexing filter emits (`token.term` at each position).
    fn common_grams(words: &[&str], input: &[&str]) -> Vec<String> {
        CommonGramsFilter::new(words.iter().copied())
            .filter(
                input
                    .iter()
                    .enumerate()
                    .map(|(position, term)| token(term, position as i32))
                    .collect(),
            )
            .into_iter()
            .map(|token| token.term)
            .collect()
    }

    #[test]
    fn common_grams_filter_emits_bigrams_around_common_words() {
        let filter = CommonGramsFilter::new(["the", "of"]);
        // "s n n": the bigram sits between the two unigrams, at the common
        // word's position and spanning two positions.
        let tokens = filter.filter(vec![token("the", 0), token("quick", 1), token("fox", 2)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["the", "the_quick", "quick", "fox"]);
        assert_eq!(tokens[1].position, 0);
        assert_eq!(tokens[1].position_length, 2);
        assert_eq!(tokens[1].token_type, GRAM_TYPE);
        assert!(filter.is_common("the"));
        assert!(!filter.is_common("quick"));

        // Either side may be the common word, so a non-common word before a
        // common one still forms a bigram. Lucene's `"fox of the"`.
        assert_eq!(
            common_grams(&["the", "of"], &["fox", "of", "the"]),
            ["fox", "fox_of", "of", "of_the", "the"]
        );
        // "of the" starts with the common word, so only the trailing bigram.
        assert_eq!(
            common_grams(&["the", "of"], &["of", "the"]),
            ["of", "of_the", "the"]
        );
        // Nothing common: every unigram, no bigram.
        assert_eq!(
            common_grams(&["the"], &["quick", "brown"]),
            ["quick", "brown"]
        );
        // Three common words -> both facing bigrams.
        assert_eq!(
            common_grams(&["of", "the"], &["of", "the", "of"]),
            ["of", "of_the", "the", "the_of", "of"]
        );
    }

    /// Posts `input` through both common-grams filters, returning the query
    /// filter's terms. Lucene's `TestCommonGramsFilter` helper.
    fn common_grams_query(words: &[&str], input: &[&str]) -> Vec<String> {
        let grams = CommonGramsFilter::new(words.iter().copied()).filter(
            input
                .iter()
                .enumerate()
                .map(|(position, term)| token(term, position as i32))
                .collect(),
        );
        CommonGramsQueryFilter::new()
            .filter(grams)
            .into_iter()
            .map(|token| token.term)
            .collect()
    }

    #[test]
    fn common_grams_query_filter_keeps_one_token_per_position() {
        // s n n: the unigram inside the bigram goes, the rest stay.
        assert_eq!(
            common_grams_query(&["the"], &["the", "quick", "brown"]),
            ["the_quick", "quick", "brown"]
        );
        // n s n: the common word between the two bigrams goes, but Lucene
        // still drops the trailing unigram (its `previousType` is the bigram).
        assert_eq!(
            common_grams_query(&["the"], &["quick", "the", "brown"]),
            ["quick_the", "the_brown"]
        );
        // s n s: both surviving tokens are bigrams.
        assert_eq!(
            common_grams_query(&["the"], &["the", "quick", "the"]),
            ["the_quick", "quick_the"]
        );
        // s s n / n s s.
        assert_eq!(
            common_grams_query(&["of", "the"], &["of", "the", "fox"]),
            ["of_the", "the_fox"]
        );
        assert_eq!(
            common_grams_query(&["of", "the"], &["fox", "of", "the"]),
            ["fox_of", "of_the"]
        );
        // A word with no common neighbour is left alone.
        assert_eq!(
            common_grams_query(&["the"], &["quick", "brown"]),
            ["quick", "brown"]
        );
        // A lone token survives.
        assert_eq!(common_grams_query(&["the"], &["the"]), ["the"]);
    }

    #[test]
    fn upper_case_filter_uppercases_terms() {
        let tokens = UpperCaseFilter::new().filter(vec![token("fox", 0), token("dog", 1)]);
        assert_eq!(tokens[0].term, "FOX");
        assert_eq!(tokens[1].term, "DOG");
    }

    #[test]
    fn truncate_filter_shortens_long_terms() {
        let tokens = TruncateTokenFilter::new(3).filter(vec![token("lucene", 0), token("fox", 1)]);
        assert_eq!(tokens[0].term, "luc");
        assert_eq!(tokens[1].term, "fox");
    }

    #[test]
    fn keep_word_filter_drops_unlisted_terms() {
        let filter = KeepWordFilter::new(["fox", "dog"]);
        let tokens = filter.filter(vec![token("fox", 0), token("cat", 1), token("dog", 2)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox", "dog"]);
        assert!(filter.contains("fox"));
        assert!(!filter.contains("cat"));
    }

    #[test]
    fn hyphenated_words_filter_joins_split_words() {
        let tokens = HyphenatedWordsFilter::new().filter(vec![
            token("well-", 0),
            token("known", 1),
            token("term", 2),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["wellknown", "term"]);
    }

    #[test]
    fn pattern_replace_filter_rewrites_terms() {
        let filter = PatternReplaceFilter::new("[0-9]+", "#", true).unwrap();
        let tokens = filter.filter(vec![token("a1b22", 0), token("plain", 1)]);
        assert_eq!(tokens[0].term, "a#b#");
        assert_eq!(tokens[1].term, "plain");

        let first_only = PatternReplaceFilter::new("[0-9]+", "#", false).unwrap();
        let tokens = first_only.filter(vec![token("a1b22", 0)]);
        assert_eq!(tokens[0].term, "a#b22");
    }

    #[test]
    fn fingerprint_filter_sorts_dedupes_and_truncates() {
        let filter = FingerprintFilter::new(' ', 255);
        let tokens = filter.filter(vec![
            token("fox", 0),
            token("brown", 1),
            token("fox", 2),
            token("dog", 3),
        ]);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].term, "brown dog fox");
        assert_eq!(tokens[0].position, 0);

        // A tight budget truncates at a separator boundary.
        let tight = FingerprintFilter::new(' ', 10);
        let tokens = tight.filter(vec![token("brown", 0), token("dog", 1), token("fox", 2)]);
        assert_eq!(tokens[0].term, "brown dog");

        // No tokens, no fingerprint.
        assert!(FingerprintFilter::default().filter(Vec::new()).is_empty());
    }

    #[test]
    fn cjk_width_filter_normalizes_widths() {
        let filter = CJKWidthFilter::new();

        // Fullwidth ASCII becomes ASCII; the ideographic space is left alone
        // (Lucene's CJKWidthFilter does not touch U+3000).
        let tokens = filter.filter(vec![token("\u{FF21}\u{FF22}\u{3000}\u{FF23}", 0)]);
        assert_eq!(tokens[0].term, "AB\u{3000}C");

        // Standalone halfwidth katakana becomes fullwidth.
        let tokens = filter.filter(vec![token("\u{FF76}\u{FF77}", 0)]);
        assert_eq!(tokens[0].term, "\u{30AB}\u{30AD}");

        // Unrelated text passes through unchanged.
        let tokens = filter.filter(vec![token("hello", 0)]);
        assert_eq!(tokens[0].term, "hello");
    }

    #[test]
    fn cjk_width_filter_combines_voiced_marks() {
        let filter = CJKWidthFilter::new();

        // ｶﾞ -> ガ and ﾌﾟ -> プ.
        let tokens = filter.filter(vec![token("\u{FF76}\u{FF9E}", 0)]);
        assert_eq!(tokens[0].term, "\u{30AC}");
        let tokens = filter.filter(vec![token("\u{FF8C}\u{FF9F}", 0)]);
        assert_eq!(tokens[0].term, "\u{30D7}");

        // ヽ (U+30FD) + a voiced mark becomes ヾ (U+30FE), matching Lucene's table.
        let tokens = filter.filter(vec![token("\u{30FD}\u{FF9E}", 0)]);
        assert_eq!(tokens[0].term, "\u{30FE}");

        // A mark with nothing to combine with falls back to the standalone mark.
        let tokens = filter.filter(vec![token("\u{FF9E}", 0)]);
        assert_eq!(tokens[0].term, "\u{3099}");
        let tokens = filter.filter(vec![token("a\u{FF9F}", 0)]);
        assert_eq!(tokens[0].term, "a\u{309A}");
    }

    #[test]
    fn cjk_width_filter_preserves_offsets_when_term_shrinks() {
        let mut source = token("\u{FF76}\u{FF9E}", 2);
        source.start_offset = 10;
        source.end_offset = 12;
        let tokens = CJKWidthFilter::new().filter(vec![source]);
        // The term shrank from two chars to one, but the offsets still index the
        // original text.
        assert_eq!(tokens[0].term, "\u{30AC}");
        assert_eq!(tokens[0].position, 2);
        assert_eq!(tokens[0].start_offset, 10);
        assert_eq!(tokens[0].end_offset, 12);
    }

    #[test]
    fn classic_filter_strips_possessives_and_dots() {
        assert_eq!(ClassicFilter::rewrite("dog's"), "dog");
        assert_eq!(ClassicFilter::rewrite("U.S.A."), "USA");
        // Lucene only strips `'s` after at least one more character; a lone
        // trailing apostrophe on a longer term is kept, and the special
        // else-branch only fires for terms of length one or two.
        assert_eq!(ClassicFilter::rewrite("dogs'"), "dogs'");
        assert_eq!(ClassicFilter::rewrite("'s"), "'s");
        assert_eq!(ClassicFilter::rewrite("'"), "");

        let tokens = ClassicFilter::new().filter(vec![token("dog's", 0), token("U.S.A.", 1)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["dog", "USA"]);
    }

    #[test]
    fn apostrophe_filter_truncates_at_the_apostrophe() {
        assert_eq!(ApostropheFilter::rewrite("O'Brien"), "O");
        assert_eq!(ApostropheFilter::rewrite("d'artagnan"), "d");
        assert_eq!(ApostropheFilter::rewrite("plain"), "plain");

        let tokens = ApostropheFilter::new().filter(vec![token("O'Brien", 0)]);
        assert_eq!(tokens[0].term, "O");
    }

    #[test]
    fn decimal_digit_filter_maps_unicode_digits() {
        // Arabic-Indic and Devanagari digits fold to ASCII.
        assert_eq!(DecimalDigitFilter::rewrite("٣٤"), "34");
        assert_eq!(DecimalDigitFilter::rewrite("१२"), "12");
        assert_eq!(DecimalDigitFilter::rewrite("a5"), "a5");

        let tokens = DecimalDigitFilter::new().filter(vec![token("٣", 0)]);
        assert_eq!(tokens[0].term, "3");
    }

    #[test]
    fn unique_filter_drops_repeats() {
        let tokens = UniqueTokenFilter::new().filter(vec![
            token("a", 0),
            token("a", 0),
            token("b", 1),
            token("a", 2),
        ]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        // Only a run of the same term is collapsed; the later "a" survives.
        assert_eq!(terms, ["a", "b", "a"]);
    }

    #[test]
    fn unique_filter_can_require_the_same_position() {
        let repeated = vec![token("a", 0), token("a", 0), token("a", 3)];
        let terms = |filter: UniqueTokenFilter| -> Vec<String> {
            filter
                .filter(repeated.clone())
                .into_iter()
                .map(|token| token.term)
                .collect()
        };
        // By term alone the run collapses to one.
        assert_eq!(terms(UniqueTokenFilter::new()), vec!["a".to_string()]);
        // By position, the token at position 3 is kept.
        assert_eq!(
            terms(UniqueTokenFilter::new().on_same_position(true)),
            vec!["a".to_string(), "a".to_string()]
        );
    }

    #[test]
    fn keyword_repeat_filter_emits_keyword_then_plain() {
        let tokens = KeywordRepeatFilter::new().filter(vec![token("running", 0), token("fast", 1)]);
        assert_eq!(tokens.len(), 4);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["running", "running", "fast", "fast"]);
        // The first copy of each pair is a keyword, the second is plain, both at
        // the same position.
        assert!(tokens[0].keyword);
        assert!(!tokens[1].keyword);
        assert!(tokens[2].keyword);
        assert!(!tokens[3].keyword);
        assert_eq!(tokens[0].position, tokens[1].position);
    }

    #[test]
    fn keyword_marker_protects_terms_from_stemming() {
        let marked = SetKeywordMarkerFilter::new(["running"])
            .filter(vec![token("running", 0), token("dogs", 1)]);
        assert!(marked[0].keyword);
        assert!(!marked[1].keyword);

        let stemmed = PorterStemFilter::new().filter(marked);
        // The protected term is left alone; "dogs" is stemmed.
        assert_eq!(stemmed[0].term, "running");
        assert_eq!(stemmed[1].term, "dog");
    }

    #[test]
    fn pattern_keyword_marker_marks_matching_terms() {
        let filter = PatternKeywordMarkerFilter::new("[A-Z]+").unwrap();
        let marked = filter.filter(vec![token("NASA", 0), token("nasa", 1)]);
        assert!(marked[0].keyword);
        assert!(!marked[1].keyword);
    }

    #[test]
    fn keyword_repeat_then_stem_keeps_both_forms() {
        // The documented pattern: repeat, then stem, then deduplicate. The
        // keyword copy survives unstemmed and the plain copy is stemmed.
        let repeated = KeywordRepeatFilter::new().filter(vec![token("running", 0)]);
        let stemmed = PorterStemFilter::new().filter(repeated);
        let terms: Vec<&str> = stemmed.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["running", "run"]);

        let unique = UniqueTokenFilter::new()
            .on_same_position(true)
            .filter(stemmed);
        let terms: Vec<&str> = unique.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["running", "run"]);
    }

    #[test]
    fn type_token_filter_keeps_or_removes_by_type() {
        let mut word = token("fox", 0);
        word.token_type = "word".to_string();
        let mut number = token("42", 1);
        number.token_type = "num".to_string();
        let source = vec![word, number];

        let kept = TypeTokenFilter::keep(["word"]).filter(source.clone());
        let terms: Vec<&str> = kept.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["fox"]);

        let removed = TypeTokenFilter::remove(["word"]).filter(source);
        let terms: Vec<&str> = removed.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["42"]);
    }

    fn filtered(filter: &dyn TokenFilter, term: &str) -> String {
        filter.filter(vec![token(term, 0)]).remove(0).term
    }

    #[test]
    fn english_possessive_filter_strips_trailing_s() {
        let filter = EnglishPossessiveFilter::new();
        assert_eq!(filtered(&filter, "dog's"), "dog");
        assert_eq!(filtered(&filter, "dog'S"), "dog");
        assert_eq!(filtered(&filter, "dog’s"), "dog");
        assert_eq!(filtered(&filter, "dog＇s"), "dog");
        // A bare apostrophe, or one not before an s, is preserved.
        assert_eq!(filtered(&filter, "dogs'"), "dogs'");
        assert_eq!(filtered(&filter, "s"), "s");
        assert_eq!(filtered(&filter, "\u{2019}s"), "");
    }

    #[test]
    fn german_normalization_filter_folds_umlauts() {
        let filter = GermanNormalizationFilter::new();
        assert_eq!(filtered(&filter, "über"), "uber");
        assert_eq!(filtered(&filter, "grüße"), "grusse");
        // ae, oe and ue collapse unless the u follows a vowel or q.
        assert_eq!(filtered(&filter, "ae"), "a");
        assert_eq!(filtered(&filter, "oe"), "o");
        assert_eq!(filtered(&filter, "ue"), "u");
        assert_eq!(filtered(&filter, "que"), "que");
        assert_eq!(filtered(&filter, "aue"), "aue");
        assert_eq!(filtered(&filter, "straße"), "strasse");
    }

    #[test]
    fn scandinavian_folding_filter_folds_and_reduces() {
        let filter = ScandinavianFoldingFilter::new();
        assert_eq!(filtered(&filter, "räksmörgås"), "raksmorgas");
        assert_eq!(filtered(&filter, "blåbærsyltetøj"), "blabarsyltetoj");
        assert_eq!(filtered(&filter, "ÅÄÖ"), "AAO");
        // Doubled spellings collapse to the first vowel.
        assert_eq!(filtered(&filter, "aa"), "a");
        assert_eq!(filtered(&filter, "ae"), "a");
        assert_eq!(filtered(&filter, "ao"), "a");
        assert_eq!(filtered(&filter, "oe"), "o");
        assert_eq!(filtered(&filter, "oo"), "o");
        assert_eq!(filtered(&filter, "AA"), "A");
        // Unrelated text is untouched.
        assert_eq!(filtered(&filter, "raksmorgas"), "raksmorgas");
    }

    #[test]
    fn scandinavian_normalization_filter_keeps_distinctions() {
        let filter = ScandinavianNormalizationFilter::new();
        // Umlauts become the interchangeable ash / o-slash.
        assert_eq!(filtered(&filter, "ä"), "æ");
        assert_eq!(filtered(&filter, "ö"), "ø");
        assert_eq!(filtered(&filter, "Ä"), "Æ");
        assert_eq!(filtered(&filter, "Ö"), "Ø");
        // Keyboard spellings fold to the ring, ash or o-slash.
        assert_eq!(filtered(&filter, "aa"), "å");
        assert_eq!(filtered(&filter, "AA"), "Å");
        assert_eq!(filtered(&filter, "ao"), "å");
        assert_eq!(filtered(&filter, "AO"), "Å");
        assert_eq!(filtered(&filter, "ae"), "æ");
        assert_eq!(filtered(&filter, "AE"), "Æ");
        assert_eq!(filtered(&filter, "oe"), "ø");
        assert_eq!(filtered(&filter, "oo"), "ø");
        assert_eq!(filtered(&filter, "OO"), "Ø");
        // Already-normalized text is untouched.
        assert_eq!(filtered(&filter, "blåbærsyltetøj"), "blåbærsyltetøj");
        assert_eq!(filtered(&filter, "a"), "a");
    }

    #[test]
    fn greek_lowercase_filter_folds_accents_and_final_sigma() {
        let filter = GreekLowerCaseFilter::new();
        assert_eq!(filtered(&filter, "ΑΒΓ"), "αβγ");
        assert_eq!(filtered(&filter, "άέήίύόώ"), "αεηιυοω");
        assert_eq!(filtered(&filter, "ϊϋΐΰ"), "ιυιυ");
        assert_eq!(filtered(&filter, "ς"), "σ");
        // Non-Greek text is only lowercased.
        assert_eq!(filtered(&filter, "ABC"), "abc");
    }

    #[test]
    fn irish_lowercase_filter_marks_eclipsis() {
        let filter = IrishLowerCaseFilter::new();
        assert_eq!(filtered(&filter, "nAthair"), "n-athair");
        assert_eq!(filtered(&filter, "tÉ"), "t-é");
        // A consonant after n/t is not an eclipsis, so no hyphen is inserted.
        assert_eq!(filtered(&filter, "na"), "na");
        assert_eq!(filtered(&filter, "nÁr"), "n-ár");
        assert_eq!(filtered(&filter, "CAT"), "cat");
    }

    #[test]
    fn snowball_filter_stems_and_respects_keywords() {
        let filter = SnowballFilter::new();
        assert_eq!(filtered(&filter, "running"), "run");
        assert_eq!(filtered(&filter, "hopefulness"), "hope");

        // A keyword-marked token is left alone.
        let mut protected = token("running", 0);
        protected.keyword = true;
        let stemmed = filter.filter(vec![protected]);
        assert_eq!(stemmed[0].term, "running");
    }

    #[test]
    fn capitalization_filter_applies_title_case() {
        let filter = CapitalizationFilter::new();
        assert_eq!(filtered(&filter, "BEATLES"), "Beatles");
        assert_eq!(filtered(&filter, "welcome"), "Welcome");
        // Only the first word of a multi-word token is capitalized.
        assert_eq!(filtered(&filter, "welcome to lucene"), "Welcome to lucene");
        // A period also separates words.
        assert_eq!(filtered(&filter, "foo.bar"), "Foo.bar");

        // Words shorter than `min_word_length` keep their case.
        let min_three = CapitalizationFilter::new().min_word_length(3);
        assert_eq!(filtered(&min_three, "or"), "or");
        assert_eq!(filtered(&min_three, "and"), "And");

        // A kept word is left alone, but its first letter is still forced.
        let keep = CapitalizationFilter::new().keep(["beatles"]);
        assert_eq!(filtered(&keep, "beatles"), "Beatles");
        let no_force = CapitalizationFilter::new()
            .keep(["beatles"])
            .force_first_letter(false);
        assert_eq!(filtered(&no_force, "beatles"), "beatles");

        // A matching prefix suppresses capitalization.
        let prefix = CapitalizationFilter::new().ok_prefix(["mc"]);
        assert_eq!(filtered(&prefix, "mcdonald"), "mcdonald");

        // Too many words restores the token unchanged.
        let limited = CapitalizationFilter::new().max_word_count(2);
        assert_eq!(filtered(&limited, "one two three"), "one two three");

        // A token at least `max_token_length` characters long is skipped.
        let short_tokens = CapitalizationFilter::new().max_token_length(5);
        assert_eq!(filtered(&short_tokens, "welcome"), "welcome");
    }

    #[test]
    fn limit_token_position_filter_cuts_at_the_limit() {
        let tokens = vec![token("a", 0), token("b", 1), token("c", 2), token("d", 3)];
        let kept = LimitTokenPositionFilter::new(2).filter(tokens);
        let terms: Vec<&str> = kept.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["a", "b"]);

        // Tokens sharing a position (synonyms) are counted together.
        let synonyms = vec![token("a", 0), token("a2", 0), token("b", 1)];
        let kept = LimitTokenPositionFilter::new(1).filter(synonyms);
        let terms: Vec<&str> = kept.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["a", "a2"]);
    }

    #[test]
    #[should_panic(expected = "maxTokenPosition must be greater than zero")]
    fn limit_token_position_filter_rejects_zero() {
        let _ = LimitTokenPositionFilter::new(0);
    }

    #[test]
    fn delimited_payload_filter_splits_term_and_payload() {
        let out = DelimitedPayloadTokenFilter::new(PayloadEncoder::Identity)
            .filter(vec![token("foo|bar", 0), token("plain", 1)]);
        assert_eq!(out[0].term, "foo");
        assert_eq!(
            out[0].payload.as_ref().map(BytesRef::as_slice),
            Some(&b"bar"[..])
        );
        assert_eq!(out[1].term, "plain");
        assert_eq!(out[1].payload, None);

        let out = DelimitedPayloadTokenFilter::new(PayloadEncoder::Float)
            .filter(vec![token("the|0.5", 0)]);
        assert_eq!(out[0].term, "the");
        assert_eq!(
            out[0].payload.as_ref().map(BytesRef::as_slice),
            Some(&0.5f32.to_be_bytes()[..])
        );

        let out = DelimitedPayloadTokenFilter::with_delimiter('^', PayloadEncoder::Integer)
            .filter(vec![token("x^7", 0)]);
        assert_eq!(out[0].term, "x");
        assert_eq!(
            out[0].payload.as_ref().map(BytesRef::as_slice),
            Some(&7i32.to_be_bytes()[..])
        );
    }

    #[test]
    fn stemmer_override_filter_replaces_and_keywords() {
        let mut builder = StemmerOverrideFilterBuilder::new();
        assert!(builder.add("running", "run-custom"));
        assert!(!builder.add("running", "ignored"));
        assert!(builder.add("ran", "run"));
        let filter = StemmerOverrideFilter::new(builder.build());

        let out = filter.filter(vec![
            token("running", 0),
            token("walking", 1),
            token("ran", 2),
        ]);
        assert_eq!(out[0].term, "run-custom");
        assert!(out[0].keyword);
        assert_eq!(out[1].term, "walking");
        assert!(!out[1].keyword);
        assert_eq!(out[2].term, "run");
        assert!(out[2].keyword);

        // A token already marked as a keyword is not consulted.
        let mut protected = token("running", 0);
        protected.keyword = true;
        let out = filter.filter(vec![protected]);
        assert_eq!(out[0].term, "running");
        assert!(out[0].keyword);

        // An empty dictionary leaves every token untouched.
        let empty = StemmerOverrideFilter::new(StemmerOverrideFilterBuilder::new().build());
        let out = empty.filter(vec![token("running", 0)]);
        assert_eq!(out[0].term, "running");
        assert!(!out[0].keyword);
    }

    #[test]
    fn stemmer_override_filter_ignores_case() {
        let mut builder = StemmerOverrideFilterBuilder::with_ignore_case(true);
        assert!(builder.add("Running", "run"));
        let map = builder.build();
        assert!(map.ignores_case());
        assert_eq!(map.get("running"), Some("run"));
        assert_eq!(map.get("RUNNING"), Some("run"));

        let out = StemmerOverrideFilter::new(map).filter(vec![token("Running", 0)]);
        assert_eq!(out[0].term, "run");
        assert!(out[0].keyword);
    }

    #[test]
    fn stemmer_override_then_snowball_keeps_the_override() {
        let mut builder = StemmerOverrideFilterBuilder::new();
        builder.add("running", "custom");
        let overridden =
            StemmerOverrideFilter::new(builder.build()).filter(vec![token("running", 0)]);
        let stemmed = SnowballFilter::new().filter(overridden);
        assert_eq!(stemmed[0].term, "custom");
    }

    #[test]
    fn payload_helpers_round_trip_big_endian() {
        let bytes = encode_float_payload(0.5);
        assert_eq!(bytes, 0.5f32.to_be_bytes());
        assert_eq!(decode_float_payload(&bytes), 0.5);

        let bytes = encode_int_payload(-7);
        assert_eq!(bytes, (-7i32).to_be_bytes());
        assert_eq!(decode_int_payload(&bytes), -7);

        // The payload is exactly four bytes.
        assert_eq!(encode_float_payload(1.0).len(), 4);
        assert_eq!(encode_int_payload(1).len(), 4);
    }

    #[test]
    fn type_as_payload_filter_copies_the_type() {
        let mut typed = token("foo", 0);
        typed.token_type = "word".to_string();
        let mut blank = token("bar", 1);
        blank.token_type = String::new();
        let out = TypeAsPayloadTokenFilter::new().filter(vec![typed, blank]);
        assert_eq!(
            out[0].payload.as_ref().map(BytesRef::as_slice),
            Some(&b"word"[..])
        );
        // A token with an empty type keeps its (absent) payload.
        assert_eq!(out[1].payload, None);
    }

    #[test]
    fn numeric_payload_filter_matches_the_type() {
        let mut number = token("3.5", 0);
        number.token_type = "<NUM>".to_string();
        let mut word = token("cat", 1);
        word.token_type = "<ALPHANUM>".to_string();

        let filter = NumericPayloadTokenFilter::new(1.5, "<NUM>");
        let out = filter.filter(vec![number, word]);
        assert_eq!(
            out[0].payload.as_ref().map(BytesRef::as_slice),
            Some(&1.5f32.to_be_bytes()[..])
        );
        assert_eq!(out[1].payload, None);
    }

    #[test]
    #[should_panic(expected = "typeMatch must not be null")]
    fn numeric_payload_filter_rejects_empty_type() {
        let _ = NumericPayloadTokenFilter::new(1.0, "");
    }

    #[test]
    fn token_offset_payload_filter_writes_both_offsets() {
        let mut first = token("foo", 0);
        first.start_offset = 3;
        first.end_offset = 6;
        let out = TokenOffsetPayloadTokenFilter::new().filter(vec![first]);
        let payload = out[0].payload.as_ref().expect("payload").as_slice();
        assert_eq!(payload.len(), 8);
        assert_eq!(decode_int_payload(payload), 3);
        assert_eq!(decode_int_payload(&payload[4..]), 6);
    }

    #[test]
    fn codepoint_count_filter_counts_code_points_not_bytes() {
        // "aé" is 3 bytes but 2 code points; "héllo" is 6 bytes but 5.
        let filter = CodepointCountFilter::new(2, 3);
        let out = filter.filter(vec![
            token("a", 0),
            token("aé", 1),
            token("abc", 2),
            token("abcd", 3),
            token("aéo", 4),
        ]);
        let terms: Vec<&str> = out.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["aé", "abc", "aéo"]);
    }

    #[test]
    #[should_panic(expected = "maximum length must not be less than minimum length")]
    fn codepoint_count_filter_rejects_inverted_range() {
        let _ = CodepointCountFilter::new(5, 2);
    }

    #[test]
    fn limit_token_offset_filter_stops_past_the_limit() {
        let mut a = token("a", 0);
        a.start_offset = 0;
        let mut b = token("b", 1);
        b.start_offset = 5;
        let mut c = token("c", 2);
        c.start_offset = 11;
        let mut d = token("d", 3);
        d.start_offset = 12;
        let out = LimitTokenOffsetFilter::new(10).filter(vec![a, b, c, d]);
        let terms: Vec<&str> = out.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["a", "b"]);
    }

    #[test]
    #[should_panic(expected = "maxStartOffset must be >= zero")]
    fn limit_token_offset_filter_rejects_negative() {
        let _ = LimitTokenOffsetFilter::new(-1);
    }

    #[test]
    fn remove_duplicates_filter_drops_same_position_repeats() {
        let out = RemoveDuplicatesTokenFilter::new().filter(vec![
            token("a", 0),
            token("a", 0),
            token("b", 0),
            token("b", 1),
            token("b", 1),
            token("c", 2),
        ]);
        let terms: Vec<&str> = out.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["a", "b", "b", "c"]);
    }

    #[test]
    fn type_as_synonym_filter_emits_the_type_at_the_same_position() {
        let mut number = token("3", 0);
        number.token_type = "num".to_string();
        number.end_offset = 2;
        let out = TypeAsSynonymFilter::new().filter(vec![number, token("word", 1)]);
        let terms: Vec<&str> = out.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["num", "3", "word", "word"]);
        // The synonym shares the original token's position and offsets, and
        // precedes it.
        assert_eq!(out[0].position, 0);
        assert_eq!(out[1].position, 0);
        assert_eq!(out[0].end_offset, 2);
        assert_eq!(out[0].token_type, "num");
    }

    #[test]
    fn type_as_synonym_filter_supports_prefix_and_ignore() {
        let mut number = token("3", 0);
        number.token_type = "num".to_string();
        let filter = TypeAsSynonymFilter::with_prefix("$").ignore(["word"]);
        let out = filter.filter(vec![number, token("word", 1)]);
        let terms: Vec<&str> = out.iter().map(|token| token.term.as_str()).collect();
        // The ignored "word" type emits no synonym; "num" does.
        assert_eq!(terms, ["$num", "3", "word"]);
    }

    /// A token stream helper that lays out terms at consecutive positions.
    fn stream(terms: &[&str]) -> Vec<Token> {
        terms
            .iter()
            .enumerate()
            .map(|(position, term)| token(term, position as i32))
            .collect()
    }

    #[test]
    fn concatenate_graph_joins_sequential_tokens() {
        let filter = ConcatenateGraphFilter::new();
        assert_eq!(filter.separator(), Some(SEP_LABEL));
        assert!(filter.preserve_position_increments());
        assert_eq!(filter.max_graph_expansions(), DEFAULT_MAX_GRAPH_EXPANSIONS);

        let out = filter.filter(stream(&["mykeyword", "another", "keyword"]));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].term, "mykeyword\u{1f}another\u{1f}keyword");
        // A lone token is emitted unchanged.
        assert_eq!(filter.filter(stream(&["mykeyword"]))[0].term, "mykeyword");
        // Nothing in, nothing out.
        assert!(filter.filter(Vec::new()).is_empty());
    }

    #[test]
    fn concatenate_graph_without_a_separator_glues_terms() {
        let filter = ConcatenateGraphFilter::with_options(None, false, 100);
        assert_eq!(filter.separator(), None);
        let out = filter.filter(stream(&["mykeyword", "another", "keyword"]));
        assert_eq!(out[0].term, "mykeywordanotherkeyword");
    }

    #[test]
    fn concatenate_graph_branches_on_synonyms() {
        // Two tokens stacked at position 0 produce two paths, stacked in the
        // output too (all at position 0).
        let filter = ConcatenateGraphFilter::new();
        let out = filter.filter(vec![token("mykeyword", 0), token("mysynonym", 0)]);
        assert_eq!(terms(&out), ["mykeyword", "mysynonym"]);
        assert!(out.iter().all(|token| token.position == 0));

        // With a trailing token every branch is extended.
        let branched = filter.filter(vec![
            token("mykeyword", 0),
            token("mysynonym", 0),
            token("another", 1),
            token("keyword", 2),
        ]);
        assert_eq!(
            terms(&branched),
            [
                "mykeyword\u{1f}another\u{1f}keyword",
                "mysynonym\u{1f}another\u{1f}keyword"
            ]
        );
    }

    #[test]
    fn concatenate_graph_preserves_or_skips_position_gaps() {
        // A stop word left a gap at positions 0 and 2.
        let mut mykeyword = token("mykeyword", 1);
        mykeyword.end_offset = 12;
        let mut keyword = token("keyword", 3);
        keyword.end_offset = 20;
        let tokens = vec![mykeyword, keyword];

        // Preserved: the gaps become empty steps, giving a leading and a doubled
        // separator, exactly Lucene's `testWithStopword`.
        let preserved = ConcatenateGraphFilter::with_options(Some(SEP_LABEL), true, 10);
        let out = preserved.filter(tokens.clone());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].term, "\u{1f}mykeyword\u{1f}\u{1f}keyword");
        assert_eq!(out[0].start_offset, 0);
        assert_eq!(out[0].end_offset, 20);

        // Skipped: the surrounding tokens are treated as adjacent.
        let skipped = ConcatenateGraphFilter::with_options(Some(SEP_LABEL), false, 10);
        assert_eq!(skipped.filter(tokens)[0].term, "mykeyword\u{1f}keyword");
    }

    #[test]
    fn concatenate_graph_honours_a_custom_separator() {
        // "B C F H" at positions 1, 2, 5, 7 with every gap preserved, Lucene's
        // `testSeparatorWithStopWordsAndPreservePositionIncrements`.
        let tokens = vec![token("B", 1), token("C", 2), token("F", 5), token("H", 7)];
        let preserved = ConcatenateGraphFilter::with_options(Some('-'), true, 100);
        assert_eq!(preserved.filter(tokens.clone())[0].term, "-B-C---F--H");

        let skipped = ConcatenateGraphFilter::with_options(Some('-'), false, 100);
        assert_eq!(skipped.filter(tokens)[0].term, "B-C-F-H");
    }

    #[test]
    fn concatenate_graph_escapes_the_separator_inside_a_term() {
        // A term holding the separator label doubles it, so the joined output
        // stays parseable.
        let filter = ConcatenateGraphFilter::new();
        let out = filter.filter(vec![token("a\u{1f}b", 0), token("c", 1)]);
        assert_eq!(out[0].term, "a\u{1f}\u{1f}b\u{1f}c");

        // Without a separator nothing is escaped.
        let plain = ConcatenateGraphFilter::with_options(None, false, 100);
        assert_eq!(plain.filter(vec![token("a\u{1f}b", 0)])[0].term, "a\u{1f}b");
    }

    #[test]
    fn concatenate_graph_advances_by_position_length() {
        // A token spanning two positions skips the slot beneath it.
        let mut spanning = token("ab", 0);
        spanning.position_length = 2;
        let out = ConcatenateGraphFilter::new().filter(vec![spanning, token("c", 2)]);
        assert_eq!(out[0].term, "ab\u{1f}c");
    }

    #[test]
    fn concatenate_graph_enumerates_every_path_and_stops_at_the_limit() {
        // Eight positions, each with an original and a synonym: 2^8 paths.
        let mut tokens = Vec::new();
        for position in 0..8 {
            let mut original = token(&format!("{}", position + 1), position);
            original.end_offset = position as usize + 1;
            tokens.push(original);
            tokens.push(token(&format!("{}", 1000 + position + 1), position));
        }

        let all = ConcatenateGraphFilter::new().filter(tokens.clone());
        assert_eq!(all.len(), 256);
        // The paths are distinct, so no determinization dedup collapses them.
        assert!(all.iter().all(|token| !token.term.is_empty()));

        // A two-path budget stops the walk early.
        let clamped = ConcatenateGraphFilter::with_options(Some(SEP_LABEL), true, 2).filter(tokens);
        assert_eq!(clamped.len(), 2);
    }

    #[test]
    fn concatenate_graph_deduplicates_identical_paths() {
        // Two tokens with the same term at the same position fold into one path,
        // as determinizing the graph would.
        let out = ConcatenateGraphFilter::new().filter(vec![
            token("same", 0),
            token("same", 0),
            token("next", 1),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].term, "same\u{1f}next");

        // Cloning keeps the configuration.
        let filter = ConcatenateGraphFilter::with_options(Some('-'), false, 5);
        let clone = filter.clone_box();
        assert_eq!(clone.filter(stream(&["a", "b"]))[0].term, "a-b");
    }
}
