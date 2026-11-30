//! A text query parser, roughly Lucene's `QueryParser`.
//!
//! [`QueryParser`] turns a human query string into a [`Query`] tree, analyzing
//! bare terms and phrases with a [`StandardAnalyzer`] so they match the terms
//! the indexer wrote. The supported syntax is a practical subset of Lucene's:
//!
//! * `term` and `field:term` — analyzed single terms
//! * `"a phrase"` and `field:"a phrase"` — positional phrase queries
//! * `pre*`, `*mid*`, `t?rm` — prefix and wildcard queries
//! * `term~` and `term~2` — fuzzy queries (default edit distance 2)
//! * `/a.*z/` and `field:/a.*z/` — regular expression queries
//! * `term^2` and `"a phrase"^2` — boosts
//! * `[a TO z]`, `{a TO z]` — term range queries
//! * `+term` (must), `-term` (must not), `NOT term`
//! * `AND`, `OR` and parentheses for grouping
//!
//! The default operator is `OR`, matching Lucene's default.

use std::fmt;

use crate::analysis::{Analyzer, StandardAnalyzer};
use crate::error::{Error, Result};

use super::{
    BooleanQuery, BoostQuery, FuzzyQuery, MatchAllDocsQuery, MatchNoDocsQuery, Occur, PhraseQuery,
    PrefixQuery, Query, RegexpQuery, TermQuery, TermRangeQuery, WildcardQuery,
};

/// Parses query strings into [`Query`] trees.
pub struct QueryParser {
    analyzer: Box<dyn Analyzer>,
}

impl fmt::Debug for QueryParser {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("QueryParser")
            .field("analyzer", &self.analyzer)
            .finish()
    }
}

impl Clone for QueryParser {
    fn clone(&self) -> Self {
        QueryParser {
            analyzer: self.analyzer.clone(),
        }
    }
}

impl Default for QueryParser {
    fn default() -> Self {
        QueryParser::new()
    }
}

impl QueryParser {
    /// Creates a parser using the default [`StandardAnalyzer`].
    pub fn new() -> Self {
        QueryParser::with_analyzer(Box::new(StandardAnalyzer::new()))
    }

    /// Creates a parser that analyzes terms with `analyzer`.
    pub fn with_analyzer(analyzer: Box<dyn Analyzer>) -> Self {
        QueryParser { analyzer }
    }

    /// Parses `input` against `default_field` for terms without a `field:`
    /// prefix.
    pub fn parse_with_field(&self, default_field: &str, input: &str) -> Result<Box<dyn Query>> {
        let lexemes = lex(input)?;
        let mut parser = Parser {
            lexemes,
            pos: 0,
            field: default_field.to_string(),
            analyzer: self.analyzer.clone(),
        };
        let clauses = parser.parse_or()?;
        if parser.pos != parser.lexemes.len() {
            return Err(Error::illegal_argument("unexpected ')' in query"));
        }
        Ok(combine(clauses))
    }

    /// Parses `input` against the default field `body`.
    pub fn parse(&self, input: &str) -> Result<Box<dyn Query>> {
        self.parse_with_field("body", input)
    }

    /// Analyzes `text` of `field` into the terms an index would contain.
    pub fn analyze(&self, field: &str, text: &str) -> Vec<String> {
        self.analyzer.terms(field, text)
    }
}

/// One lexical unit of a query string.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Lexeme {
    /// A bare word, possibly carrying a `field:` prefix.
    Word(String),
    /// The contents of a `"double quoted"` phrase, with any `~slop`.
    Phrase {
        /// The raw phrase text, to be analyzed.
        text: String,
        /// The phrase slop (0 for exact adjacency).
        slop: usize,
    },
    /// A `[lower TO upper]` range with bound inclusivity.
    Range {
        lower: String,
        upper: String,
        include_lower: bool,
        include_upper: bool,
    },
    /// The body of a `/regular expression/`.
    Regex(String),
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `+`, a must modifier.
    Plus,
    /// `-`, a must-not modifier.
    Minus,
    /// The `AND` operator.
    And,
    /// The `OR` operator.
    Or,
    /// The `NOT` operator.
    Not,
}

