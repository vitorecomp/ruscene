//! Hyphenation for compound-word decomposition (Lucene's
//! `org.apache.lucene.analysis.compound.hyphenation`).
//!
//! The package is a port of the pattern-based hyphenation used by Apache FOP,
//! itself a port of TeX's `\hyphenation` algorithm. A pattern file (an XML
//! grammar, `*.xml`) supplies
//!
//! * *classes*: groups of characters considered equivalent, whose first member
//!   is the pattern-file spelling,
//! * *patterns*: digit-interleaved strings such as `hy3ph`, where the digits
//!   are the interletter values, and
//! * *exceptions*: words hyphenated by hand.
//!
//! [`TernaryTree`] stores the patterns, [`HyphenationTree`] adds the value
//! space and the hyphenation algorithm, and [`PatternParser`] reads the
//! grammar. [`HyphenationCompoundWordTokenFilter`] combines the hyphenator with
//! a word dictionary to decompose compounds.
//!
//! # Adaptation: the grammar is read by a small XML scanner
//!
//! Lucene hands the grammar to a SAX parser and implements
//! `DefaultHandler`. Rust has no SAX in the standard library and this crate
//! takes no XML dependency, so [`PatternParser`] sits on a minimal scanner that
//! emits the same three events SAX's content handler receives — start element,
//! end element and character data — and the handler logic below is then a
//! transliteration of Lucene's. Comments, processing instructions and the
//! `DOCTYPE` are skipped; the external `hyphenation.dtd` is never resolved
//! because the grammar is not validated.
//!
//! # Adaptation: code points, not UTF-16 code units
//!
//! Lucene's trees, vectors and patterns are `char[]`, i.e. UTF-16 code units.
//! This port uses `Vec<char>`, i.e. code points. The two agree for all BMP
//! text, which is what a hyphenation grammar holds.

use std::collections::HashMap;

use super::compound::{
    DEFAULT_MAX_SUBWORD_SIZE, DEFAULT_MIN_SUBWORD_SIZE, DEFAULT_MIN_WORD_SIZE, WordSet,
    decompose_tokens,
};
use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// A growable `char` vector with explicit allocation control, Lucene's
/// `CharVector`.
#[derive(Clone, Debug)]
pub struct CharVector {
    block_size: usize,
    array: Vec<char>,
    n: usize,
}

/// The capacity increment [`CharVector`] and [`ByteVector`] grow by.
const VECTOR_BLOCK_SIZE: usize = 2048;

impl CharVector {
    /// An empty vector with the default block size.
    pub fn new() -> Self {
        Self::with_capacity(VECTOR_BLOCK_SIZE)
    }

    /// An empty vector growing in `capacity`-sized steps.
    pub fn with_capacity(capacity: usize) -> Self {
        let block_size = if capacity > 0 {
            capacity
        } else {
            VECTOR_BLOCK_SIZE
        };
        CharVector {
            block_size,
            array: vec!['\0'; block_size],
            n: 0,
        }
    }

    /// The number of allocated items.
    pub fn len(&self) -> usize {
        self.n
    }

    /// Whether nothing has been allocated.
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The current capacity.
    pub fn capacity(&self) -> usize {
        self.array.len()
    }

    /// Writes `val` at `index`.
    pub fn put(&mut self, index: usize, val: char) {
        self.array[index] = val;
    }

    /// Reads the item at `index`.
    pub fn get(&self, index: usize) -> char {
        self.array[index]
    }

    /// Reserves `size` items and returns the index of the first, Lucene's
    /// `alloc` — the array grows by one block when it is full.
    pub fn alloc(&mut self, size: usize) -> usize {
        let index = self.n;
        let len = self.array.len();
        if self.n + size >= len {
            self.array.resize(len + self.block_size, '\0');
        }
        self.n += size;
        index
    }

    /// Shrinks the backing store to the allocated items.
    pub fn trim_to_size(&mut self) {
        if self.n < self.array.len() {
            self.array.truncate(self.n);
        }
    }
}

impl Default for CharVector {
    fn default() -> Self {
        Self::new()
    }
}

/// A growable `u8` vector with explicit allocation control, Lucene's
/// `ByteVector`.
#[derive(Clone, Debug)]
pub struct ByteVector {
    block_size: usize,
    array: Vec<u8>,
    n: usize,
}

impl ByteVector {
    /// An empty vector with the default block size.
    pub fn new() -> Self {
        Self::with_capacity(VECTOR_BLOCK_SIZE)
    }

    /// An empty vector growing in `capacity`-sized steps.
    pub fn with_capacity(capacity: usize) -> Self {
        let block_size = if capacity > 0 {
            capacity
        } else {
            VECTOR_BLOCK_SIZE
        };
        ByteVector {
            block_size,
            array: vec![0; block_size],
            n: 0,
        }
    }

    /// The number of allocated items.
    pub fn len(&self) -> usize {
        self.n
    }

    /// Whether nothing has been allocated.
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The current capacity.
    pub fn capacity(&self) -> usize {
        self.array.len()
    }

    /// Reads the item at `index`.
    pub fn get(&self, index: usize) -> u8 {
        self.array[index]
    }

    /// Writes `val` at `index`.
    pub fn put(&mut self, index: usize, val: u8) {
        self.array[index] = val;
    }

    /// Reserves `size` items and returns the index of the first, Lucene's
    /// `alloc`.
    pub fn alloc(&mut self, size: usize) -> usize {
        let index = self.n;
        let len = self.array.len();
        if self.n + size >= len {
            self.array.resize(len + self.block_size, 0);
        }
        self.n += size;
        index
    }

    /// Shrinks the backing store to the allocated items.
    pub fn trim_to_size(&mut self) {
        if self.n < self.array.len() {
            self.array.truncate(self.n);
        }
    }
}

impl Default for ByteVector {
    fn default() -> Self {
        Self::new()
    }
}

/// A discretionary hyphen, Lucene's `Hyphen`.
///
/// A break is described by three pieces of text: what is printed before the
/// break, what is printed after it, and what is printed instead when no line
/// break is taken. `backen` hyphenating to `bak-ken` is the usual example: the
/// `k` is doubled across the break.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hyphen {
    /// Text printed before the break.
    pub pre_break: Option<String>,
    /// Text printed after the break.
    pub post_break: Option<String>,
    /// Text printed in place of the break when the line is not broken.
    pub no_break: Option<String>,
}

impl Hyphen {
    /// A hyphen with the given pre-break, no-break and post-break text,
    /// Lucene's three-argument constructor.
    pub fn new(
        pre_break: Option<String>,
        no_break: Option<String>,
        post_break: Option<String>,
    ) -> Self {
        Hyphen {
            pre_break,
            no_break,
            post_break,
        }
    }

    /// A bare hyphen printing `pre_break` and nothing else, Lucene's
    /// one-argument constructor.
    pub fn with_pre_break(pre_break: impl Into<String>) -> Self {
        Hyphen {
            pre_break: Some(pre_break.into()),
            no_break: None,
            post_break: None,
        }
    }
}

/// One piece of a hyphenated exception: either literal text or a
/// [`Hyphen`], Lucene's `ArrayList<Object>` of alternating `String`s and
/// `Hyphen`s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExceptionItem {
    /// Literal text of the exception word.
    Text(String),
    /// A discretionary hyphen at this point.
    Hyphen(Hyphen),
}

/// A word together with its hyphenation points, Lucene's `Hyphenation`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hyphenation {
    hyphen_points: Vec<usize>,
}

impl Hyphenation {
    /// Wraps a list of hyphenation points.
    pub fn new(hyphen_points: Vec<usize>) -> Self {
        Hyphenation { hyphen_points }
    }

    /// The number of hyphenation points, including the two synthetic points at
    /// the start and the end of the word.
    pub fn len(&self) -> usize {
        self.hyphen_points.len()
    }

    /// Whether there are no hyphenation points at all.
    pub fn is_empty(&self) -> bool {
        self.hyphen_points.is_empty()
    }

