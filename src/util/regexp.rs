//! A regular-expression to automaton compiler, a subset port of Lucene's
//! `org.apache.lucene.util.automaton.RegExp`.
//!
//! Supported syntax: literal code points, `.` (any one code point), `@` (any
//! string), `#` (the empty language), character classes `[...]`/`[^...]` with
//! ranges and escapes, the predefined Perl-style classes `\d`, `\D`, `\s`,
//! `\S`, `\w`, `\W`, grouping `(...)`, alternation `|`, intersection `&`,
//! complement `~`, and the quantifiers `*`, `+`, `?` and `{n}`, `{n,}`,
//! `{n,m}`. A backslash escapes the following character. A `]` immediately
//! after `[` (or `[^`) is a literal member, so `[]a]` is the class `{']', 'a'}`;
//! a `-` just before `]` is a literal hyphen. An empty class such as `[]` is
//! rejected, as in Lucene. This is distinct from [`crate::util::regex::Regex`],
//! the crate's plain string matcher.
//!
//! Operator precedence, loosest first: alternation `|`, intersection `&`,
//! concatenation, complement `~`, then the postfix quantifiers. As in Lucene,
//! `#` and `@` and a leading `.`/`&`/`|` are recognised at atom position, and
//! `{` starts a repetition only when it directly follows an atom (elsewhere it
//! is a literal brace).

use crate::error::{Error, Result};
use crate::util::automaton::operations;
use crate::util::automaton::{Automaton, MAX_CODE_POINT};

/// The largest repetition count the compiler expands.
const MAX_REPEAT: u32 = 1000;

/// The maximum `(` nesting depth, bounding parser recursion.
const MAX_DEPTH: usize = 512;

/// A parsed regular-expression node.
#[derive(Clone, Debug)]
enum Node {
    /// One literal code point.
    Char(i32),
    /// Any single code point.
    AnyChar,
    /// Any string (`@`).
    AnyString,
    /// A character class.
    Class {
        ranges: Vec<(i32, i32)>,
        negated: bool,
    },
    /// Alternation of two or more branches.
    Union(Vec<Node>),
    /// Intersection (`&`) of two or more branches.
    Intersection(Vec<Node>),
    /// Complement (`~`) of a node: every string the node does not accept.
    Complement(Box<Node>),
    /// The empty language (`#`).
    Empty,
    /// A sequence of two or more parts.
    Concat(Vec<Node>),
    /// `node` repeated between `min` and `max` (unbounded when `max` is `None`).
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
    },
}

/// Compiles a regular-expression `pattern` into an [`Automaton`].
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] on a malformed pattern or when a
/// repetition bound exceeds the supported cap.
pub fn compile(pattern: &str) -> Result<Automaton> {
    let mut parser = Parser::new(pattern);
    let node = parser.parse_union()?;
    if let Some(ch) = parser.peek() {
        return Err(Error::illegal_argument(format!(
            "unexpected '{ch}' in regex at position {}",
            parser.pos
        )));
    }
    compile_node(&node)
}

/// Compiles `node` into an automaton.
fn compile_node(node: &Node) -> Result<Automaton> {
    match node {
        Node::Char(code) => Ok(single_char(*code, *code)),
        Node::AnyChar => Ok(single_char(0, MAX_CODE_POINT)),
        Node::AnyString => Ok(any_string()),
        Node::Class { ranges, negated } => Ok(char_class(ranges, *negated)),
        Node::Union(branches) => {
            let mut accumulated: Option<Automaton> = None;
            for branch in branches {
                let automaton = compile_node(branch)?;
                accumulated = Some(match accumulated {
                    None => automaton,
                    Some(previous) => operations::union(&previous, &automaton)?,
                });
            }
            Ok(accumulated.unwrap_or_else(empty_language))
        }
        Node::Intersection(branches) => {
            let mut accumulated: Option<Automaton> = None;
            for branch in branches {
                let automaton = compile_node(branch)?;
                accumulated = Some(match accumulated {
                    None => automaton,
                    Some(previous) => operations::intersection(&previous, &automaton)?,
                });
            }
            Ok(accumulated.unwrap_or_else(empty_language))
        }
        Node::Complement(node) => operations::complement(&compile_node(node)?),
        Node::Empty => Ok(empty_language()),
        Node::Concat(parts) => {
            let mut accumulated: Option<Automaton> = None;
            for part in parts {
                let automaton = compile_node(part)?;
                accumulated = Some(match accumulated {
                    None => automaton,
                    Some(previous) => operations::concatenate(&previous, &automaton)?,
                });
            }
            Ok(accumulated.unwrap_or_else(empty_string))
        }
        Node::Repeat { node, min, max } => compile_repeat(node, *min, *max),
    }
}

