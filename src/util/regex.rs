//! A small regular expression engine, the subset of Lucene's `util.automaton`
//! regular expressions needed by [`RegexpQuery`](crate::search::RegexpQuery).
//!
//! Patterns match a whole term. Supported syntax: literal characters, `.` for
//! any character, `*`, `+` and `?` repetition, `|` alternation, `( )` grouping,
//! `[abc]`/`[a-z]` character classes with `[^...]` negation, and `\` escaping.
//! Numeric ranges and the automaton set operators Lucene also accepts are left
//! for a later milestone.

use std::collections::BTreeSet;

use crate::error::{Error, Result};

/// One node in a parsed pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Expr {
    Empty,
    Literal(char),
    Any,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
    /// The `^` anchor, which only matches at the start of the input.
    AnchorStart,
    /// The `$` anchor, which only matches at the end of the input.
    AnchorEnd,
    Concat(Vec<Expr>),
    Alternate(Vec<Expr>),
    Repeat {
        expr: Box<Expr>,
        min: usize,
        max: Option<usize>,
    },
}

/// A compiled pattern that matches whole terms.
#[derive(Clone, Debug)]
pub struct Regex {
    expr: Expr,
}

impl Regex {
    /// Compiles `pattern`, rejecting malformed syntax.
    ///
    /// `^` and `$` are literal characters, matching Lucene's `RegExp` syntax.
    pub fn new(pattern: &str) -> Result<Regex> {
        Regex::compile(pattern, false)
    }

    /// Compiles `pattern` with `^` and `$` as start-of-input and end-of-input
    /// anchors, matching Java's `Pattern`.
    ///
    /// This is the dialect of the resource files Beider-Morse rule tables are
    /// compiled from.
    pub fn new_anchored(pattern: &str) -> Result<Regex> {
        Regex::compile(pattern, true)
    }

    /// Shared constructor for both dialects.
    fn compile(pattern: &str, anchors: bool) -> Result<Regex> {
        let mut parser = Parser {
            chars: pattern.chars().collect(),
            pos: 0,
            anchors,
        };
        let expr = parser.parse_alternation()?;
        if let Some(&ch) = parser.chars.get(parser.pos) {
            return Err(Error::illegal_argument(format!(
                "unexpected '{ch}' in regexp"
            )));
        }
        Ok(Regex { expr })
    }

    /// Whether `text` matches the whole pattern.
    pub fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let mut ends = BTreeSet::new();
        match_expr(&self.expr, &chars, 0, &mut ends);
        ends.contains(&chars.len())
    }

    /// Whether the pattern matches anywhere in `text`, Java's `Matcher.find`.
    pub fn find(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        (0..=chars.len()).any(|start| {
            let mut ends = BTreeSet::new();
            match_expr(&self.expr, &chars, start, &mut ends);
            !ends.is_empty()
        })
    }

    /// Replaces every leftmost-longest match in `text` with `replacement`.
    ///
    /// Only non-empty matches are replaced; the replacement text is literal
    /// (no backreferences), matching the simplified feature set.
    pub fn replace_all(&self, text: &str, replacement: &str) -> String {
        self.replace_impl(text, replacement, true)
    }

    /// Replaces the first leftmost-longest match in `text` with `replacement`.
    pub fn replace_first(&self, text: &str, replacement: &str) -> String {
        self.replace_impl(text, replacement, false)
    }

    /// Shared implementation of [`replace_all`](Regex::replace_all) and
    /// [`replace_first`](Regex::replace_first).
    fn replace_impl(&self, text: &str, replacement: &str, all: bool) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut pos = 0;
        while pos <= chars.len() {
            let mut matched = None;
            for start in pos..=chars.len() {
                let mut ends = BTreeSet::new();
                match_expr(&self.expr, &chars, start, &mut ends);
                if let Some(&end) = ends.iter().rev().find(|&&end| end > start) {
                    matched = Some((start, end));
                    break;
                }
            }
            match matched {
                Some((start, end)) => {
                    out.extend(&chars[pos..start]);
                    out.push_str(replacement);
                    pos = end;
                    if !all {
                        out.extend(&chars[pos..]);
                        break;
                    }
                }
                None => {
                    out.extend(&chars[pos..]);
                    break;
                }
            }
        }
        out
    }
}

/// A recursive-descent parser for the pattern grammar.
struct Parser {
    chars: Vec<char>,
    pos: usize,
    /// Whether `^` and `$` are anchors rather than literal characters.
    anchors: bool,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse_alternation(&mut self) -> Result<Expr> {
        let mut options = vec![self.parse_concat()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            options.push(self.parse_concat()?);
        }
        Ok(if options.len() == 1 {
            options.pop().expect("one option")
        } else {
            Expr::Alternate(options)
        })
    }