    /// The hyphenation points.
    pub fn hyphenation_points(&self) -> &[usize] {
        &self.hyphen_points
    }
}

/// The `sc` marker saying a branch is compressed and its key lives in `kv`:
/// Lucene's `0xFFFF` sentinel, which is not a character Unicode assigns.
const COMPRESSED: u16 = 0xFFFF;

/// The `char` terminating every stored key.
const TERMINATOR: char = '\0';

/// The allocation block size of the node arrays, Lucene's `BLOCK_SIZE`.
const TREE_BLOCK_SIZE: usize = 2048;

/// Compares the null-terminated key held in `vector` from `start_b` with the
/// null-terminated region of `a` from `start_a`, Lucene's `strcmp(char[], int,
/// char[], int)`.
fn strcmp(a: &[char], start_a: usize, vector: &CharVector, start_b: usize) -> i32 {
    let mut sa = start_a;
    let mut sb = start_b;
    loop {
        let ca = a[sa];
        let cb = vector.get(sb);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
        if ca == TERMINATOR {
            return 0;
        }
        sa += 1;
        sb += 1;
    }
}

/// The number of characters of the null-terminated array `a` starting at
/// `start`, Lucene's `strlen(char[], int)`.
fn strlen(a: &[char], start: usize) -> usize {
    let mut len = 0;
    let mut i = start;
    while i < a.len() && a[i] != TERMINATOR {
        len += 1;
        i += 1;
    }
    len
}

/// Copies the null-terminated array `src` from `si` into `dst` at `di`,
/// terminator included, Lucene's `strcpy`.
fn strcpy(dst: &mut CharVector, di: usize, src: &[char], si: usize) {
    let mut di = di;
    let mut si = si;
    while src[si] != TERMINATOR {
        dst.put(di, src[si]);
        di += 1;
        si += 1;
    }
    dst.put(di, TERMINATOR);
}

/// A ternary search tree mapping strings to a `u16` value, Lucene's
/// `TernaryTree`.
///
/// Four parallel arrays describe a node: `lo` (low branch, or the index into
/// [`Self::kv`] when the branch is compressed), `hi` (high branch), `eq` (equal
/// branch, or the value when the node terminates a key) and `sc` (the split
/// character). Keys that share no prefix with an existing one are stored whole,
/// behind a single node marked with [`COMPRESSED`], and are decompressed only
/// when a second key needs to branch somewhere inside them.
#[derive(Clone, Debug)]
pub struct TernaryTree {
    lo: Vec<u16>,
    hi: Vec<u16>,
    eq: Vec<u16>,
    sc: Vec<u16>,
    kv: CharVector,
    root: u16,
    freenode: u16,
    length: usize,
}

impl TernaryTree {
    /// An empty tree.
    pub fn new() -> Self {
        TernaryTree {
            lo: vec![0; TREE_BLOCK_SIZE],
            hi: vec![0; TREE_BLOCK_SIZE],
            eq: vec![0; TREE_BLOCK_SIZE],
            sc: vec![0; TREE_BLOCK_SIZE],
            kv: CharVector::new(),
            root: 0,
            freenode: 1,
            length: 0,
        }
    }

    /// The number of keys in the tree, Lucene's `size`.
    pub fn size(&self) -> usize {
        self.length
    }

    /// Reserves a node id, growing the parallel arrays by one block when they
    /// run out, Lucene's `redimNodeArrays` applied on demand.
    fn alloc_node(&mut self) -> u16 {
        let index = self.freenode as usize;
        if index >= self.lo.len() {
            let grown = self.lo.len() + TREE_BLOCK_SIZE;
            self.lo.resize(grown, 0);
            self.hi.resize(grown, 0);
            self.eq.resize(grown, 0);
            self.sc.resize(grown, 0);
        }
        self.freenode = (index + 1) as u16;
        index as u16
    }

    /// Inserts `key` with value `val`, Lucene's `insert(String, char)`.
    pub fn insert_key(&mut self, key: &str, val: u16) {
        let mut buffer: Vec<char> = key.chars().collect();
        buffer.push(TERMINATOR);
        self.insert_chars(&buffer, 0, val);
    }

    /// Inserts the null-terminated `key` from `start` with value `val`,
    /// Lucene's `insert(char[], int, char)`.
    pub fn insert_chars(&mut self, key: &[char], start: usize, val: u16) {
        self.root = self.insert(self.root, key, start, val);
    }

    /// The recursive insertion step, Lucene's `insert(char, char[], int, char)`.
    fn insert(&mut self, p: u16, key: &[char], start: usize, val: u16) -> u16 {
        let len = strlen(key, start);
        if p == 0 {
            // No branch here yet: store the whole key behind one node.
            let p = self.alloc_node();
            self.eq[p as usize] = val;
            self.length += 1;
            self.hi[p as usize] = 0;
            if len > 0 {
                self.sc[p as usize] = COMPRESSED;
                let index = self.kv.alloc(len + 1) as u16;
                self.lo[p as usize] = index;
                strcpy(&mut self.kv, index as usize, key, start);
            } else {
                self.sc[p as usize] = 0;
                self.lo[p as usize] = 0;
            }
            return p;
        }

        if self.sc[p as usize] == COMPRESSED {
            // The branch is compressed, so it has to be decompressed first.
            let pp = self.alloc_node();
            let previous = self.lo[p as usize];
            self.lo[pp as usize] = previous;
            self.eq[pp as usize] = self.eq[p as usize];
            self.lo[p as usize] = 0;
            if len > 0 {
                self.sc[p as usize] = self.kv.get(previous as usize) as u16;
                self.eq[p as usize] = pp;
                self.lo[pp as usize] = previous + 1;
                if self.kv.get(self.lo[pp as usize] as usize) == TERMINATOR {
                    // The key was one character long; the tail is now garbage.
                    self.lo[pp as usize] = 0;
                    self.sc[pp as usize] = 0;
                    self.hi[pp as usize] = 0;
                } else {
                    self.sc[pp as usize] = COMPRESSED;
                }
            } else {
                // The new key is a prefix of the compressed one, so the new node
                // can take the existing node's place.
                self.sc[pp as usize] = COMPRESSED;
                self.hi[p as usize] = pp;
                self.sc[p as usize] = 0;
                self.eq[p as usize] = val;
                self.length += 1;
                return p;
            }
        }

        let s = key[start] as u16;
        let split = self.sc[p as usize];
        if s < split {
            let child = self.lo[p as usize];
            self.lo[p as usize] = self.insert(child, key, start, val);
        } else if s == split {
            if s != 0 {
                let child = self.eq[p as usize];
                self.eq[p as usize] = self.insert(child, key, start + 1, val);
            } else {
                // The key is already in the tree; overwrite its value.
                self.eq[p as usize] = val;
            }
        } else {
            let child = self.hi[p as usize];
            self.hi[p as usize] = self.insert(child, key, start, val);
        }
        p
    }

    /// Looks up the null-terminated `key`, returning its value or `-1`,
    /// Lucene's `find(char[], int)`.
    pub fn find_chars(&self, key: &[char]) -> i32 {
        let mut p = self.root;
        let mut i = 0;
        while p != 0 {
            if self.sc[p as usize] == COMPRESSED {
                if strcmp(key, i, &self.kv, self.lo[p as usize] as usize) == 0 {
                    return self.eq[p as usize] as i32;
                }
                return -1;
            }
            let c = key[i];
            let d = c as i32 - self.sc[p as usize] as i32;
            if d == 0 {
                if c == TERMINATOR {
                    return self.eq[p as usize] as i32;
                }
                i += 1;
                p = self.eq[p as usize];
            } else if d < 0 {
                p = self.lo[p as usize];
            } else {
                p = self.hi[p as usize];
            }
        }
        -1
    }

    /// Looks up `key`, returning its value or `-1`, Lucene's `find(String)`.
    pub fn find(&self, key: &str) -> i32 {
        let mut buffer: Vec<char> = key.chars().collect();
        buffer.push(TERMINATOR);
        self.find_chars(&buffer)
    }