/// Compiles a repetition of `node`.
fn compile_repeat(node: &Node, min: u32, max: Option<u32>) -> Result<Automaton> {
    // A large bound would expand into an unbounded number of concatenations, so
    // the parser's cap is enforced here as well as at parse time.
    if min > MAX_REPEAT || max.is_some_and(|bound| bound > MAX_REPEAT) {
        return Err(Error::illegal_argument(format!(
            "repetition bound exceeds {MAX_REPEAT}"
        )));
    }
    let base = compile_node(node)?;
    let mut result = empty_string();
    for _ in 0..min {
        result = operations::concatenate(&result, &base)?;
    }
    match max {
        None => {
            let star = operations::repeat(&base)?;
            operations::concatenate(&result, &star)
        }
        Some(bound) => {
            for _ in min..bound {
                let optional = operations::optional(&base)?;
                result = operations::concatenate(&result, &optional)?;
            }
            Ok(result)
        }
    }
}

/// An automaton accepting exactly one code point in `[min, max]`.
fn single_char(min: i32, max: i32) -> Automaton {
    let mut automaton = Automaton::new();
    let end = automaton.create_state();
    automaton.add_transition(0, end, min, max);
    automaton.set_accept(end, true);
    automaton.finish_state(0);
    automaton
}

/// An automaton accepting only the empty string.
fn empty_string() -> Automaton {
    let mut automaton = Automaton::new();
    automaton.set_accept(0, true);
    automaton
}

/// An automaton accepting nothing.
fn empty_language() -> Automaton {
    Automaton::new()
}

/// An automaton accepting every string (`@`).
fn any_string() -> Automaton {
    let mut automaton = Automaton::new();
    automaton.add_transition(0, 0, 0, MAX_CODE_POINT);
    automaton.set_accept(0, true);
    automaton.finish_state(0);
    automaton
}

/// An automaton accepting exactly one code point from a class.
fn char_class(ranges: &[(i32, i32)], negated: bool) -> Automaton {
    let effective = if negated {
        complement_ranges(ranges)
    } else {
        normalize_ranges(ranges)
    };
    let mut automaton = Automaton::new();
    let end = automaton.create_state();
    for (min, max) in effective {
        automaton.add_transition(0, end, min, max);
    }
    automaton.set_accept(end, true);
    automaton.finish_state(0);
    automaton
}

/// Sorts `ranges` and merges overlapping or adjacent ones.
fn normalize_ranges(ranges: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut sorted: Vec<(i32, i32)> = ranges.to_vec();
    sorted.sort_unstable();
    let mut merged: Vec<(i32, i32)> = Vec::with_capacity(sorted.len());
    for (min, max) in sorted {
        if let Some(last) = merged.last_mut()
            && min <= last.1 + 1
        {
            last.1 = last.1.max(max);
            continue;
        }
        merged.push((min, max));
    }
    merged
}

/// The code point ranges **not** covered by `ranges`, over the full alphabet.
fn complement_ranges(ranges: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut complement = Vec::new();
    let mut next = 0i32;
    for (min, max) in normalize_ranges(ranges) {
        if min > next {
            complement.push((next, min - 1));
        }
        next = max + 1;
    }
    if next <= MAX_CODE_POINT {
        complement.push((next, MAX_CODE_POINT));
    }
    complement
}