    fn parse_concat(&mut self) -> Result<Expr> {
        let mut parts = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == '|' || ch == ')' {
                break;
            }
            parts.push(self.parse_repeat()?);
        }
        Ok(match parts.len() {
            0 => Expr::Empty,
            1 => parts.pop().expect("one part"),
            _ => Expr::Concat(parts),
        })
    }

    fn parse_repeat(&mut self) -> Result<Expr> {
        let mut expr = self.parse_atom()?;
        loop {
            match self.peek() {
                Some('*') => {
                    self.pos += 1;
                    expr = Expr::Repeat {
                        expr: Box::new(expr),
                        min: 0,
                        max: None,
                    };
                }
                Some('+') => {
                    self.pos += 1;
                    expr = Expr::Repeat {
                        expr: Box::new(expr),
                        min: 1,
                        max: None,
                    };
                }
                Some('?') => {
                    self.pos += 1;
                    expr = Expr::Repeat {
                        expr: Box::new(expr),
                        min: 0,
                        max: Some(1),
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_atom(&mut self) -> Result<Expr> {
        let ch = self
            .peek()
            .ok_or_else(|| Error::illegal_argument("unexpected end of regexp"))?;
        match ch {
            '(' => {
                self.pos += 1;
                let expr = self.parse_alternation()?;
                if self.peek() != Some(')') {
                    return Err(Error::illegal_argument("unclosed group in regexp"));
                }
                self.pos += 1;
                Ok(expr)
            }
            '[' => self.parse_class(),
            '.' => {
                self.pos += 1;
                Ok(Expr::Any)
            }
            '^' if self.anchors => {
                self.pos += 1;
                Ok(Expr::AnchorStart)
            }
            '$' if self.anchors => {
                self.pos += 1;
                Ok(Expr::AnchorEnd)
            }
            '\\' => {
                self.pos += 1;
                Ok(Expr::Literal(self.parse_escaped()?))
            }
            _ => {
                self.pos += 1;
                Ok(Expr::Literal(ch))
            }
        }
    }

    fn parse_class(&mut self) -> Result<Expr> {
        self.pos += 1; // consume '['
        let negated = if self.peek() == Some('^') {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            match self.peek() {
                Some(']') if !first => {
                    self.pos += 1;
                    break;
                }
                None => {
                    return Err(Error::illegal_argument(
                        "unclosed character class in regexp",
                    ));
                }
                _ => {}
            }
            first = false;
            let low = self.parse_class_char()?;
            let is_range = self.peek() == Some('-')
                && self
                    .chars
                    .get(self.pos + 1)
                    .copied()
                    .is_some_and(|c| c != ']');
            if is_range {
                self.pos += 1; // consume '-'
                let high = self.parse_class_char()?;
                if high < low {
                    return Err(Error::illegal_argument(
                        "invalid character range in regexp".to_string(),
                    ));
                }
                ranges.push((low, high));
            } else {
                ranges.push((low, low));
            }
        }
        Ok(Expr::Class { negated, ranges })
    }

    fn parse_class_char(&mut self) -> Result<char> {
        if self.peek() == Some('\\') {
            self.pos += 1;
        }
        let ch = self
            .peek()
            .ok_or_else(|| Error::illegal_argument("unclosed character class in regexp"))?;
        self.pos += 1;
        Ok(ch)
    }

    fn parse_escaped(&mut self) -> Result<char> {
        let ch = self
            .peek()
            .ok_or_else(|| Error::illegal_argument("dangling escape in regexp"))?;
        self.pos += 1;
        Ok(ch)
    }
}

/// Whether a character lies in a class (accounting for negation).
fn class_matches(negated: bool, ranges: &[(char, char)], ch: char) -> bool {
    let inside = ranges.iter().any(|&(low, high)| ch >= low && ch <= high);
    inside != negated
}

/// Collects every end position reachable by matching `expr` starting at `pos`.
fn match_expr(expr: &Expr, chars: &[char], pos: usize, out: &mut BTreeSet<usize>) {
    match expr {
        Expr::Empty => {
            out.insert(pos);
        }
        Expr::Literal(expected) => {
            if chars.get(pos) == Some(expected) {
                out.insert(pos + 1);
            }
        }
        Expr::Any => {
            if pos < chars.len() {
                out.insert(pos + 1);
            }
        }
        Expr::Class { negated, ranges } => {
            if let Some(&ch) = chars.get(pos)
                && class_matches(*negated, ranges, ch)
            {
                out.insert(pos + 1);
            }
        }
        Expr::AnchorStart => {
            if pos == 0 {
                out.insert(pos);
            }
        }
        Expr::AnchorEnd => {
            if pos == chars.len() {
                out.insert(pos);
            }
        }
        Expr::Concat(parts) => {
            let mut positions: BTreeSet<usize> = BTreeSet::new();
            positions.insert(pos);
            for part in parts {
                let mut next = BTreeSet::new();
                for &p in &positions {
                    match_expr(part, chars, p, &mut next);
                }
                if next.is_empty() {
                    return;
                }
                positions = next;
            }
            out.extend(positions);
        }
        Expr::Alternate(options) => {
            for option in options {
                match_expr(option, chars, pos, out);
            }
        }
        Expr::Repeat { expr, min, max } => {
            let mut current: BTreeSet<usize> = BTreeSet::new();
            current.insert(pos);
            let mut count = 0;
            loop {
                if count >= *min {
                    out.extend(current.iter().copied());
                }
                if max.is_some_and(|max| count >= max) {
                    break;
                }
                let mut next = BTreeSet::new();
                for &p in &current {
                    match_expr(expr, chars, p, &mut next);
                }
                // Drop positions reached at this count already; this both avoids
                // re-exploring identical continuations and terminates on
                // patterns that can match the empty string.
                next.retain(|p| !current.contains(p));
                if next.is_empty() {
                    break;
                }
                current = next;
                count += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, text: &str) -> bool {
        Regex::new(pattern).unwrap().is_match(text)
    }

    #[test]
    fn literals_and_dot() {
        assert!(matches("abc", "abc"));
        assert!(!matches("abc", "abcd"));
        assert!(matches("a.c", "abc"));
        assert!(matches("a.c", "aXc"));
        assert!(!matches("a.c", "ac"));
    }

    #[test]
    fn repetition_and_alternation() {
        assert!(matches("ab*c", "ac"));
        assert!(matches("ab*c", "abbbc"));
        assert!(matches("ab+c", "abc"));
        assert!(!matches("ab+c", "ac"));
        assert!(matches("colou?r", "color"));
        assert!(matches("colou?r", "colour"));
        assert!(matches("cat|dog", "dog"));
        assert!(matches("(ab)+", "abab"));
        assert!(!matches("(ab)+", "aba"));
    }

    #[test]
    fn character_classes() {
        assert!(matches("[abc]d", "bd"));
        assert!(!matches("[abc]d", "dd"));
        assert!(matches("[a-z]+", "hello"));
        assert!(!matches("[a-z]+", "Hello"));
        assert!(matches("[^0-9]", "a"));
        assert!(!matches("[^0-9]", "5"));
        assert!(matches("[a-cx]", "x"));
    }

    #[test]
    fn escaping_and_errors() {
        assert!(matches(r"a\.c", "a.c"));
        assert!(!matches(r"a\.c", "abc"));
        assert!(Regex::new("(ab").is_err());
        assert!(Regex::new("[ab").is_err());
        assert!(Regex::new("a)b").is_err());
    }

    #[test]
    fn star_on_empty_matching_group_terminates() {
        assert!(matches("(a*)*", "aaa"));
        assert!(matches("()*", ""));
    }

    #[test]
    fn replace_all_uses_leftmost_longest() {
        let regex = Regex::new("[0-9]+").unwrap();
        assert_eq!(regex.replace_all("a1b22c333", "#"), "a#b#c#");
        let regex = Regex::new("a|ab").unwrap();
        // Leftmost-longest prefers "ab" over "a".
        assert_eq!(regex.replace_all("ab", "X"), "X");
        let regex = Regex::new("x").unwrap();
        assert_eq!(regex.replace_all("nothing", "y"), "nothing");
    }

    #[test]
    fn replace_first_stops_after_one_match() {
        let regex = Regex::new("[0-9]+").unwrap();
        assert_eq!(regex.replace_first("a1b22c333", "#"), "a#b22c333");
        let regex = Regex::new("x").unwrap();
        assert_eq!(regex.replace_first("nothing", "y"), "nothing");
    }

    #[test]
    fn anchors_are_literal_without_the_anchored_dialect() {
        assert!(matches("^a", "^a"));
        assert!(!matches("^a", "a"));
        assert!(matches("a$", "a$"));
    }

    #[test]
    fn anchored_dialect_binds_start_and_end() {
        let at_start = Regex::new_anchored("^tz").unwrap();
        assert!(at_start.find("tzaddik"));
        assert!(!at_start.find("atz"));
        let at_end = Regex::new_anchored("eaux$").unwrap();
        assert!(at_end.find("bordeauxeaux"));
        assert!(!at_end.find("eauxb"));
        let whole = Regex::new_anchored("^abc$").unwrap();
        assert!(whole.find("abc"));
        assert!(!whole.find("abcd"));
        assert!(!whole.find("xabc"));
        let empty_anchor = Regex::new_anchored("$").unwrap();
        assert!(empty_anchor.find("anything"));
    }

    #[test]
    fn find_reports_a_match_anywhere() {
        let regex = Regex::new("z").unwrap();
        assert!(regex.find("zebra"));
        assert!(!regex.find("horse"));
        // A pattern matching the empty string matches every input.
        let empty = Regex::new("a*").unwrap();
        assert!(empty.find("bbb"));
    }

    #[test]
    fn anchored_classes_match_their_branches() {
        assert!(Regex::new_anchored("^[bcdf]rz").unwrap().find("drz"));
        assert!(!Regex::new_anchored("^[bcdf]rz").unwrap().find("zrz"));
        assert!(Regex::new_anchored("[^aoeiuy]$").unwrap().find("xyz"));
        assert!(!Regex::new_anchored("[^aoeiuy]$").unwrap().find("xya"));
    }
}
