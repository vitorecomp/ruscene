//! A view over a sequence of characters, Lucene's
//! `org.apache.lucene.util.CharsRef`.
//!
//! `CharsRef` names a term as an owned character buffer plus an
//! `[offset, offset + length)` window into it. Two references compare by their
//! referenced characters, lexicographically.

use std::cmp::Ordering;

/// A view over a character slice, `chars[offset..offset + length]`.
#[derive(Clone, Debug)]
pub struct CharsRef {
    chars: Vec<char>,
    offset: usize,
    length: usize,
}

impl CharsRef {
    /// Wraps the whole of `chars`.
    pub fn new(chars: Vec<char>) -> Self {
        let length = chars.len();
        CharsRef {
            chars,
            offset: 0,
            length,
        }
    }

    /// Builds a view over `chars[offset..offset + length]`.
    ///
    /// # Panics
    ///
    /// Panics when the view exceeds the buffer.
    pub fn with_offset(chars: Vec<char>, offset: usize, length: usize) -> Self {
        assert!(
            offset + length <= chars.len(),
            "chars ref view out of range"
        );
        CharsRef {
            chars,
            offset,
            length,
        }
    }

    /// The number of characters.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Whether there are no characters.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// The referenced characters.
    pub fn as_slice(&self) -> &[char] {
        &self.chars[self.offset..self.offset + self.length]
    }

    /// The referenced characters as an owned string.
    pub fn as_string(&self) -> String {
        self.as_slice().iter().collect()
    }
}

impl PartialEq for CharsRef {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for CharsRef {}

impl PartialOrd for CharsRef {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CharsRef {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_slice().cmp(other.as_slice())
    }
}

impl std::fmt::Display for CharsRef {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for ch in self.as_slice() {
            formatter.write_str(&ch.to_string())?;
        }
        Ok(())
    }
}

/// Builds a [`CharsRef`] one character (or string) at a time.
#[derive(Clone, Debug, Default)]
pub struct CharsRefBuilder {
    chars: Vec<char>,
}

impl CharsRefBuilder {
    /// A new, empty builder.
    pub fn new() -> Self {
        CharsRefBuilder::default()
    }

    /// Removes every character.
    pub fn clear(&mut self) {
        self.chars.clear();
    }

    /// Appends one character.
    pub fn append_char(&mut self, ch: char) {
        self.chars.push(ch);
    }

    /// Appends every character of `text`.
    pub fn append(&mut self, text: &str) {
        self.chars.extend(text.chars());
    }

    /// The number of appended characters.
    pub fn len(&self) -> usize {
        self.chars.len()
    }

    /// Whether nothing was appended.
    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    /// Shortens the sequence to `length` characters.
    pub fn set_length(&mut self, length: usize) {
        self.chars.truncate(length);
    }

    /// The character at `index`, if in range.
    pub fn char_at(&self, index: usize) -> Option<char> {
        self.chars.get(index).copied()
    }

    /// Copies the accumulated characters into a [`CharsRef`].
    pub fn to_chars_ref(&self) -> CharsRef {
        CharsRef::new(self.chars.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_a_slice() {
        let reference = CharsRef::with_offset("xfoxx".chars().collect(), 1, 3);
        assert_eq!(reference.as_slice(), &['f', 'o', 'x']);
        assert_eq!(reference.len(), 3);
        assert_eq!(reference.as_string(), "fox");
    }

    #[test]
    fn equality_ignores_the_surrounding_buffer() {
        let a = CharsRef::with_offset("zfox".chars().collect(), 1, 3);
        let b = CharsRef::new("fox".chars().collect());
        assert_eq!(a, b);
        assert_eq!(a.to_string(), "fox");
    }

    #[test]
    fn orders_lexicographically() {
        let a = CharsRef::new("ab".chars().collect());
        let b = CharsRef::new("ac".chars().collect());
        let c = CharsRef::new("abc".chars().collect());
        assert!(a < b);
        // A proper prefix sorts before the longer sequence.
        assert!(a < c);
    }

    #[test]
    fn builder_accumulates_and_truncates() {
        let mut builder = CharsRefBuilder::new();
        builder.append("fo");
        builder.append_char('x');
        builder.append("bar");
        assert_eq!(builder.len(), 6);
        builder.set_length(3);
        assert_eq!(builder.to_chars_ref().as_string(), "fox");
        builder.clear();
        assert!(builder.is_empty());
    }
}
