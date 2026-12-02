//! Fixed size bit sets, Lucene's `FixedBitSet`.
//!
//! Bits are stored in little-endian order within each `u64`, i.e. bit `i` lives
//! in word `i / 64` at shift `i % 64`.

/// A bit set with a fixed number of addressable bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedBitSet {
    words: Vec<u64>,
    num_bits: usize,
}

impl FixedBitSet {
    /// Creates a bit set able to hold `num_bits` bits, all cleared.
    pub fn new(num_bits: usize) -> Self {
        let num_words = num_bits.div_ceil(64);
        FixedBitSet {
            words: vec![0; num_words],
            num_bits,
        }
    }

    /// The number of addressable bits.
    pub fn len(&self) -> usize {
        self.num_bits
    }

    /// Whether the set addresses zero bits.
    pub fn is_empty(&self) -> bool {
        self.num_bits == 0
    }

    /// The number of 64-bit words needed to hold `num_bits` bits, Lucene's
    /// `FixedBitSet.bits2words`.
    pub fn bits2words(num_bits: usize) -> usize {
        num_bits.div_ceil(64)
    }

    /// The backing words, least-significant bit of bit `i` first.
    pub fn words(&self) -> &[u64] {
        &self.words
    }

    /// Returns whether bit `index` is set.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn get(&self, index: usize) -> bool {
        assert!(index < self.num_bits, "bit index {index} out of range");
        (self.words[index / 64] >> (index % 64)) & 1 == 1
    }

    /// Sets bit `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn set(&mut self, index: usize) {
        assert!(index < self.num_bits, "bit index {index} out of range");
        self.words[index / 64] |= 1u64 << (index % 64);
    }

    /// Clears bit `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn clear(&mut self, index: usize) {
        assert!(index < self.num_bits, "bit index {index} out of range");
        self.words[index / 64] &= !(1u64 << (index % 64));
    }

    /// Clears every bit.
    pub fn clear_all(&mut self) {
        self.words.fill(0);
    }

    /// The number of set bits.
    pub fn count(&self) -> usize {
        self.words
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    /// Returns the first set bit at or after `index`, if any.
    pub fn next_set_bit(&self, index: usize) -> Option<usize> {
        if index >= self.num_bits {
            return None;
        }
        let mut word_index = index / 64;
        let mut word = self.words[word_index] & (!0u64 << (index % 64));
        loop {
            if word != 0 {
                let bit = word_index * 64 + word.trailing_zeros() as usize;
                return (bit < self.num_bits).then_some(bit);
            }
            word_index += 1;
            if word_index >= self.words.len() {
                return None;
            }
            word = self.words[word_index];
        }
    }

    /// Sets every bit that is set in `other`.
    ///
    /// # Panics
    ///
    /// Panics if the two sets have different lengths.
    pub fn union_with(&mut self, other: &FixedBitSet) {
        assert_eq!(self.num_bits, other.num_bits, "bit set length mismatch");
        for (dst, src) in self.words.iter_mut().zip(&other.words) {
            *dst |= *src;
        }
    }

    /// Keeps only the bits that are also set in `other`.
    ///
    /// # Panics
    ///
    /// Panics if the two sets have different lengths.
    pub fn and_with(&mut self, other: &FixedBitSet) {
        assert_eq!(self.num_bits, other.num_bits, "bit set length mismatch");
        for (dst, src) in self.words.iter_mut().zip(&other.words) {
            *dst &= *src;
        }
    }

    /// Clears every bit that is set in `other`.
    ///
    /// # Panics
    ///
    /// Panics if the two sets have different lengths.
    pub fn and_not_with(&mut self, other: &FixedBitSet) {
        assert_eq!(self.num_bits, other.num_bits, "bit set length mismatch");
        for (dst, src) in self.words.iter_mut().zip(&other.words) {
            *dst &= !*src;
        }
    }

    /// The number of bits set in both this set and `other`.
    ///
    /// # Panics
    ///
    /// Panics if the two sets have different lengths.
    pub fn intersection_count(&self, other: &FixedBitSet) -> usize {
        assert_eq!(self.num_bits, other.num_bits, "bit set length mismatch");
        self.words
            .iter()
            .zip(&other.words)
            .map(|(a, b)| (a & b).count_ones() as usize)
            .sum()
    }

    /// Returns the first set bit at or before `index`, if any.
    ///
    /// `index` is clamped to the last addressable bit, so it may sit past the
    /// end of the set.
    pub fn prev_set_bit(&self, index: usize) -> Option<usize> {
        if self.num_bits == 0 {
            return None;
        }
        let start = index.min(self.num_bits - 1);
        let mut word_index = start / 64;
        let mut word = self.words[word_index] & (!0u64 >> (63 - (start % 64)));
        loop {
            if word != 0 {
                let bit = word_index * 64 + (63 - word.leading_zeros() as usize);
                return Some(bit);
            }
            if word_index == 0 {
                return None;
            }
            word_index -= 1;
            word = self.words[word_index];
        }
    }

    /// Returns the first clear bit in `[index, upper_bound)`.
    ///
    /// Returns `upper_bound` when every bit in the range is set. The bounds are
    /// clamped so the range never reaches past the last addressable bit.
    pub fn next_clear_bit(&self, index: usize, upper_bound: usize) -> usize {
        let end = upper_bound.min(self.num_bits);
        let mut cursor = index;
        while cursor < end {
            if !self.get(cursor) {
                return cursor;
            }
            cursor += 1;
        }
        upper_bound
    }

    /// Sets every bit in the half-open range `[from, to)`.
    ///
    /// `to` is clamped to the number of bits; nothing happens when
    /// `from >= to`.
    pub fn set_range(&mut self, from: usize, to: usize) {
        let end = to.min(self.num_bits);
        if from >= end {
            return;
        }
        for index in from..end {
            self.set(index);
        }
    }

    /// Clears every bit in the half-open range `[from, to)`.
    ///
    /// `to` is clamped to the number of bits; nothing happens when
    /// `from >= to`.
    pub fn clear_range(&mut self, from: usize, to: usize) {
        let end = to.min(self.num_bits);
        if from >= end {
            return;
        }
        for index in from..end {
            self.clear(index);
        }
    }

    /// Inverts bit `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn flip(&mut self, index: usize) {
        assert!(index < self.num_bits, "bit index {index} out of range");
        self.words[index / 64] ^= 1u64 << (index % 64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_clear() {
        let mut bits = FixedBitSet::new(130);
        assert!(!bits.get(0));
        bits.set(0);
        bits.set(64);
        bits.set(129);
        assert!(bits.get(0));
        assert!(bits.get(64));
        assert!(bits.get(129));
        assert_eq!(bits.count(), 3);
        bits.clear(64);
        assert!(!bits.get(64));
        assert_eq!(bits.count(), 2);
    }

    #[test]
    fn next_set_bit_walks() {
        let mut bits = FixedBitSet::new(200);
        for index in [0, 5, 63, 64, 199] {
            bits.set(index);
        }
        let mut found = Vec::new();
        let mut cursor = 0;
        while let Some(index) = bits.next_set_bit(cursor) {
            found.push(index);
            cursor = index + 1;
        }
        assert_eq!(found, vec![0, 5, 63, 64, 199]);
        assert_eq!(bits.next_set_bit(200), None);
    }

    #[test]
    fn union() {
        let mut a = FixedBitSet::new(10);
        let mut b = FixedBitSet::new(10);
        a.set(1);
        b.set(2);
        a.union_with(&b);
        assert!(a.get(1) && a.get(2));
        assert_eq!(a.count(), 2);
    }

    #[test]
    fn set_algebra() {
        let mut a = FixedBitSet::new(10);
        let mut b = FixedBitSet::new(10);
        a.set(1);
        a.set(3);
        b.set(3);
        b.set(4);

        let mut intersection = a.clone();
        intersection.and_with(&b);
        assert!(intersection.get(3) && !intersection.get(1) && !intersection.get(4));
        assert_eq!(intersection.count(), 1);

        let mut difference = a.clone();
        difference.and_not_with(&b);
        assert!(difference.get(1) && !difference.get(3));
        assert_eq!(difference.count(), 1);

        assert_eq!(a.intersection_count(&b), 1);
        assert_eq!(a.intersection_count(&FixedBitSet::new(10)), 0);
    }

    #[test]
    fn prev_set_bit_walks_backwards() {
        let mut bits = FixedBitSet::new(200);
        for index in [0, 5, 63, 64, 199] {
            bits.set(index);
        }
        assert_eq!(bits.prev_set_bit(0), Some(0));
        assert_eq!(bits.prev_set_bit(6), Some(5));
        assert_eq!(bits.prev_set_bit(100), Some(64));
        // `index` past the end clamps to the last addressable bit.
        assert_eq!(bits.prev_set_bit(5000), Some(199));

        let none = FixedBitSet::new(0);
        assert_eq!(none.prev_set_bit(0), None);

        let mut sparse = FixedBitSet::new(10);
        sparse.set(7);
        assert_eq!(sparse.prev_set_bit(6), None);
    }

    #[test]
    fn next_clear_bit_respects_upper_bound() {
        let mut bits = FixedBitSet::new(10);
        bits.set_range(2, 5);
        assert_eq!(bits.next_clear_bit(0, 10), 0);
        assert_eq!(bits.next_clear_bit(2, 10), 5);
        // The upper bound is clamped to the set length.
        assert_eq!(bits.next_clear_bit(5, 99), 5);

        // A fully set range reports the upper bound.
        let mut full = FixedBitSet::new(4);
        full.set_range(0, 4);
        assert_eq!(full.next_clear_bit(0, 4), 4);
    }

    #[test]
    fn range_set_clear_and_flip() {
        let mut bits = FixedBitSet::new(12);
        bits.set_range(3, 8);
        assert_eq!(bits.count(), 5);
        bits.clear_range(5, 7);
        assert_eq!(bits.count(), 3);
        assert!(bits.get(3) && bits.get(4) && bits.get(7));
        assert!(!bits.get(5) && !bits.get(6));

        bits.flip(3);
        bits.flip(9);
        assert!(!bits.get(3));
        assert!(bits.get(9));
        assert_eq!(bits.count(), 3);

        // Empty and out-of-range ranges are no-ops.
        bits.set_range(8, 4);
        bits.set_range(20, 30);
        bits.clear_range(20, 30);
        assert_eq!(bits.count(), 3);
    }
}