/// The code point ranges of the predefined Perl-style class `ch`, exactly as
/// Lucene's `RegExp.expandPreDefined` encodes them. Returns `None` for a
/// character that is not one of `\`, `d`, `D`, `s`, `S`, `w`, `W`.
fn predefined_class(ch: char) -> Option<Vec<(i32, i32)>> {
    const MIN: i32 = 0;
    const MAX: i32 = MAX_CODE_POINT;
    let tab = '\t' as i32;
    let lf = '\n' as i32;
    let cr = '\r' as i32;
    let sp = ' ' as i32;
    let zero = '0' as i32;
    let nine = '9' as i32;
    let upper_a = 'A' as i32;
    let upper_z = 'Z' as i32;
    let lower_a = 'a' as i32;
    let lower_z = 'z' as i32;
    let underscore = '_' as i32;
    let ranges = match ch {
        '\\' => vec![('\\' as i32, '\\' as i32)],
        'd' => vec![(zero, nine)],
        'D' => vec![(MIN, zero - 1), (nine + 1, MAX)],
        's' => vec![(tab, lf), (cr, cr), (sp, sp)],
        'S' => vec![
            (MIN, tab - 1),
            (lf + 1, cr - 1),
            (cr + 1, sp - 1),
            (sp + 1, MAX),
        ],
        'w' => vec![
            (zero, nine),
            (upper_a, upper_z),
            (underscore, underscore),
            (lower_a, lower_z),
        ],
        'W' => vec![
            (MIN, zero - 1),
            (nine + 1, upper_a - 1),
            (upper_z + 1, underscore - 1),
            (underscore + 1, lower_a - 1),
            (lower_z + 1, MAX),
        ],
        _ => return None,
    };
    Some(ranges)
}