    /// Whether `key` is in the tree, Lucene's `knows`.
    pub fn knows(&self, key: &str) -> bool {
        self.find(key) >= 0
    }

    /// The compressed-key store, exposed for the hyphenation algorithm which
    /// compares against it directly.
    fn key_vector(&self) -> &CharVector {
        &self.kv
    }

    /// Shrinks the node arrays and the key store to what has actually been
    /// used, Lucene's `trimToSize`.
    ///
    /// Only a memory optimisation: every live node id is below `freenode`, so
    /// shrinking to that length keeps every reachable node addressable.
    pub fn trim_to_size(&mut self) {
        let used = self.freenode as usize;
        self.lo.truncate(used);
        self.hi.truncate(used);
        self.eq.truncate(used);
        self.sc.truncate(used);
        self.kv.trim_to_size();
    }
}

impl Default for TernaryTree {
    fn default() -> Self {
        Self::new()
    }
}

/// One event of the grammar scanner. These are the three content-handler
/// callbacks a SAX parser would deliver: start of element, end of element, and
/// character data.
#[derive(Clone, Debug, PartialEq, Eq)]
enum XmlEvent {
    /// An element opened (or, for a self-closing tag, opened and closed): its
    /// local name and its attributes in document order.
    Start {
        name: String,
        attrs: Vec<(String, String)>,
    },
    /// An element closed.
    End { name: String },
    /// A run of character data between two tags.
    Text(String),
}

/// A minimal XML reader for the hyphenation grammar.
///
/// It recognizes just enough of XML for the grammar files: elements with
/// quoted attributes, self-closing tags, character data, and it skips
/// comments, processing instructions and the `DOCTYPE` declaration (whose
/// external `hyphenation.dtd` is not resolved — the grammar is not validated).
/// The five predefined entities and numeric character references are decoded.
struct XmlScanner {
    chars: Vec<char>,
    pos: usize,
    /// Set when a self-closing tag has produced its `Start` and still owes an
    /// `End`.
    pending_end: Option<String>,
}

impl XmlScanner {
    fn new(xml: &str) -> Self {
        XmlScanner {
            chars: xml.chars().collect(),
            pos: 0,
            pending_end: None,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn starts_with(&self, needle: &str) -> bool {
        needle
            .chars()
            .enumerate()
            .all(|(offset, c)| self.chars.get(self.pos + offset) == Some(&c))
    }

    /// Advances past `needle`, assumed present at the cursor.
    fn skip(&mut self, needle: &str) {
        self.pos += needle.chars().count();
    }

    /// Advances to just past the next occurrence of `needle`.
    fn skip_to(&mut self, needle: &str) {
        while self.pos < self.chars.len() {
            if self.starts_with(needle) {
                self.skip(needle);
                return;
            }
            self.pos += 1;
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek() {
            if !c.is_whitespace() {
                break;
            }
            self.pos += 1;
        }
    }

    /// Reads an element name: up to whitespace, `/` or `>`.
    fn read_name(&mut self) -> String {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_whitespace() || c == '/' || c == '>' {
                break;
            }
            name.push(c);
            self.pos += 1;
        }
        name
    }

    /// Reads a quoted attribute value, decoding entities.
    fn read_value(&mut self) -> String {
        let quote = match self.peek() {
            Some(q @ ('"' | '\'')) => {
                self.pos += 1;
                q
            }
            _ => return String::new(),
        };
        let mut value = String::new();
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == quote {
                break;
            }
            if c == '&' {
                value.push_str(&self.read_entity());
            } else {
                value.push(c);
            }
        }
        value
    }

    /// Reads an entity reference, the `&` already consumed.
    fn read_entity(&mut self) -> String {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == ';' {
                break;
            }
            name.push(c);
        }
        if let Some(digits) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
            return u32::from_str_radix(digits, 16)
                .ok()
                .and_then(char::from_u32)
                .map_or_else(|| format!("&{name};"), String::from);
        }
        if let Some(digits) = name.strip_prefix('#') {
            return digits
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .map_or_else(|| format!("&{name};"), String::from);
        }
        match name.as_str() {
            "amp" => "&".to_string(),
            "lt" => "<".to_string(),
            "gt" => ">".to_string(),
            "quot" => "\"".to_string(),
            "apos" => "'".to_string(),
            _ => format!("&{name};"),
        }
    }

    /// Skips a `DOCTYPE` declaration, including an internal subset.
    fn skip_doctype(&mut self) {
        let mut depth = 0usize;
        while self.pos < self.chars.len() {
            match self.chars[self.pos] {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                '>' if depth == 0 => {
                    self.pos += 1;
                    return;
                }
                _ => {}
            }
            self.pos += 1;
        }
    }

    /// Reads an element tag starting at `<`.
    fn read_tag(&mut self) -> Option<XmlEvent> {
        self.pos += 1; // '<'
        if self.starts_with("!--") {
            self.skip_to("-->");
            return None;
        }
        if self.starts_with("?") {
            self.skip_to("?>");
            return None;
        }
        if self.starts_with("!") {
            self.skip_doctype();
            return None;
        }
        let closing = self.starts_with("/");
        if closing {
            self.pos += 1;
        }
        let name = self.read_name();
        let mut attrs = Vec::new();
        let mut self_closing = false;
        loop {
            self.skip_whitespace();
            match self.peek() {
                None => break,
                Some('>') => {
                    self.pos += 1;
                    break;
                }
                Some('/') => {
                    self.pos += 1;
                    self_closing = true;
                }
                Some(_) => {
                    let attr = self.read_name();
                    self.skip_whitespace();
                    if self.peek() == Some('=') {
                        self.pos += 1;
                        self.skip_whitespace();
                        let value = self.read_value();
                        attrs.push((attr, value));
                    } else {
                        attrs.push((attr, String::new()));
                    }
                }
            }
        }
        if closing {
            return Some(XmlEvent::End { name });
        }
        if self_closing {
            self.pending_end = Some(name.clone());
        }
        Some(XmlEvent::Start { name, attrs })
    }

    /// The next event, or `None` at end of input.
    fn next_event(&mut self) -> Option<XmlEvent> {
        if let Some(name) = self.pending_end.take() {
            return Some(XmlEvent::End { name });
        }
        loop {
            match self.peek() {
                None => return None,
                Some('<') => {
                    if let Some(event) = self.read_tag() {
                        return Some(event);
                    }
                }
                Some(_) => {
                    let mut text = String::new();
                    while let Some(c) = self.peek() {
                        if c == '<' {
                            break;
                        }
                        if c == '&' {
                            self.pos += 1;
                            text.push_str(&self.read_entity());
                        } else {
                            text.push(c);
                            self.pos += 1;
                        }
                    }
                    return Some(XmlEvent::Text(text));
                }
            }
        }
    }
}

/// The element the parser is currently inside, Lucene's `currElement`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Element {
    /// Outside any grammar section.
    None,
    /// Inside `<classes>`.
    Classes,
    /// Inside `<exceptions>`.
    Exceptions,
    /// Inside `<patterns>`.
    Patterns,
    /// Immediately after a `<hyphen/>` inside the exception list.
    Hyphen,
}