/// Splits `input` into [`Lexeme`]s, respecting quotes, ranges and parentheses.
fn lex(input: &str) -> Result<Vec<Lexeme>> {
    let chars: Vec<char> = input.chars().collect();
    let mut lexemes = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }

        let at_start = i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(';
        match c {
            '(' => {
                lexemes.push(Lexeme::LParen);
                i += 1;
            }
            ')' => {
                lexemes.push(Lexeme::RParen);
                i += 1;
            }
            '+' if at_start => {
                lexemes.push(Lexeme::Plus);
                i += 1;
            }
            '-' if at_start => {
                lexemes.push(Lexeme::Minus);
                i += 1;
            }
            '"' => {
                let (text, mut next) = read_phrase(&chars, i + 1)?;
                let mut slop = 0;
                if next < chars.len() && chars[next] == '~' {
                    next += 1;
                    let mut digits = String::new();
                    while next < chars.len() && chars[next].is_ascii_digit() {
                        digits.push(chars[next]);
                        next += 1;
                    }
                    slop = digits.parse().unwrap_or(2);
                }
                lexemes.push(Lexeme::Phrase { text, slop });
                i = next;
            }
            '[' | '{' => {
                let (range, next) = read_range(&chars, i)?;
                lexemes.push(range);
                i = next;
            }
            '/' => {
                let (pattern, next) = read_regex(&chars, i + 1)?;
                lexemes.push(Lexeme::Regex(pattern));
                i = next;
            }
            _ => {
                let (word, next) = read_word(&chars, i);
                lexemes.push(classify_word(word));
                i = next;
            }
        }
    }

    Ok(lexemes)
}

/// Reads a quoted phrase starting after the opening quote at `start`.
fn read_phrase(chars: &[char], start: usize) -> Result<(String, usize)> {
    let mut text = String::new();
    let mut i = start;
    while i < chars.len() {
        match chars[i] {
            '\\' if i + 1 < chars.len() => {
                text.push(chars[i + 1]);
                i += 2;
            }
            '"' => return Ok((text, i + 1)),
            other => {
                text.push(other);
                i += 1;
            }
        }
    }
    Err(Error::illegal_argument("unterminated phrase in query"))
}

/// Reads a `[lower TO upper]` range starting at the opening bracket.
fn read_range(chars: &[char], start: usize) -> Result<(Lexeme, usize)> {
    let include_lower = chars[start] == '[';
    let mut body = String::new();
    let mut i = start + 1;
    let mut close = None;
    while i < chars.len() {
        match chars[i] {
            ']' | '}' => {
                close = Some(chars[i]);
                i += 1;
                break;
            }
            other => {
                body.push(other);
                i += 1;
            }
        }
    }
    let Some(close) = close else {
        return Err(Error::illegal_argument("unterminated range in query"));
    };

    let parts: Vec<&str> = body.split_whitespace().collect();
    let Some(to) = parts
        .iter()
        .position(|part| part.eq_ignore_ascii_case("TO"))
    else {
        return Err(Error::illegal_argument("range is missing TO"));
    };
    let lower = parts[..to].join(" ");
    let upper = parts[to + 1..].join(" ");

    Ok((
        Lexeme::Range {
            lower,
            upper,
            include_lower,
            include_upper: close == ']',
        },
        i,
    ))
}

/// Reads the body of a `/regex/` starting after the opening slash.
fn read_regex(chars: &[char], start: usize) -> Result<(String, usize)> {
    let mut pattern = String::new();
    let mut i = start;
    while i < chars.len() {
        match chars[i] {
            '\\' if i + 1 < chars.len() => {
                pattern.push('\\');
                pattern.push(chars[i + 1]);
                i += 2;
            }
            '/' => return Ok((pattern, i + 1)),
            other => {
                pattern.push(other);
                i += 1;
            }
        }
    }
    Err(Error::illegal_argument("unterminated regexp in query"))
}

/// Reads an unquoted word up to the next delimiter, honouring `\` escapes.
fn read_word(chars: &[char], start: usize) -> (String, usize) {
    let mut word = String::new();
    let mut i = start;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || matches!(c, '(' | ')' | '"' | '[' | ']' | '{' | '}' | '/') {
            break;
        }
        if c == '\\' && i + 1 < chars.len() {
            word.push(chars[i + 1]);
            i += 2;
            continue;
        }
        word.push(c);
        i += 1;
    }
    (word, i)
}

