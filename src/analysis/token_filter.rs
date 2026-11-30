//! Token filters: post-processing steps over a token stream.
//!
//! Lucene chains a tokenizer and several `TokenFilter`s into an analyzer. This
//! port keeps tokens in a `Vec`, so a [`TokenFilter`] is a function over that
//! vector. Filters that drop tokens (like [`StopFilter`]) leave position gaps
//! intact so phrase queries still see the original spacing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::error::Result;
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

    /// The standard English stop word set, matching Lucene's `StopAnalyzer`.
    pub fn english() -> Self {
        const ENGLISH: [&str; 33] = [
            "a", "an", "and", "are", "as", "at", "be", "but", "by", "for", "if", "in", "into",
            "is", "it", "no", "not", "of", "on", "or", "such", "that", "the", "their", "then",
            "there", "these", "they", "this", "to", "was", "will", "with",
        ];
        StopFilter::new(ENGLISH)
    }

    /// Whether `word` is a stop word.
    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(word)
    }
}

impl TokenFilter for StopFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .filter(|token| !self.words.contains(&token.term))
            .collect()
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

/// Stems every token's term with the Porter algorithm.
///
/// Lucene's `PorterStemFilter`; expects lowercased English tokens.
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
            token.term = super::porter_stemmer::stem(&token.term);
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
                });
            }
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Joins adjacent tokens into word n-grams ("shingles").
#[derive(Clone, Debug)]
pub struct ShingleFilter {
    min: usize,
    max: usize,
    separator: String,
    output_unigrams: bool,
}

impl ShingleFilter {
    /// Creates a filter combining `[min, max]` adjacent tokens, joined by a space.
    pub fn new(min: usize, max: usize) -> Self {
        ShingleFilter {
            min,
            max,
            separator: " ".to_string(),
            output_unigrams: true,
        }
    }

    /// Sets the string inserted between shingled terms.
    pub fn with_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = separator.into();
        self
    }

    /// Sets whether the original single tokens are also emitted.
    pub fn with_output_unigrams(mut self, output_unigrams: bool) -> Self {
        self.output_unigrams = output_unigrams;
        self
    }
}

impl TokenFilter for ShingleFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        let mut result = Vec::new();
        for start in 0..tokens.len() {
            if self.output_unigrams {
                result.push(tokens[start].clone());
            }
            for size in self.min..=self.max {
                let end = start + size;
                if end > tokens.len() {
                    break;
                }
                let term = tokens[start..end]
                    .iter()
                    .map(|token| token.term.as_str())
                    .collect::<Vec<_>>()
                    .join(&self.separator);
                result.push(Token {
                    term,
                    position: tokens[start].position,
                    start_offset: tokens[start].start_offset,
                    end_offset: tokens[end - 1].end_offset,
                });
            }
        }
        result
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
/// article set. The default set is Lucene's French one.
#[derive(Clone, Debug)]
pub struct ElisionFilter {
    articles: BTreeSet<String>,
    delimiter: char,
}

impl Default for ElisionFilter {
    fn default() -> Self {
        ElisionFilter::new(["l", "d", "j", "qu", "n", "m", "t", "s", "c"])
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
            articles: articles.into_iter().map(Into::into).collect(),
            delimiter: '\'',
        }
    }

    /// Sets the character that separates the article from the word.
    pub fn with_delimiter(mut self, delimiter: char) -> Self {
        self.delimiter = delimiter;
        self
    }
}

impl TokenFilter for ElisionFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        tokens
            .into_iter()
            .map(|token| {
                let Some((prefix, rest)) = token.term.split_once(self.delimiter) else {
                    return token;
                };
                if !self.articles.contains(prefix) || rest.is_empty() {
                    return token;
                }
                let removed = prefix.len() + self.delimiter.len_utf8();
                Token {
                    term: rest.to_string(),
                    position: token.position,
                    start_offset: token.start_offset + removed,
                    end_offset: token.end_offset,
                }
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

/// Emits bigrams around common words, keeping the original tokens.
///
/// Lucene's `CommonGramsFilter`. A bigram `"common next"` is produced whenever
/// the token before it is a common word. The bigram shares the second word's
/// position, and offsets span both words.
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
        for (index, token) in tokens.iter().enumerate() {
            if self.output_unigrams {
                result.push(token.clone());
            }
            if index == 0 {
                continue;
            }
            let previous = &tokens[index - 1];
            if self.words.contains(&previous.term) {
                result.push(Token {
                    term: format!("{} {}", previous.term, token.term),
                    position: token.position,
                    start_offset: previous.start_offset,
                    end_offset: token.end_offset,
                });
            }
        }
        result
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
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
        }]
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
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
        }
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
        assert_eq!(tokens[0].start_offset, 2);
    }

    #[test]
    fn limit_filter_keeps_the_first_tokens() {
        let tokens =
            LimitTokenCountFilter::new(2).filter(vec![token("a", 0), token("b", 1), token("c", 2)]);
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[1].term, "b");
    }

    #[test]
    fn common_grams_filter_emits_bigrams_around_common_words() {
        let filter = CommonGramsFilter::new(["the", "and"]);
        let tokens = filter.filter(vec![token("the", 0), token("quick", 1), token("fox", 2)]);
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        assert_eq!(terms, ["the", "quick", "the quick", "fox"]);
        // The bigram shares the second word's position.
        assert_eq!(tokens[2].position, 1);
        assert!(filter.is_common("the"));
        assert!(!filter.is_common("quick"));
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
}