/// Looks up an attribute by name.
fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// Strips the digits from a pattern, leaving its letters, Lucene's
/// `getPattern`.
fn get_pattern(word: &str) -> String {
    word.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// Expands a pattern's digits into one interletter value per letter, Lucene's
/// `getInterletterValues`.
///
/// The pattern is padded with a dummy letter so that a digit written after the
/// last letter still gets a slot. Every letter position without an explicit
/// digit becomes `0`, and the digit following a letter is consumed as that
/// letter's value.
fn get_interletter_values(pattern: &str) -> String {
    let word: Vec<char> = pattern.chars().chain(std::iter::once('a')).collect();
    let mut values = String::new();
    let mut i = 0;
    while i < word.len() {
        let c = word[i];
        if c.is_ascii_digit() {
            values.push(c);
            i += 2;
        } else {
            values.push('0');
            i += 1;
        }
    }
    values
}

/// Splits the `hyphen_char` occurrences of an exception's text into separate
/// [`ExceptionItem`]s, Lucene's `normalizeException`.
fn normalize_exception(items: &[ExceptionItem], hyphen_char: char) -> Vec<ExceptionItem> {
    let mut normalized = Vec::new();
    for item in items {
        match item {
            ExceptionItem::Text(text) => {
                let mut buffer = String::new();
                for c in text.chars() {
                    if c == hyphen_char {
                        normalized.push(ExceptionItem::Text(std::mem::take(&mut buffer)));
                        normalized.push(ExceptionItem::Hyphen(Hyphen::with_pre_break(
                            hyphen_char.to_string(),
                        )));
                    } else {
                        buffer.push(c);
                    }
                }
                if !buffer.is_empty() {
                    normalized.push(ExceptionItem::Text(buffer));
                }
            }
            other => normalized.push(other.clone()),
        }
    }
    normalized
}

/// Rebuilds the text of an exception, Lucene's `getExceptionWord`: the literal
/// pieces plus each hyphen's `no_break` text.
fn exception_word(items: &[ExceptionItem]) -> String {
    let mut word = String::new();
    for item in items {
        match item {
            ExceptionItem::Text(text) => word.push_str(text),
            ExceptionItem::Hyphen(hyphen) => {
                if let Some(no_break) = &hyphen.no_break {
                    word.push_str(no_break);
                }
            }
        }
    }
    word
}

/// Reads a hyphenation grammar into a [`HyphenationTree`], Lucene's
/// `PatternParser`.
///
/// The three handler methods below transliterate Lucene's `DefaultHandler`
/// callbacks; the only difference is the source of the events, the
/// [`XmlScanner`] rather than a SAX parser.
pub struct PatternParser<'a> {
    consumer: &'a mut HyphenationTree,
    current: Element,
    token: String,
    exception: Vec<ExceptionItem>,
    hyphen_char: char,
}

impl<'a> PatternParser<'a> {
    /// A parser reporting to `consumer`, Lucene's
    /// `PatternParser(PatternConsumer)`.
    pub fn new(consumer: &'a mut HyphenationTree) -> Self {
        PatternParser {
            consumer,
            current: Element::None,
            token: String::new(),
            exception: Vec::new(),
            hyphen_char: '-',
        }
    }

    /// Parses the grammar in `xml`, Lucene's `parse(InputSource)`.
    pub fn parse(&mut self, xml: &str) {
        let mut scanner = XmlScanner::new(xml);
        while let Some(event) = scanner.next_event() {
            match event {
                XmlEvent::Start { name, attrs } => self.start_element(&name, &attrs),
                XmlEvent::End { name } => self.end_element(&name),
                XmlEvent::Text(text) => self.characters(&text),
            }
        }
    }

    /// Lucene's `startElement`.
    fn start_element(&mut self, name: &str, attrs: &[(String, String)]) {
        match name {
            "hyphen-char" => {
                if let Some(value) = attr(attrs, "value") {
                    let mut chars = value.chars();
                    if let (Some(c), None) = (chars.next(), chars.next()) {
                        self.hyphen_char = c;
                    }
                }
            }
            "classes" => self.current = Element::Classes,
            "patterns" => self.current = Element::Patterns,
            "exceptions" => {
                self.current = Element::Exceptions;
                self.exception.clear();
            }
            "hyphen" => {
                if !self.token.is_empty() {
                    let token = std::mem::take(&mut self.token);
                    self.exception.push(ExceptionItem::Text(token));
                }
                self.exception.push(ExceptionItem::Hyphen(Hyphen::new(
                    attr(attrs, "pre").map(String::from),
                    attr(attrs, "no").map(String::from),
                    attr(attrs, "post").map(String::from),
                )));
                self.current = Element::Hyphen;
            }
            _ => {}
        }
        self.token.clear();
    }

    /// Lucene's `endElement`.
    fn end_element(&mut self, _name: &str) {
        if !self.token.is_empty() {
            let word = self.token.clone();
            self.handle_word(word, false);
            if self.current != Element::Hyphen {
                self.token.clear();
            }
        }
        self.current = if self.current == Element::Hyphen {
            Element::Exceptions
        } else {
            Element::None
        };
    }

    /// Lucene's `characters`, which splits a run of character data into
    /// whitespace-separated words.
    fn characters(&mut self, text: &str) {
        let mut chars: Vec<char> = text.chars().collect();
        while let Some(word) = self.read_token(&mut chars) {
            self.handle_word(word, true);
        }
    }

    /// Reports one complete word to the consumer, the body of Lucene's `switch`
    /// over `currElement`. `from_characters` selects the variant used by
    /// `characters`, which clears the pending exception after reporting it.
    fn handle_word(&mut self, word: String, from_characters: bool) {
        match self.current {
            Element::Classes => self.consumer.add_class(&word),
            Element::Exceptions => {
                self.exception.push(ExceptionItem::Text(word));
                self.exception = normalize_exception(&self.exception, self.hyphen_char);
                let word = exception_word(&self.exception);
                let normalized = self.exception.clone();
                self.consumer.add_exception(&word, normalized);
                if from_characters {
                    self.exception.clear();
                }
            }
            Element::Patterns => {
                self.consumer
                    .add_pattern(&get_pattern(&word), &get_interletter_values(&word));
            }
            Element::Hyphen | Element::None => {}
        }
    }

    /// Lucene's `readToken`: strips leading whitespace from `chars`, then
    /// accumulates characters into `token` until a whitespace boundary or the
    /// end of the chunk. Returns a completed word when one is available.
    fn read_token(&mut self, chars: &mut Vec<char>) -> Option<String> {
        let mut space = false;
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_whitespace() {
                space = true;
                i += 1;
            } else {
                break;
            }
        }
        if space {
            chars.drain(0..i);
            if !self.token.is_empty() {
                return Some(std::mem::take(&mut self.token));
            }
        }
        let mut space = false;
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_whitespace() {
                space = true;
                break;
            }
            i += 1;
        }
        self.token.extend(&chars[0..i]);
        chars.drain(0..i);
        if space {
            return Some(std::mem::take(&mut self.token));
        }
        self.token.extend(chars.iter());
        chars.clear();
        None
    }
}

/// Compares the word from `si` with the null-terminated key in `vector` from
/// `ti`, Lucene's `hstrcmp`: it reports a match when the stored key ends first,
/// so a pattern matches a word that merely starts with it.
fn hstrcmp(word: &[char], si: usize, vector: &CharVector, ti: usize) -> i32 {
    let mut si = si;
    let mut ti = ti;
    loop {
        let left = word[si];
        let right = vector.get(ti);
        if left != right {
            if right == TERMINATOR {
                return 0;
            }
            return left as i32 - right as i32;
        }
        if left == TERMINATOR {
            return 0;
        }
        si += 1;
        ti += 1;
    }
}

/// Raises `il` to the maximum of itself and `values`, starting at `index`,
/// the inner loop Lucene repeats in both branches of `searchPatterns`.
fn raise_interletter_values(values: &[u8], index: usize, il: &mut [u8]) {
    for (j, value) in (index..).zip(values.iter()) {
        if j < il.len() && *value > il[j] {
            il[j] = *value;
        }
    }
}

/// The pattern tree plus the value space and the hyphenation algorithm,
/// Lucene's `HyphenationTree`.
///
/// Lucene's class *extends* `TernaryTree`; Rust has no inheritance, so the tree
/// is embedded and the algorithms that need its node arrays reach into them
/// directly.
#[derive(Clone, Debug)]
pub struct HyphenationTree {
    tree: TernaryTree,
    vspace: ByteVector,
    stoplist: HashMap<String, Vec<ExceptionItem>>,
    classmap: TernaryTree,
    ivalues: TernaryTree,
}