/// Turns a word into an operator lexeme when it is `AND`, `OR` or `NOT`.
fn classify_word(word: String) -> Lexeme {
    match word.as_str() {
        "AND" | "&&" => Lexeme::And,
        "OR" | "||" => Lexeme::Or,
        "NOT" => Lexeme::Not,
        _ => Lexeme::Word(word),
    }
}

/// A parsed clause: how it must match plus the sub-query.
struct Clause {
    occur: Occur,
    query: Box<dyn Query>,
}

/// A recursive-descent parser over a lexeme stream.
struct Parser {
    lexemes: Vec<Lexeme>,
    pos: usize,
    field: String,
    analyzer: Box<dyn Analyzer>,
}

impl Parser {
    /// The lexeme at the cursor without consuming it.
    fn peek(&self) -> Option<&Lexeme> {
        self.lexemes.get(self.pos)
    }

    /// Consumes and returns the next lexeme.
    fn advance(&mut self) -> Option<Lexeme> {
        let lexeme = self.lexemes.get(self.pos).cloned();
        if lexeme.is_some() {
            self.pos += 1;
        }
        lexeme
    }

    /// Whether the cursor is at the start of a new clause.
    fn starts_clause(&self) -> bool {
        matches!(
            self.peek(),
            Some(
                Lexeme::Word(_)
                    | Lexeme::Phrase { .. }
                    | Lexeme::Range { .. }
                    | Lexeme::Regex(_)
                    | Lexeme::LParen
                    | Lexeme::Plus
                    | Lexeme::Minus
                    | Lexeme::Not
            )
        )
    }

    /// Parses an `OR`-level expression: clauses joined by `OR` or adjacency.
    fn parse_or(&mut self) -> Result<Vec<Clause>> {
        let mut clauses = self.parse_and()?;
        loop {
            if matches!(self.peek(), Some(Lexeme::Or)) {
                self.advance();
                clauses.extend(self.parse_and()?);
            } else if self.starts_clause() {
                clauses.extend(self.parse_and()?);
            } else {
                break;
            }
        }
        Ok(clauses)
    }

    /// Parses an `AND`-level expression; every factor becomes a `MUST` clause.
    fn parse_and(&mut self) -> Result<Vec<Clause>> {
        let mut clauses = vec![self.parse_clause()?];
        while matches!(self.peek(), Some(Lexeme::And)) {
            self.advance();
            clauses.push(self.parse_clause()?);
        }
        if clauses.len() > 1 {
            for clause in &mut clauses {
                if clause.occur == Occur::Should {
                    clause.occur = Occur::Must;
                }
            }
        }
        Ok(clauses)
    }

    /// Parses one clause, honouring a leading `+`, `-` or `NOT`.
    fn parse_clause(&mut self) -> Result<Clause> {
        let occur = match self.peek() {
            Some(Lexeme::Plus) => {
                self.advance();
                Occur::Must
            }
            Some(Lexeme::Minus) | Some(Lexeme::Not) => {
                self.advance();
                Occur::MustNot
            }
            _ => Occur::Should,
        };
        let query = self.parse_atom()?;
        Ok(Clause { occur, query })
    }

    /// Parses an atom, resolving a `field:` selector if present.
    fn parse_atom(&mut self) -> Result<Box<dyn Query>> {
        if let Some(Lexeme::Word(word)) = self.peek()
            && let Some((field, rest)) = split_field(word)
        {
            let field = field.to_string();
            let rest = rest.to_string();
            self.advance();
            if rest.is_empty() {
                return self.parse_atom_for_field(&field);
            }
            return self.parse_item(&field, &rest);
        }
        let field = self.field.clone();
        self.parse_atom_for_field(&field)
    }

