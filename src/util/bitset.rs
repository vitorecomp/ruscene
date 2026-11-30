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
}