impl HyphenationTree {
    /// An empty tree. Index 0 of the value space is reserved so that a value of
    /// `0` can mean "no value" everywhere else.
    pub fn new() -> Self {
        let mut vspace = ByteVector::new();
        vspace.alloc(1);
        HyphenationTree {
            tree: TernaryTree::new(),
            vspace,
            stoplist: HashMap::new(),
            classmap: TernaryTree::new(),
            ivalues: TernaryTree::new(),
        }
    }

    /// Reads the grammar in `xml`, Lucene's `loadPatterns(InputSource)`.
    pub fn load_patterns(&mut self, xml: &str) {
        self.ivalues = TernaryTree::new();
        {
            let mut parser = PatternParser::new(self);
            parser.parse(xml);
        }
        // The patterns are all in now, so the temporary structures can be
        // compacted and the scratch value map dropped.
        self.tree.trim_to_size();
        self.vspace.trim_to_size();
        self.classmap.trim_to_size();
        self.ivalues = TernaryTree::new();
    }

    /// The number of patterns stored.
    pub fn size(&self) -> usize {
        self.tree.size()
    }

    /// The stored interletter values of `pattern`, as digits, or an empty
    /// string when the pattern is unknown — Lucene's `findPattern`.
    pub fn find_pattern(&self, pattern: &str) -> String {
        let k = self.tree.find(pattern);
        if k >= 0 {
            self.unpack_values(k as usize)
        } else {
            String::new()
        }
    }

    /// Hyphenates `word`, requiring at least `remain_char_count` characters
    /// before and `push_char_count` after each break, Lucene's
    /// `hyphenate(String, int, int)`.
    pub fn hyphenate_str(
        &self,
        word: &str,
        remain_char_count: usize,
        push_char_count: usize,
    ) -> Option<Hyphenation> {
        let chars: Vec<char> = word.chars().collect();
        self.hyphenate(&chars, 0, chars.len(), remain_char_count, push_char_count)
    }

    /// Hyphenates the `len` characters of `w` from `offset`, Lucene's
    /// `hyphenate(char[], int, int, int, int)`.
    ///
    /// The word is first normalized: characters are replaced by their class's
    /// equivalent, leading and trailing non-letters are dropped, and a word
    /// with a letter after a break in the middle is rejected outright. The
    /// normalized word is then looked up in the exception list, and failing
    /// that every suffix is matched against the pattern tree; a hyphenation
    /// point is an odd interletter value.
    pub fn hyphenate(
        &self,
        w: &[char],
        offset: usize,
        len: usize,
        remain_char_count: usize,
        push_char_count: usize,
    ) -> Option<Hyphenation> {
        let mut word = vec![TERMINATOR; len + 3];

        let mut i_ignore_at_beginning = 0;
        let mut i_length = len as i32;
        let mut b_end_of_letters = false;
        for i in 1..=len {
            let c = w[offset + i - 1];
            // Lucene passes a two-slot array whose second slot is the
            // terminator, i.e. a one-character key.
            let nc = self.classmap.find_chars(&[c, TERMINATOR]);
            if nc < 0 {
                if i == 1 + i_ignore_at_beginning {
                    // Still before the first letter.
                    i_ignore_at_beginning += 1;
                } else {
                    // A non-letter after a letter ends the letter part.
                    b_end_of_letters = true;
                }
                i_length -= 1;
            } else if b_end_of_letters {
                // A letter after the letter part ended: not hyphenatable.
                return None;
            } else {
                word[i - i_ignore_at_beginning] = char::from_u32(nc as u32).unwrap_or(c);
            }
        }
        let len = i_length as usize;
        if len < remain_char_count + push_char_count {
            return None;
        }
        let mut result: Vec<usize> = Vec::with_capacity(len + 1);

        if let Some(hyphenated) = self
            .stoplist
            .get(&word[1..1 + len].iter().collect::<String>())
        {
            // Exceptions are only ever recorded with plain hyphens.
            let mut j = 0;
            for item in hyphenated {
                if let ExceptionItem::Text(text) = item {
                    j += text.chars().count();
                    if j >= remain_char_count && j < len - push_char_count {
                        result.push(j + i_ignore_at_beginning);
                    }
                }
            }
        } else {
            word[0] = '.';
            word[len + 1] = '.';
            word[len + 2] = TERMINATOR;
            let mut il = vec![0u8; len + 3];
            for i in 0..=len {
                self.search_patterns(&word, i, &mut il);
            }
            // Break where the interletter value is odd. `len >= push_char_count`
            // holds because of the early return above.
            let upper = len - push_char_count;
            for i in 0..len {
                if il[i + 1] & 1 == 1 && i >= remain_char_count && i <= upper {
                    result.push(i + i_ignore_at_beginning);
                }
            }
        }

        if result.is_empty() {
            return None;
        }
        let mut points = Vec::with_capacity(result.len() + 2);
        points.push(0);
        points.extend(result);
        points.push(len);
        Some(Hyphenation::new(points))
    }

    /// Updates `il` with every pattern matching `word` from `index`, Lucene's
    /// `searchPatterns`.
    fn search_patterns(&self, word: &[char], index: usize, il: &mut [u8]) {
        let mut i = index;
        let mut sp = word[i] as i32;
        let mut p = self.tree.root;
        while p > 0 && (p as usize) < self.tree.sc.len() {
            if self.tree.sc[p as usize] == COMPRESSED {
                if hstrcmp(
                    word,
                    i,
                    self.tree.key_vector(),
                    self.tree.lo[p as usize] as usize,
                ) == 0
                {
                    let values = self.get_values(self.tree.eq[p as usize] as usize);
                    raise_interletter_values(&values, index, il);
                }
                return;
            }
            let d = sp - self.tree.sc[p as usize] as i32;
            if d == 0 {
                if sp == 0 {
                    break;
                }
                i += 1;
                sp = word[i] as i32;
                p = self.tree.eq[p as usize];
                // A pattern may end here, at the null branch of the equal node.
                let mut q = p;
                while q > 0 && (q as usize) < self.tree.sc.len() {
                    if self.tree.sc[q as usize] == COMPRESSED {
                        break;
                    }
                    if self.tree.sc[q as usize] == 0 {
                        let values = self.get_values(self.tree.eq[q as usize] as usize);
                        raise_interletter_values(&values, index, il);
                        break;
                    }
                    q = self.tree.lo[q as usize];
                }
            } else if d < 0 {
                p = self.tree.lo[p as usize];
            } else {
                p = self.tree.hi[p as usize];
            }
        }
    }

    /// Unpacks the interletter values stored at `k` into raw digits, Lucene's
    /// `getValues`.
    fn get_values(&self, mut k: usize) -> Vec<u8> {
        let mut values = Vec::new();
        let mut v = self.vspace.get(k);
        k += 1;
        while v != 0 {
            values.push(((v & 0xf0) >> 4).saturating_sub(1));
            let low = v & 0x0f;
            if low == 0 {
                break;
            }
            values.push(low.saturating_sub(1));
            v = self.vspace.get(k);
            k += 1;
        }
        values
    }

    /// Packs the digits of `values` two per byte, each raised by one so that a
    /// zero byte can terminate the run, and returns the offset it was stored
    /// at — Lucene's `packValues`.
    fn pack_values(&mut self, values: &str) -> usize {
        let chars: Vec<char> = values.chars().collect();
        let n = chars.len();
        let m = if n % 2 == 1 { n / 2 + 2 } else { n / 2 + 1 };
        let offset = self.vspace.alloc(m);
        for (i, c) in chars.iter().enumerate() {
            let j = i / 2;
            let v = ((*c as u32).wrapping_sub('0' as u32).wrapping_add(1) & 0x0f) as u8;
            if i % 2 == 1 {
                let current = self.vspace.get(j + offset);
                self.vspace.put(j + offset, current | v);
            } else {
                // The high nibble comes first.
                self.vspace.put(j + offset, v << 4);
            }
        }
        self.vspace.put(m - 1 + offset, 0);
        offset
    }