    /// Parses the next atom using `field` as its default field.
    fn parse_atom_for_field(&mut self, field: &str) -> Result<Box<dyn Query>> {
        let query = match self.advance() {
            Some(Lexeme::LParen) => {
                let saved = std::mem::replace(&mut self.field, field.to_string());
                let parsed = self.parse_or();
                self.field = saved;
                let clauses = parsed?;
                match self.advance() {
                    Some(Lexeme::RParen) => combine(clauses),
                    _ => return Err(Error::illegal_argument("missing ')' in query")),
                }
            }
            Some(Lexeme::Phrase { text, slop }) => self.phrase_for(field, &text, slop),
            Some(Lexeme::Range {
                lower,
                upper,
                include_lower,
                include_upper,
            }) => Box::new(TermRangeQuery::new(
                field,
                self.range_bound(field, &lower),
                self.range_bound(field, &upper),
                include_lower,
                include_upper,
            )),
            Some(Lexeme::Word(word)) => self.parse_item(field, &word)?,
            Some(Lexeme::Regex(pattern)) => Box::new(RegexpQuery::new(field, pattern)?),
            other => {
                return Err(Error::illegal_argument(format!(
                    "unexpected token in query: {other:?}"
                )));
            }
        };
        self.apply_trailing_boost(query)
    }

    /// Wraps `query` in a [`BoostQuery`] when a `^boost` lexeme follows.
    fn apply_trailing_boost(&mut self, query: Box<dyn Query>) -> Result<Box<dyn Query>> {
        if let Some(Lexeme::Word(word)) = self.peek()
            && let Some(rest) = word.strip_prefix('^')
            && let Ok(boost) = rest.parse::<f32>()
        {
            self.advance();
            return Ok(Box::new(BoostQuery::new(query, boost)));
        }
        Ok(query)
    }

    /// Builds the query for a bare word: wildcard, prefix, fuzzy or term.
    fn parse_item(&self, field: &str, word: &str) -> Result<Box<dyn Query>> {
        let (word, boost) = split_boost(word);
        let base = self.parse_unboosted_item(field, word)?;
        Ok(match boost {
            Some(boost) => Box::new(BoostQuery::new(base, boost)),
            None => base,
        })
    }

    /// Builds the query for a bare word, ignoring any `^boost` suffix.
    fn parse_unboosted_item(&self, field: &str, word: &str) -> Result<Box<dyn Query>> {
        if word == "*" {
            return Ok(Box::new(MatchAllDocsQuery));
        }

        if let Some((term, edits)) = split_fuzzy(word) {
            return Ok(match self.analyzer.terms(field, &term).into_iter().next() {
                Some(term) => Box::new(FuzzyQuery::new(field, term, edits)),
                None => empty_query(),
            });
        }

        if word.contains('*') || word.contains('?') {
            let lowered = word.to_lowercase();
            if let Some(prefix) = lowered.strip_suffix('*')
                && !prefix.contains('*')
                && !prefix.contains('?')
            {
                return Ok(Box::new(PrefixQuery::new(field, prefix)));
            }
            return Ok(Box::new(WildcardQuery::new(field, lowered)));
        }

        let terms = self.analyzer.terms(field, word);
        match terms.len() {
            0 => Ok(empty_query()),
            1 => Ok(Box::new(TermQuery::new(
                field,
                terms.into_iter().next().unwrap(),
            ))),
            _ => Ok(Box::new(PhraseQuery::new(field, terms))),
        }
    }

    /// Builds a phrase query from `text`, or an empty query if it has no terms.
    fn phrase_for(&self, field: &str, text: &str, slop: usize) -> Box<dyn Query> {
        let terms = self.analyzer.terms(field, text);
        if terms.is_empty() {
            empty_query()
        } else {
            Box::new(PhraseQuery::new(field, terms).with_slop(slop))
        }
    }

    /// Analyzes a range bound; `*` (or an empty bound) means unbounded.
    fn range_bound(&self, field: &str, bound: &str) -> Option<String> {
        if bound.is_empty() || bound == "*" {
            return None;
        }
        Some(
            self.analyzer
                .terms(field, bound)
                .into_iter()
                .next()
                .unwrap_or_else(|| bound.to_lowercase()),
        )
    }
}

/// Splits a `field:rest` word, or returns `None` when there is no prefix.
fn split_field(word: &str) -> Option<(&str, &str)> {
    let index = word.find(':')?;
    if index == 0 {
        return None;
    }
    Some((&word[..index], &word[index + 1..]))
}

/// Splits a `term~` or `term~2` fuzzy word into its term and edit distance.
fn split_fuzzy(word: &str) -> Option<(String, usize)> {
    let index = word.find('~')?;
    let base = &word[..index];
    if base.is_empty() || base.contains('*') || base.contains('?') {
        return None;
    }
    let digits = &word[index + 1..];
    let edits = if digits.is_empty() {
        2
    } else {
        digits.parse::<usize>().ok()?
    };
    Some((base.to_string(), edits))
}

