//! A regular-expression to automaton compiler, a subset port of Lucene's
//! `org.apache.lucene.util.automaton.RegExp`.
//!
//! Supported syntax: literal code points, `.` (any one code point), `@` (any
//! string), character classes `[...]`/`[^...]` with ranges and escapes,
//! grouping `(...)`, alternation `|`, and the quantifiers `*`, `+`, `?`. A
//! backslash escapes the following character. A `]` immediately after `[` (or
//! `[^`) is a literal member, so `[]a]` is the class `{']', 'a'}`; a `-` just
//! before `]` is a literal hyphen. An empty class such as `[]` is rejected, as
//! in Lucene. Not yet supported: `{n,m}` repetitions, `&` intersection, `~`
//! complement, `#` (empty language), and Perl-style classes. This is distinct
//! from [`crate::util::regex::Regex`], the crate's plain string matcher.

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
    // `{n,m}` is not parsed yet, so `min`/`max` are always in `{0,1}` /
    // `{None,Some(1)}` here and this bound is unreachable today; it guards the
    // expansion once `{n,m}` support lands.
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

    /// `union := concat ('|' concat)*`
    fn parse_union(&mut self) -> Result<Node> {
        let mut branches = vec![self.parse_concat()?];
        while self.peek() == Some('|') {
            self.next();
            branches.push(self.parse_concat()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().expect("one branch")
        } else {
            Node::Union(branches)
        })
    }

    /// `concat := repeat*`
    fn parse_concat(&mut self) -> Result<Node> {
        let mut parts = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == ')' || ch == '|' {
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

    /// `repeat := atom ('*' | '+' | '?')?`
    fn parse_repeat(&mut self) -> Result<Node> {
        let atom = self.parse_atom()?;
        let node = match self.peek() {
            Some('*') => {
                self.next();
                Node::Repeat {
                    node: Box::new(atom),
                    min: 0,
                    max: None,
                }
            }
            Some('+') => {
                self.next();
                Node::Repeat {
                    node: Box::new(atom),
                    min: 1,
                    max: None,
                }
            }
            Some('?') => {
                self.next();
                Node::Repeat {
                    node: Box::new(atom),
                    min: 0,
                    max: Some(1),
                }
            }
            _ => atom,
        };
        Ok(node)
    }

    /// `atom := group | class | '.' | '@' | escape | literal`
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
            Some('\\') => self
                .next()
                .map(|ch| Node::Char(ch as i32))
                .ok_or_else(|| Error::illegal_argument("dangling escape in regex")),
            Some(ch @ ('*' | '+' | '?')) => Err(Error::illegal_argument(format!(
                "quantifier '{ch}' has nothing to repeat"
            ))),
            Some(ch) => Ok(Node::Char(ch as i32)),
        }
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
}