    /// Unpacks the digits stored at `k` into a string, Lucene's
    /// `unpackValues`.
    fn unpack_values(&self, mut k: usize) -> String {
        let mut digits = String::new();
        let mut v = self.vspace.get(k);
        k += 1;
        while v != 0 {
            let high = ((v & 0xf0) >> 4) as u32;
            digits
                .push(char::from_u32(high.wrapping_sub(1).wrapping_add('0' as u32)).unwrap_or('?'));
            let low = (v & 0x0f) as u32;
            if low == 0 {
                break;
            }
            digits
                .push(char::from_u32(low.wrapping_sub(1).wrapping_add('0' as u32)).unwrap_or('?'));
            v = self.vspace.get(k);
            k += 1;
        }
        digits
    }

    /// Records a character class, Lucene's `addClass`.
    ///
    /// Every member of `chargroup` is mapped to the group's first character, so
    /// the patterns need only carry that representative. The classes also
    /// define which characters count as letters at all.
    pub fn add_class(&mut self, chargroup: &str) {
        let chars: Vec<char> = chargroup.chars().collect();
        if let Some(equiv) = chars.first().copied() {
            for c in &chars {
                let key = [*c, TERMINATOR];
                self.classmap.insert_chars(&key, 0, equiv as u16);
            }
        }
    }

    /// Records a hand-written hyphenation, Lucene's `addException`.
    pub fn add_exception(&mut self, word: &str, hyphenated: Vec<ExceptionItem>) {
        self.stoplist.insert(word.to_string(), hyphenated);
    }

    /// Records a pattern and its interletter values, Lucene's `addPattern`.
    ///
    /// The value strings are deduplicated through a side tree so the value
    /// space does not store the same run twice.
    pub fn add_pattern(&mut self, pattern: &str, ivalue: &str) {
        let mut k = self.ivalues.find(ivalue);
        if k <= 0 {
            let offset = self.pack_values(ivalue);
            self.ivalues.insert_key(ivalue, offset as u16);
            k = offset as i32;
        }
        self.tree.insert_key(pattern, k as u16);
    }
}

impl Default for HyphenationTree {
    fn default() -> Self {
        Self::new()
    }
}

/// Decomposes compound words using a hyphenation grammar, optionally checked
/// against a word dictionary, Lucene's `HyphenationCompoundWordTokenFilter`.
///
/// The grammar proposes the possible break points; the dictionary then decides
/// which of the resulting pieces are words worth indexing. Without a
/// dictionary every piece between two break points is emitted.
#[derive(Clone, Debug)]
pub struct HyphenationCompoundWordTokenFilter {
    hyphenator: HyphenationTree,
    dictionary: Option<WordSet>,
    min_word_size: usize,
    min_subword_size: usize,
    max_subword_size: usize,
    only_longest_match: bool,
    no_sub_matches: bool,
    no_overlapping_matches: bool,
    /// Whether to keep looking for more matches after one is found, Lucene's
    /// `calcSubMatches`: false as soon as any of the restricting modes is on.
    calc_sub_matches: bool,
}

impl HyphenationCompoundWordTokenFilter {
    /// A filter using `hyphenator` alone, with the default sizes, Lucene's
    /// `HyphenationCompoundWordTokenFilter(TokenStream, HyphenationTree)`.
    pub fn new(hyphenator: HyphenationTree) -> Self {
        Self::with_options(
            hyphenator,
            None,
            DEFAULT_MIN_WORD_SIZE,
            DEFAULT_MIN_SUBWORD_SIZE,
            DEFAULT_MAX_SUBWORD_SIZE,
            false,
            false,
            false,
        )
    }

    /// A filter using `hyphenator` and `dictionary` with the default sizes,
    /// Lucene's three-argument constructor.
    pub fn with_dictionary<I, S>(hyphenator: HyphenationTree, dictionary: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::with_options(
            hyphenator,
            Some(WordSet::new(dictionary)),
            DEFAULT_MIN_WORD_SIZE,
            DEFAULT_MIN_SUBWORD_SIZE,
            DEFAULT_MAX_SUBWORD_SIZE,
            false,
            false,
            false,
        )
    }

    /// A filter with every option spelled out, the fullest Lucene
    /// constructor.
    #[allow(clippy::too_many_arguments)]
    pub fn with_options(
        hyphenator: HyphenationTree,
        dictionary: Option<WordSet>,
        min_word_size: usize,
        min_subword_size: usize,
        max_subword_size: usize,
        only_longest_match: bool,
        no_sub_matches: bool,
        no_overlapping_matches: bool,
    ) -> Self {
        let calc_sub_matches = !only_longest_match && !no_sub_matches && !no_overlapping_matches;
        HyphenationCompoundWordTokenFilter {
            hyphenator,
            dictionary,
            min_word_size,
            min_subword_size,
            max_subword_size,
            only_longest_match,
            no_sub_matches,
            no_overlapping_matches,
            calc_sub_matches,
        }
    }

    /// Turns on `only_longest_match`, keeping the constructor signature stable
    /// for the common case.
    pub fn only_longest_match(mut self, only_longest_match: bool) -> Self {
        self.only_longest_match = only_longest_match;
        self.calc_sub_matches =
            !self.only_longest_match && !self.no_sub_matches && !self.no_overlapping_matches;
        self
    }

    /// Turns on `no_sub_matches`, which drops words enclosed by another token.
    pub fn no_sub_matches(mut self, no_sub_matches: bool) -> Self {
        self.no_sub_matches = no_sub_matches;
        self.calc_sub_matches =
            !self.only_longest_match && !self.no_sub_matches && !self.no_overlapping_matches;
        self
    }

    /// Turns on `no_overlapping_matches`, which drops words overlapping one
    /// already emitted.
    pub fn no_overlapping_matches(mut self, no_overlapping_matches: bool) -> Self {
        self.no_overlapping_matches = no_overlapping_matches;
        self.calc_sub_matches =
            !self.only_longest_match && !self.no_sub_matches && !self.no_overlapping_matches;
        self
    }

    /// The hyphenator this filter uses.
    pub fn hyphenator(&self) -> &HyphenationTree {
        &self.hyphenator
    }

    /// Finds the dictionary words among the hyphenation points of `chars`,
    /// Lucene's `decompose`.
    fn decompose(&self, chars: &[char]) -> Vec<(usize, usize)> {
        let len = chars.len();
        // When nothing but the dictionary is deciding, a word that is already in
        // it (or that is one character longer than an entry, to allow for a
        // genitive `s` or another binding character) is left whole.
        if let Some(dictionary) = &self.dictionary
            && !self.calc_sub_matches
            && (dictionary.contains_slice(chars, 0, len)
                || (len > 1 && dictionary.contains_slice(chars, 0, len - 1)))
        {
            return Vec::new();
        }

        let Some(hyphens) = self.hyphenator.hyphenate(chars, 0, len, 1, 1) else {
            return Vec::new();
        };
        let hyp = hyphens.hyphenation_points();
        // A part may not be longer than the word without its last character.
        let max_subword_size = (self.max_subword_size as i32).min(len as i32 - 1);

        let mut subwords = Vec::new();
        // The hyphenation point consumed by the longest token added so far.
        let mut consumed: i32 = -1;
        let mut i = 0;
        while i < hyp.len() {
            if self.no_overlapping_matches {
                // Skip the points already covered by an emitted word. Java keeps
                // this in an `int`, so a sentinel of -1 clamps to 0.
                i = i.max(consumed.max(0) as usize);
            }
            let start = hyp[i];
            let until = if self.no_sub_matches {
                consumed.max(i as i32)
            } else {
                i as i32
            };
            let mut j = hyp.len() - 1;
            while (j as i32) > until {
                let part_length = hyp[j] as i32 - start as i32;
                if part_length > max_subword_size {
                    j -= 1;
                    continue;
                }
                if part_length < self.min_subword_size as i32 {
                    // Shorter from here on, so this start is exhausted.
                    break;
                }
                let length = part_length as usize;
                match &self.dictionary {
                    None => {
                        subwords.push((start, length));
                        consumed = j as i32;
                        if !self.calc_sub_matches {
                            break;
                        }
                    }
                    Some(dictionary) => {
                        if dictionary.contains_slice(chars, start, length) {
                            subwords.push((start, length));
                            consumed = j as i32;
                            if !self.calc_sub_matches {
                                break;
                            }
                        } else if dictionary.contains_slice(chars, start, length - 1) {
                            // Retry without the last character, again for
                            // binding characters such as the genitive `s`.
                            subwords.push((start, length - 1));
                            consumed = j as i32;
                            if !self.calc_sub_matches {
                                break;
                            }
                        }
                    }
                }
                j -= 1;
            }
            i += 1;
        }
        subwords
    }
}