/// Splits a `term^2` word into its term and boost, if the suffix is a number.
fn split_boost(word: &str) -> (&str, Option<f32>) {
    let Some(index) = word.rfind('^') else {
        return (word, None);
    };
    let base = &word[..index];
    if base.is_empty() {
        return (word, None);
    }
    match word[index + 1..].parse::<f32>() {
        Ok(boost) => (base, Some(boost)),
        Err(_) => (word, None),
    }
}

/// A query matching no documents.
fn empty_query() -> Box<dyn Query> {
    Box::new(MatchNoDocsQuery)
}

/// Folds parsed clauses into a single query.
fn combine(mut clauses: Vec<Clause>) -> Box<dyn Query> {
    if clauses.len() == 1 && clauses[0].occur == Occur::Should {
        return clauses.pop().unwrap().query;
    }
    let mut query = BooleanQuery::new();
    for clause in clauses {
        query.add(clause.occur, clause.query);
    }
    Box::new(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_words_phrases_and_operators() {
        assert_eq!(
            lex("fox AND \"brown bear\"").unwrap(),
            vec![
                Lexeme::Word("fox".to_string()),
                Lexeme::And,
                Lexeme::Phrase {
                    text: "brown bear".to_string(),
                    slop: 0,
                },
            ]
        );
        assert_eq!(
            lex("+a -b NOT c").unwrap(),
            vec![
                Lexeme::Plus,
                Lexeme::Word("a".to_string()),
                Lexeme::Minus,
                Lexeme::Word("b".to_string()),
                Lexeme::Not,
                Lexeme::Word("c".to_string()),
            ]
        );
    }

    #[test]
    fn lexes_ranges() {
        assert_eq!(
            lex("[a TO z]").unwrap(),
            vec![Lexeme::Range {
                lower: "a".to_string(),
                upper: "z".to_string(),
                include_lower: true,
                include_upper: true,
            }]
        );
        assert!(lex("[a b]").is_err());
        assert!(lex("[a TO z").is_err());
    }

    #[test]
    fn hyphen_inside_a_word_is_not_a_modifier() {
        assert_eq!(
            lex("well-known").unwrap(),
            vec![Lexeme::Word("well-known".to_string())]
        );
    }

    #[test]
    fn lexes_regexps_with_fields() {
        assert_eq!(
            lex("body:/qu.ck/").unwrap(),
            vec![
                Lexeme::Word("body:".to_string()),
                Lexeme::Regex("qu.ck".to_string()),
            ]
        );
        assert_eq!(
            lex("/(fox|dog)/").unwrap(),
            vec![Lexeme::Regex("(fox|dog)".to_string())]
        );
        assert!(lex("/unterminated").is_err());
        // Escaped slashes survive into the pattern.
        assert_eq!(
            lex(r"/a\/b/").unwrap(),
            vec![Lexeme::Regex(r"a\/b".to_string())]
        );
    }

    #[test]
    fn splits_fields_and_fuzzy_suffixes() {
        assert_eq!(split_field("body:fox"), Some(("body", "fox")));
        assert_eq!(split_field("body:"), Some(("body", "")));
        assert_eq!(split_field("fox"), None);
        assert_eq!(split_fuzzy("quick~"), Some(("quick".to_string(), 2)));
        assert_eq!(split_fuzzy("quick~1"), Some(("quick".to_string(), 1)));
        assert_eq!(split_fuzzy("quick"), None);
    }

    #[test]
    fn splits_and_parses_boosts() {
        assert_eq!(split_boost("fox^2"), ("fox", Some(2.0)));
        assert_eq!(split_boost("fox^"), ("fox^", None));
        assert_eq!(split_boost("fox^bar"), ("fox^bar", None));
        assert_eq!(split_boost("fox"), ("fox", None));

        let parser = QueryParser::new();
        assert!(parser.parse("fox^2").unwrap().describe().contains('^'));
        assert!(
            parser
                .parse("\"quick fox\"^3")
                .unwrap()
                .describe()
                .contains('^')
        );
        assert!(
            parser
                .parse("body:fox^0.5")
                .unwrap()
                .describe()
                .contains("^ 0.5")
        );
    }
}