/// A recursive-descent parser over the pattern's code points.
struct Parser {
    chars: Vec<char>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn new(pattern: &str) -> Self {
        Parser {
            chars: pattern.chars().collect(),
            pos: 0,
            depth: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn next(&mut self) -> Option<char> {
        let ch = self.peek();
        if ch.is_some() {
            self.pos += 1;
        }
        ch
    }

    /// `union := intersection ('|' intersection)*`
    fn parse_union(&mut self) -> Result<Node> {
        let mut branches = vec![self.parse_intersection()?];
        while self.peek() == Some('|') {
            self.next();
            branches.push(self.parse_intersection()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().expect("one branch")
        } else {
            Node::Union(branches)
        })
    }

    /// `intersection := concat ('&' concat)*`
    fn parse_intersection(&mut self) -> Result<Node> {
        let mut branches = vec![self.parse_concat()?];
        while self.peek() == Some('&') {
            self.next();
            branches.push(self.parse_concat()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().expect("one branch")
        } else {
            Node::Intersection(branches)
        })
    }

    /// `concat := repeat*`
    fn parse_concat(&mut self) -> Result<Node> {
        let mut parts = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == ')' || ch == '|' || ch == '&' {
                break;
            }
            parts.push(self.parse_repeat()?);
        }
        Ok(if parts.len() == 1 {
            parts.pop().expect("one part")
        } else {
            Node::Concat(parts)
        })
    }

    /// `repeat := complement ('*' | '+' | '?' | '{' n (',' m?)? '}')*`
    ///
    /// Lucene applies quantifiers left to right and allows stacking them (`a**`),
    /// so this loops until no quantifier follows.
    fn parse_repeat(&mut self) -> Result<Node> {
        let mut node = self.parse_complement()?;
        loop {
            node = match self.peek() {
                Some('*') => {
                    self.next();
                    Node::Repeat {
                        node: Box::new(node),
                        min: 0,
                        max: None,
                    }
                }
                Some('+') => {
                    self.next();
                    Node::Repeat {
                        node: Box::new(node),
                        min: 1,
                        max: None,
                    }
                }
                Some('?') => {
                    self.next();
                    Node::Repeat {
                        node: Box::new(node),
                        min: 0,
                        max: Some(1),
                    }
                }
                Some('{') => {
                    self.next();
                    self.parse_braces(node)?
                }
                _ => break,
            };
        }
        Ok(node)
    }

    /// Parses the body of a `{n}`, `{n,}` or `{n,m}` repetition; the opening
    /// `{` has already been consumed.
    fn parse_braces(&mut self, node: Node) -> Result<Node> {
        let start = self.pos;
        while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
            self.next();
        }
        if self.pos == start {
            return Err(Error::illegal_argument(format!(
                "integer expected in repetition at position {start}"
            )));
        }
        let min: u32 = self.digits(start)?.parse().map_err(|_| {
            Error::illegal_argument(format!("repetition bound exceeds {MAX_REPEAT}"))
        })?;
        let max = if self.peek() == Some(',') {
            self.next();
            let upper = self.pos;
            while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                self.next();
            }
            if self.pos == upper {
                None
            } else {
                Some(self.digits(upper)?.parse().map_err(|_| {
                    Error::illegal_argument(format!("repetition bound exceeds {MAX_REPEAT}"))
                })?)
            }
        } else {
            Some(min)
        };
        if self.next() != Some('}') {
            return Err(Error::illegal_argument(
                "expected '}' to close a repetition".to_string(),
            ));
        }
        if let Some(upper) = max
            && min > upper
        {
            return Err(Error::illegal_argument(format!(
                "invalid repetition range {min}..{upper}"
            )));
        }
        Ok(Node::Repeat {
            node: Box::new(node),
            min,
            max,
        })
    }

    /// The digits in `self.chars[start..self.pos]` as a string.
    fn digits(&self, start: usize) -> Result<String> {
        Ok(self.chars[start..self.pos].iter().collect())
    }

    /// `complement := '~' complement | atom`
    fn parse_complement(&mut self) -> Result<Node> {
        if self.peek() == Some('~') {
            self.next();
            Ok(Node::Complement(Box::new(self.parse_complement()?)))
        } else {
            self.parse_atom()
        }
    }

    /// `atom := group | class | '.' | '@' | '#' | escape | literal`
    fn parse_atom(&mut self) -> Result<Node> {
        match self.next() {
            None => Err(Error::illegal_argument("unexpected end of regex")),
            Some('(') => {
                if self.depth >= MAX_DEPTH {
                    return Err(Error::illegal_argument(format!(
                        "regex nesting exceeds {MAX_DEPTH}"
                    )));
                }
                self.depth += 1;
                let node = self.parse_union()?;
                self.depth -= 1;
                if self.next() != Some(')') {
                    return Err(Error::illegal_argument("missing ')' in regex"));
                }
                Ok(node)
            }
            Some('[') => self.parse_class(),
            Some('.') => Ok(Node::AnyChar),
            Some('@') => Ok(Node::AnyString),
            Some('#') => Ok(Node::Empty),
            Some('\\') => self.parse_escaped(),
            Some(ch @ ('*' | '+' | '?')) => Err(Error::illegal_argument(format!(
                "quantifier '{ch}' has nothing to repeat"
            ))),
            Some(ch) => Ok(Node::Char(ch as i32)),
        }
    }

    /// The body of a `\` escape outside a character class: a predefined class
    /// (`\d`, `\D`, `\s`, `\S`, `\w`, `\W`, `\\`) or a literal escaped character.
    /// A backslash before any other ASCII letter is a Lucene error.
    fn parse_escaped(&mut self) -> Result<Node> {
        let ch = self
            .next()
            .ok_or_else(|| Error::illegal_argument("dangling escape in regex"))?;
        if let Some(ranges) = predefined_class(ch) {
            return Ok(Node::Class {
                ranges,
                negated: false,
            });
        }
        if ch.is_ascii_alphabetic() {
            return Err(Error::illegal_argument(format!(
                "invalid character class \\{ch}"
            )));
        }
        Ok(Node::Char(ch as i32))
    }

    /// `class := '[' '^'? member+ ']'`, where the first member may be `]`.
    fn parse_class(&mut self) -> Result<Node> {
        let negated = if self.peek() == Some('^') {
            self.next();
            true
        } else {
            false
        };
        let mut ranges = Vec::new();
        // The first member is taken literally even when it is `]` (so `[]a]` is
        // the class `{']', 'a'}`), matching Lucene and POSIX; a class therefore
        // cannot be empty, and `[]` is an unterminated-class error.
        let mut first_member = true;
        loop {
            let Some(first) = self.next() else {
                return Err(Error::illegal_argument("unterminated character class"));
            };
            if first == ']' && !first_member {
                break;
            }
            first_member = false;
            if first == '\\' {
                let escaped = self
                    .next()
                    .ok_or_else(|| Error::illegal_argument("dangling escape in class"))?;
                if let Some(sub) = predefined_class(escaped) {
                    ranges.extend(sub);
                    continue;
                }
                if escaped.is_ascii_alphabetic() {
                    return Err(Error::illegal_argument(format!(
                        "invalid character class \\{escaped}"
                    )));
                }
                ranges.push((escaped as i32, escaped as i32));
                continue;
            }
            let low = self.class_char(first)?;
            if self.peek() == Some('-') && self.peek_at(1).is_some() && self.peek_at(1) != Some(']')
            {
                self.next();
                let high_raw = self
                    .next()
                    .ok_or_else(|| Error::illegal_argument("dangling escape in class"))?;
                let high = self.class_char(high_raw)?;
                if high < low {
                    return Err(Error::illegal_argument("inverted range in character class"));
                }
                ranges.push((low, high));
            } else {
                ranges.push((low, low));
            }
        }
        Ok(Node::Class { ranges, negated })
    }

    /// Resolves one class member, honouring a leading backslash.
    fn class_char(&mut self, ch: char) -> Result<i32> {
        if ch == '\\' {
            self.next()
                .map(|escaped| escaped as i32)
                .ok_or_else(|| Error::illegal_argument("dangling escape in class"))
        } else {
            Ok(ch as i32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::automaton::RunAutomaton;

    fn accepts(pattern: &str, text: &str) -> bool {
        let automaton = compile(pattern).expect("valid pattern");
        let labels: Vec<i32> = text.chars().map(|ch| ch as i32).collect();
        RunAutomaton::new(automaton).run(&labels)
    }

    #[test]
    fn literals_and_concatenation() {
        assert!(accepts("abc", "abc"));
        assert!(!accepts("abc", "ab"));
        assert!(!accepts("abc", "abcd"));
        assert!(!accepts("abc", "abx"));
    }

    #[test]
    fn alternation_and_grouping() {
        assert!(accepts("a|b", "a"));
        assert!(accepts("a|b", "b"));
        assert!(!accepts("a|b", "ab"));
        assert!(accepts("(ab|cd)ef", "abef"));
        assert!(accepts("(ab|cd)ef", "cdef"));
        assert!(!accepts("(ab|cd)ef", "abgh"));
    }

    #[test]
    fn quantifiers() {
        assert!(accepts("ab*", "a"));
        assert!(accepts("ab*", "abbb"));
        assert!(!accepts("ab*", "b"));
        assert!(accepts("ab+", "ab"));
        assert!(!accepts("ab+", "a"));
        assert!(accepts("ab?", "a"));
        assert!(accepts("ab?", "ab"));
        assert!(!accepts("ab?", "abb"));
    }

    #[test]
    fn dot_and_any_string() {
        assert!(accepts("a.c", "abc"));
        assert!(accepts("a.c", "a\u{1F600}c"));
        assert!(!accepts("a.c", "ac"));
        assert!(accepts("@", ""));
        assert!(accepts("@", "anything at all"));
        assert!(accepts("a@b", "aXYb"));
    }

    #[test]
    fn character_classes() {
        assert!(accepts("[abc]", "a"));
        assert!(!accepts("[abc]", "d"));
        assert!(accepts("[a-c]", "b"));
        assert!(!accepts("[a-c]", "d"));
        assert!(accepts("[^a-c]", "d"));
        assert!(!accepts("[^a-c]", "b"));
        assert!(accepts("[a-cx]", "x"));
        // A leading `]` is a literal member: `[]a]` is the class {']', 'a'}.
        assert!(accepts("[]a]", "]"));
        assert!(accepts("[]a]", "a"));
        assert!(!accepts("[]a]", "b"));
        // `[^]]` is any single character other than `]`.
        assert!(accepts("[^]]", "a"));
        assert!(!accepts("[^]]", "]"));
        // A `-` just before `]` is a literal hyphen.
        assert!(accepts("[a-]", "-"));
        assert!(!accepts("[a-]", "b"));
    }

    #[test]
    fn escapes_are_literal() {
        assert!(accepts(r"a\.c", "a.c"));
        assert!(!accepts(r"a\.c", "abc"));
        assert!(accepts(r"\+", "+"));
    }

    #[test]
    fn empty_pattern_matches_empty_string_only() {
        assert!(accepts("", ""));
        assert!(!accepts("", "a"));
    }

    #[test]
    fn malformed_patterns_error() {
        assert!(compile("(ab").is_err());
        assert!(compile("[abc").is_err());
        assert!(compile("[]").is_err());
        assert!(compile("[^]").is_err());
        assert!(compile("*a").is_err());
        assert!(compile("a)").is_err());
    }

    #[test]
    fn deeply_nested_patterns_error_instead_of_overflowing() {
        let pattern = "(".repeat(MAX_DEPTH + 10);
        assert!(compile(&pattern).is_err());
    }

    #[test]
    fn bounded_repetitions() {
        // `{n}` means exactly n.
        assert!(accepts("a{3}", "aaa"));
        assert!(!accepts("a{3}", "aa"));
        assert!(!accepts("a{3}", "aaaa"));
        // `{n,}` means n or more.
        assert!(!accepts("a{2,}", "a"));
        assert!(accepts("a{2,}", "aa"));
        assert!(accepts("a{2,}", "aaaaa"));
        // `{n,m}` includes both ends.
        assert!(!accepts("a{2,4}", "a"));
        assert!(accepts("a{2,4}", "aa"));
        assert!(accepts("a{2,4}", "aaa"));
        assert!(accepts("a{2,4}", "aaaa"));
        assert!(!accepts("a{2,4}", "aaaaa"));
        // `{0,1}` is an optional; `{0,}` is a star.
        assert!(accepts("a{0,1}", ""));
        assert!(accepts("a{0,1}", "a"));
        assert!(!accepts("a{0,1}", "aa"));
        assert!(accepts("a{0,}", ""));
        assert!(accepts("a{0,}", "aaaa"));
        // A multi-character atom repeats as a unit.
        assert!(accepts("(ab){2}", "abab"));
        assert!(!accepts("(ab){2}", "ab"));
    }

    #[test]
    fn repitition_braces_are_literal_without_a_preceding_atom() {
        // `{` is only an operator after an atom; elsewhere it is a literal.
        assert!(accepts("{2}", "{2}"));
        assert!(accepts("{,2}", "{,2}"));
        // After an atom, a malformed brace group is an error, exactly as Lucene.
        assert!(compile("a{,2}").is_err());
    }

    #[test]
    fn malformed_repetitions_error() {
        assert!(compile("a{").is_err());
        assert!(compile("a{}").is_err());
        assert!(compile("a{,}").is_err());
        assert!(compile("a{2,1}").is_err());
        assert!(compile("a{2").is_err());
    }

    #[test]
    fn repetition_bound_is_capped() {
        assert!(compile(&format!("a{{{}}}", MAX_REPEAT)).is_ok());
        assert!(compile(&format!("a{{{}}}", MAX_REPEAT + 1)).is_err());
        assert!(compile(&format!("a{{1,{}}}", MAX_REPEAT + 1)).is_err());
    }

    #[test]
    fn intersection_binds_tighter_than_union() {
        // [ab]* & [bc]* accepts only strings made of 'b's.
        assert!(accepts("[ab]*&[bc]*", ""));
        assert!(accepts("[ab]*&[bc]*", "b"));
        assert!(accepts("[ab]*&[bc]*", "bbb"));
        assert!(!accepts("[ab]*&[bc]*", "a"));
        assert!(!accepts("[ab]*&[bc]*", "c"));
        // `|` is looser than `&`: `a|b&b` is `a | (b&b)`.
        assert!(accepts("a|b&b", "a"));
        assert!(accepts("a|b&b", "b"));
        assert!(!accepts("a|b&b", "bb"));
    }

    #[test]
    fn complement() {
        // `~a` accepts every string except "a".
        assert!(!accepts("~a", "a"));
        assert!(accepts("~a", ""));
        assert!(accepts("~a", "b"));
        assert!(accepts("~a", "aa"));
        // The complement is taken before the quantifier binds, so `~a*` is
        // `(~a)*`: zero or more runs, each of which is any string except "a".
        assert!(accepts("~a*", ""));
        assert!(accepts("~a*", "b"));
        assert!(accepts("~a*", "aa"));
        assert!(!accepts("~a*", "a"));
        // Parenthesise to complement the whole starred expression.
        assert!(!accepts("~(a*)", ""));
        assert!(!accepts("~(a*)", "aaaa"));
        assert!(accepts("~(a*)", "b"));
    }

    #[test]
    fn empty_language() {
        assert!(!accepts("#", ""));
        assert!(!accepts("#", "anything"));
        // Concatenating the empty language with anything is still empty.
        assert!(!accepts("a#", "a"));
        assert!(compile("a|#").is_ok());
        assert!(accepts("a|#", "a"));
        assert!(!accepts("a|#", "b"));
    }

    #[test]
    fn predefined_classes() {
        assert!(accepts(r"\d", "7"));
        assert!(!accepts(r"\d", "a"));
        assert!(accepts(r"\D", "a"));
        assert!(!accepts(r"\D", "7"));
        assert!(accepts(r"\w", "_"));
        assert!(accepts(r"\w", "z"));
        assert!(accepts(r"\w", "9"));
        assert!(!accepts(r"\w", "-"));
        assert!(accepts(r"\W", "-"));
        assert!(!accepts(r"\W", "z"));
        assert!(accepts(r"\s", " "));
        assert!(accepts(r"\s", "\t"));
        assert!(accepts(r"\s", "\n"));
        assert!(!accepts(r"\s", "x"));
        assert!(accepts(r"\S", "x"));
        assert!(!accepts(r"\S", " "));
        // Predefined classes also work inside a class, combined with literals.
        assert!(accepts(r"[\d_]", "5"));
        assert!(accepts(r"[\d_]", "_"));
        assert!(!accepts(r"[\d_]", "a"));
        assert!(accepts(r"[^\d]", "a"));
        assert!(!accepts(r"[^\d]", "5"));
        // `\\` is a literal backslash.
        assert!(accepts(r"\\", "\\"));
        assert!(accepts(r"[\\]", "\\"));
    }

    #[test]
    fn invalid_alphabetic_escapes_error() {
        assert!(compile(r"\n").is_err());
        assert!(compile(r"\q").is_err());
        assert!(compile(r"[\n]").is_err());
    }

    #[test]
    fn stacked_quantifiers_apply_left_to_right() {
        // `a**` is `(a*)*`, still only 'a's.
        assert!(accepts("a**", ""));
        assert!(accepts("a**", "aaa"));
        assert!(!accepts("a**", "b"));
        assert!(accepts("a?+", "a"));
        assert!(accepts("a?+", ""));
    }
}