impl TokenFilter for HyphenationCompoundWordTokenFilter {
    fn filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        decompose_tokens(tokens, self.min_word_size, |chars| self.decompose(chars))
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lucene's `hyphenation-LUCENE-8183.xml`: a German grammar whose patterns
    /// break `fußballpumpe` after `fuß` and after `ball`.
    const GRAMMAR_8183: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE hyphenation-info SYSTEM "hyphenation.dtd">
<!-- a comment with a &amp; entity and a self-closing <tag/> -->
<hyphenation-info>
<hyphen-char value="-"/>
<hyphen-min before="2" after="2"/>
<classes>
aA
bB
cC
dD
eE
fF
gG
hH
iI
jJ
kK
lL
mM
nN
oO
pP
qQ
rR
sS
tT
uU
vV
wW
xX
yY
zZ
ß
</classes>
  <patterns>
fuß1ball1pum2pe
fuß1ball
  </patterns>
</hyphenation-info>
"#;

    /// Lucene's `hyphenation-LUCENE-8124.xml`: a Danish grammar with the single
    /// pattern `d7f`.
    const GRAMMAR_8124: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE hyphenation-info SYSTEM "hyphenation.dtd">
<hyphenation-info>
<hyphen-char value="-"/>
<hyphen-min before="2" after="2"/>
<classes>
aA
bB
cC
dD
eE
fF
gG
hH
iI
jJ
kK
lL
mM
nN
oO
pP
qQ
rR
sS
tT
uU
vV
wW
xX
yY
zZ
æÆ
øØ
åÅ
</classes>
<patterns>
d7f
</patterns>
</hyphenation-info>
"#;

    /// A small grammar exercising the parts the Lucene fixtures do not: an
    /// exception list and a pattern with an explicit word-start marker.
    const GRAMMAR_MARKERS: &str = r#"<hyphenation-info>
<hyphen-char value="-"/>
<hyphen-min before="2" after="2"/>
<classes>
aA
bB
cC
dD
</classes>
<patterns>
a1b
</patterns>
<exceptions>
ab-cd
</exceptions>
</hyphenation-info>
"#;

    /// The same grammar with the pattern anchored to the start of a word, so it
    /// no longer matches `aab`.
    const GRAMMAR_DOTTED: &str = r#"<hyphenation-info>
<hyphen-char value="-"/>
<classes>
aA
bB
cC
dD
</classes>
<patterns>
.a1b
</patterns>
</hyphenation-info>
"#;

    fn grammar_8183() -> HyphenationTree {
        let mut tree = HyphenationTree::new();
        tree.load_patterns(GRAMMAR_8183);
        tree
    }

