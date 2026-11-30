//! An ordered sequence of integers, Lucene's `org.apache.lucene.util.IntsRef`.
//!
//! `IntsRef` is the value type Lucene uses to name automaton and FST inputs: a
//! view over an `i32` buffer, `ints[offset..offset + length]`. Two references
//! compare by their referenced values, lexicographically.

use std::cmp::Ordering;

/// A view over an integer slice, `ints[offset..offset + length]`.
#[derive(Clone, Debug)]
pub struct IntsRef {
    ints: Vec<i32>,
    offset: usize,
    length: usize,
}

impl IntsRef {
    /// Wraps the whole of `ints`.
    pub fn new(ints: Vec<i32>) -> Self {
        let length = ints.len();
        IntsRef {
            ints,
            offset: 0,
            length,
        }
    }

    /// Builds a view over `ints[offset..offset + length]`.
    ///
    /// # Panics
    ///
    /// Panics when the view exceeds the buffer.
    pub fn with_offset(ints: Vec<i32>, offset: usize, length: usize) -> Self {
        assert!(offset + length <= ints.len(), "ints ref view out of range");
        IntsRef {
            ints,
            offset,
            length,
        }
    }

    /// The number of values.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Whether there are no values.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// The referenced values.
    pub fn as_slice(&self) -> &[i32] {
        &self.ints[self.offset..self.offset + self.length]
    }

    /// The value at `index`, if in range.
    pub fn get(&self, index: usize) -> Option<i32> {
        self.as_slice().get(index).copied()
    }
}

impl PartialEq for IntsRef {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for IntsRef {}

impl PartialOrd for IntsRef {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for IntsRef {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_slice().cmp(other.as_slice())
    }
}

/// Builds an [`IntsRef`] one value at a time.
#[derive(Clone, Debug, Default)]
pub struct IntsRefBuilder {
    ints: Vec<i32>,
}

impl IntsRefBuilder {
    /// A new, empty builder.
    pub fn new() -> Self {
        IntsRefBuilder::default()
    }

    /// Removes every value.
    pub fn clear(&mut self) {
        self.ints.clear();
    }

    /// Appends one value.
    pub fn append(&mut self, value: i32) {
        self.ints.push(value);
    }

    /// The number of appended values.
    pub fn len(&self) -> usize {
        self.ints.len()
    }

    /// Whether no value was appended.
    pub fn is_empty(&self) -> bool {
        self.ints.is_empty()
    }

    /// Shortens the sequence to `length` values.
    pub fn set_length(&mut self, length: usize) {
        self.ints.truncate(length);
    }

    /// The value at `index`, if in range.
    pub fn get(&self, index: usize) -> Option<i32> {
        self.ints.get(index).copied()
    }

    /// Copies the accumulated values into an [`IntsRef`].
    pub fn to_ints_ref(&self) -> IntsRef {
        IntsRef::new(self.ints.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_a_slice() {
        let reference = IntsRef::with_offset(vec![9, 1, 2, 8], 1, 2);
        assert_eq!(reference.as_slice(), &[1, 2]);
        assert_eq!(reference.len(), 2);
        assert_eq!(reference.get(1), Some(2));
        assert_eq!(reference.get(5), None);
    }

    #[test]
    fn equality_ignores_the_surrounding_buffer() {
        let a = IntsRef::with_offset(vec![0, 1, 2, 0], 1, 2);
        let b = IntsRef::new(vec![1, 2]);
        assert_eq!(a, b);
    }

    #[test]
    fn orders_lexicographically() {
        let a = IntsRef::new(vec![1, 2]);
        let b = IntsRef::new(vec![1, 3]);
        let c = IntsRef::new(vec![1, 2, 0]);
        assert!(a < b);
        // A proper prefix sorts before the longer sequence.
        assert!(a < c);
    }

    #[test]
    fn builder_accumulates_and_truncates() {
        let mut builder = IntsRefBuilder::new();
        builder.append(3);
        builder.append(5);
        builder.append(7);
        assert_eq!(builder.len(), 3);
        builder.set_length(2);
        assert_eq!(builder.to_ints_ref().as_slice(), &[3, 5]);
        builder.clear();
        assert!(builder.is_empty());
    }
}