    fn terms_of(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|token| token.term.as_str()).collect()
    }

    fn decompound(filter: &HyphenationCompoundWordTokenFilter, term: &str) -> Vec<Token> {
        let tokens = vec![Token {
            term: term.to_string(),
            ..Token::default()
        }];
        filter.filter(tokens)
    }

    #[test]
    fn ternary_tree_inserts_and_finds() {
        let mut tree = TernaryTree::new();
        assert_eq!(tree.find("ab"), -1);
        tree.insert_key("ab", 1);
        tree.insert_key("a", 2);
        tree.insert_key("abc", 3);
        tree.insert_key("b", 4);
        assert_eq!(tree.size(), 4);
        assert_eq!(tree.find("ab"), 1);
        assert_eq!(tree.find("a"), 2);
        assert_eq!(tree.find("abc"), 3);
        assert_eq!(tree.find("b"), 4);
        assert_eq!(tree.find(""), -1);
        assert_eq!(tree.find("abcd"), -1);
        assert_eq!(tree.find("aa"), -1);
        assert!(tree.knows("abc"));
        assert!(!tree.knows("abd"));
        // Overwriting an existing key keeps the tree size.
        tree.insert_key("a", 9);
        assert_eq!(tree.size(), 4);
        assert_eq!(tree.find("a"), 9);
    }

    #[test]
    fn ternary_tree_survives_a_prefix_growing_into_a_longer_key() {
        // A long key first, then shorter ones that force decompression.
        let mut tree = TernaryTree::new();
        tree.insert_key("abcdef", 1);
        tree.insert_key("abc", 2);
        tree.insert_key("ab", 3);
        assert_eq!(tree.find("abcdef"), 1);
        assert_eq!(tree.find("abc"), 2);
        assert_eq!(tree.find("ab"), 3);
        assert_eq!(tree.find("abcd"), -1);
        // And the same in the other order.
        let mut tree = TernaryTree::new();
        tree.insert_key("ab", 3);
        tree.insert_key("abcdef", 1);
        tree.insert_key("abc", 2);
        assert_eq!(tree.find("ab"), 3);
        assert_eq!(tree.find("abc"), 2);
        assert_eq!(tree.find("abcdef"), 1);
    }

    #[test]
    fn patterns_are_split_into_letters_and_interletter_values() {
        assert_eq!(get_pattern("hy3ph"), "hyph");
        assert_eq!(get_pattern("fuß1ball1pum2pe"), "fußballpumpe");
        // One value per pattern letter plus a trailing one, and the digit
        // following a letter is consumed as that letter's value.
        assert_eq!(get_interletter_values("hy3ph"), "00300");
        assert_eq!(get_interletter_values("fuß1ball"), "00010000");
        assert_eq!(get_interletter_values("fuß1ball1pum2pe"), "0001000100200");
    }

    #[test]
    fn the_value_space_round_trips() {
        let mut tree = HyphenationTree::new();
        for values in ["0003000", "0001000100200", "0", ""] {
            let offset = tree.pack_values(values);
            assert_eq!(tree.unpack_values(offset), values);
            let digits: Vec<u8> = values.bytes().map(|b| b - b'0').collect();
            assert_eq!(tree.get_values(offset), digits);
        }
    }

    #[test]
    fn value_strings_are_shared_between_patterns() {
        let mut tree = HyphenationTree::new();
        tree.add_pattern("abc", "0100");
        tree.add_pattern("abd", "0100");
        tree.add_pattern("abe", "0200");
        assert_eq!(tree.find_pattern("abc"), "0100");
        assert_eq!(tree.find_pattern("abd"), "0100");
        assert_eq!(tree.find_pattern("abe"), "0200");
        assert_eq!(tree.find_pattern("abf"), "");
    }

    #[test]
    fn the_grammar_reader_handles_comments_entities_and_classes() {
        let tree = grammar_8183();
        // Two patterns, one value string, and the `ß` class.
        assert_eq!(tree.find_pattern("fußballpumpe"), "0001000100200");
        assert_eq!(tree.find_pattern("fußball"), "00010000");
        assert_eq!(tree.find_pattern("missing"), "");
        // The class map maps an upper-case letter onto the class's first
        // member, and `ß` onto itself since its class is a single character.
        assert_eq!(tree.classmap.find_chars(&['R', TERMINATOR]), 'r' as i32);
        assert_eq!(tree.classmap.find_chars(&['ß', TERMINATOR]), 'ß' as i32);
        assert_eq!(tree.classmap.find_chars(&['1', TERMINATOR]), -1);
    }

    #[test]
    fn hyphenation_finds_the_pattern_break_points() {
        // Lucene's `testNoSubAndNoOverlap` grammar: `fußballpumpe` breaks after
        // `fuß` and after `fußball`.
        let tree = grammar_8183();
        let hyphens = tree
            .hyphenate_str("fußballpumpe", 1, 1)
            .expect("hyphenated");
        assert_eq!(hyphens.hyphenation_points(), [0, 3, 7, 12]);

        // `d7f` breaks `rindfleisch` after `rind`, and the class map normalizes
        // the leading capital.
        let mut tree = HyphenationTree::new();
        tree.load_patterns(GRAMMAR_8124);
        let hyphens = tree.hyphenate_str("Rindfleisch", 1, 1).expect("hyphenated");
        assert_eq!(hyphens.hyphenation_points(), [0, 4, 11]);

        // A word with no matching pattern is not hyphenated at all.
        assert_eq!(tree.hyphenate_str("xyzzyx", 1, 1), None);
        // A word shorter than the two margins is refused outright.
        assert_eq!(tree.hyphenate_str("d", 1, 1), None);
        // Words containing a character outside every class are skipped.
        assert_eq!(tree.hyphenate_str("d-f", 1, 1), None);
    }

    #[test]
    fn a_word_start_marker_restricts_where_a_pattern_matches() {
        let mut tree = HyphenationTree::new();
        tree.load_patterns(GRAMMAR_MARKERS);
        // `a1b` matches `aab` at its end, breaking it after the two `a`s.
        let hyphens = tree.hyphenate_str("aab", 1, 1).expect("hyphenated");
        assert_eq!(hyphens.hyphenation_points(), [0, 2, 3]);

        // The same pattern anchored with `.` only matches a word-initial `ab`,
        // which `aab` is not — but `abc` does start with one, so it breaks
        // after the leading `a`.
        let mut tree = HyphenationTree::new();
        tree.load_patterns(GRAMMAR_DOTTED);
        assert_eq!(tree.hyphenate_str("aab", 1, 1), None);
        let hyphens = tree.hyphenate_str("abc", 1, 1).expect("hyphenated");
        assert_eq!(hyphens.hyphenation_points(), [0, 1, 3]);
    }

    #[test]
    fn exceptions_override_the_patterns() {
        let mut tree = HyphenationTree::new();
        tree.load_patterns(GRAMMAR_MARKERS);
        // `ab-cd` is stored as the hyphenated form of `abcd`; the `-` becomes a
        // `Hyphen` between the two text pieces.
        let hyphens = tree.hyphenate_str("abcd", 1, 1).expect("hyphenated");
        assert_eq!(hyphens.hyphenation_points(), [0, 2, 4]);
    }

    #[test]
    fn the_dictionary_filter_keeps_only_dictionary_words() {
        // Lucene's `testNoSubAndNoOverlap`.
        let dictionary = ["fuß", "fußball", "ballpumpe", "ball", "pumpe"];
        let filter =
            HyphenationCompoundWordTokenFilter::with_dictionary(grammar_8183(), dictionary);
        assert_eq!(
            terms_of(&decompound(&filter, "fußballpumpe")),
            [
                "fußballpumpe",
                "fußball",
                "fuß",
                "ballpumpe",
                "ball",
                "pumpe"
            ]
        );
    }

    #[test]
    fn longest_match_keeps_one_word_per_break_point() {
        // Lucene's `testNoSubAndNoOverlap`, second configuration.
        let dictionary = ["fuß", "fußball", "ballpumpe", "ball", "pumpe"];
        let filter =
            HyphenationCompoundWordTokenFilter::with_dictionary(grammar_8183(), dictionary)
                .only_longest_match(true);
        assert_eq!(
            terms_of(&decompound(&filter, "fußballpumpe")),
            ["fußballpumpe", "fußball", "ballpumpe", "pumpe"]
        );
    }

    #[test]
    fn no_sub_matches_drops_words_inside_other_matches() {
        // Lucene's `testNoSubAndNoOverlap`, third configuration, plus the
        // assertion that `onlyLongestMatch` makes no difference once it is on.
        let dictionary = ["fuß", "fußball", "ballpumpe", "ball", "pumpe"];
        for only_longest_match in [true, false] {
            let filter =
                HyphenationCompoundWordTokenFilter::with_dictionary(grammar_8183(), dictionary)
                    .only_longest_match(only_longest_match)
                    .no_sub_matches(true);
            assert_eq!(
                terms_of(&decompound(&filter, "fußballpumpe")),
                ["fußballpumpe", "fußball", "ballpumpe"],
                "only_longest_match = {only_longest_match}"
            );
        }
    }

    #[test]
    fn no_overlapping_matches_skips_consumed_break_points() {
        // Lucene's `testNoSubAndNoOverlap`, fourth configuration: `fußball`
        // consumes `ball` as a possible start, so `ballpumpe` is never
        // considered and only `pumpe` follows.
        let dictionary = ["fuß", "fußball", "ballpumpe", "ball", "pumpe"];
        for (only_longest_match, no_sub_matches) in [(true, true), (false, false), (true, false)] {
            let filter =
                HyphenationCompoundWordTokenFilter::with_dictionary(grammar_8183(), dictionary)
                    .only_longest_match(only_longest_match)
                    .no_sub_matches(no_sub_matches)
                    .no_overlapping_matches(true);
            assert_eq!(
                terms_of(&decompound(&filter, "fußballpumpe")),
                ["fußballpumpe", "fußball", "pumpe"],
                "only_longest_match = {only_longest_match}, no_sub_matches = {no_sub_matches}"
            );
        }
    }

    #[test]
    fn a_word_already_in_the_dictionary_is_left_whole() {
        // Lucene's `testNoSubAndTokenInDictionary`: with any of the restricting
        // modes on, a word that is in the dictionary produces no subwords at
        // all, not even the shorter dictionary entries inside it.
        let dictionary = ["fußball", "fuß", "ball"];
        let filter =
            HyphenationCompoundWordTokenFilter::with_dictionary(grammar_8183(), dictionary);
        assert_eq!(
            terms_of(&decompound(&filter, "fußball")),
            ["fußball", "fuß", "ball"]
        );

        for restricting in 0..3 {
            let filter =
                HyphenationCompoundWordTokenFilter::with_dictionary(grammar_8183(), dictionary);
            let filter = match restricting {
                0 => filter.only_longest_match(true),
                1 => filter.no_sub_matches(true),
                _ => filter.no_overlapping_matches(true),
            };
            assert_eq!(
                terms_of(&decompound(&filter, "fußball")),
                ["fußball"],
                "restricting mode {restricting}"
            );
        }
    }

    #[test]
    fn a_dictionary_is_not_required() {
        // Lucene's `testLucene8124`: with no dictionary every piece between two
        // hyphenation points is emitted, and the pieces keep the input's case.
        let mut tree = HyphenationTree::new();
        tree.load_patterns(GRAMMAR_8124);
        let filter = HyphenationCompoundWordTokenFilter::new(tree);
        assert_eq!(
            terms_of(&decompound(&filter, "Rindfleisch")),
            ["Rindfleisch", "Rind", "fleisch"]
        );
    }

    #[test]
    fn decomposed_parts_take_the_subword_type_and_reuse_the_offsets() {
        let mut tree = HyphenationTree::new();
        tree.load_patterns(GRAMMAR_8124);
        let filter = HyphenationCompoundWordTokenFilter::new(tree);
        let tokens = vec![Token {
            term: "Rindfleisch".to_string(),
            position: 3,
            start_offset: 10,
            end_offset: 21,
            ..Token::default()
        }];
        let out = filter.filter(tokens);
        assert_eq!(terms_of(&out), ["Rindfleisch", "Rind", "fleisch"]);
        let positions: Vec<i32> = out.iter().map(|token| token.position).collect();
        assert_eq!(positions, [3, 3, 3]);
        let starts: Vec<usize> = out.iter().map(|token| token.start_offset).collect();
        let ends: Vec<usize> = out.iter().map(|token| token.end_offset).collect();
        assert_eq!(starts, [10, 10, 10]);
        assert_eq!(ends, [21, 21, 21]);
        let types: Vec<&str> = out.iter().map(|token| token.token_type.as_str()).collect();
        assert_eq!(types, ["word", "subword", "subword"]);
    }
}
