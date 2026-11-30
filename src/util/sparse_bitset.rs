//! A sparse fixed-size bitset, a port of Lucene's
//! `org.apache.lucene.util.SparseFixedBitSet`.
//!
//! The index space is divided into fixed 1024-bit blocks; a block is allocated
//! only once a bit inside it is set, so a set with few bits spread over a wide
//! range stays cheap. This is the shape Lucene uses for things like the
//! non-competitive docs of a query.

/// Number of bits in one block.
const BLOCK_BITS: usize = 1024;
/// Number of 64-bit words in one block.
const BLOCK_WORDS: usize = BLOCK_BITS / 64;

/// A fixed-size bitset that only allocates blocks that contain set bits.
#[derive(Clone, Debug)]
pub struct SparseFixedBitSet {
    num_bits: usize,
    blocks: Vec<Option<[u64; BLOCK_WORDS]>>,
    count: usize,
}

impl SparseFixedBitSet {
    /// A new set able to hold `num_bits` bits, all clear.
    pub fn new(num_bits: usize) -> Self {
        let blocks = num_bits.div_ceil(BLOCK_BITS);
        SparseFixedBitSet {
            num_bits,
            blocks: vec![None; blocks],
            count: 0,
        }
    }

    /// The number of bits the set can hold.
    pub fn len(&self) -> usize {
        self.num_bits
    }

    /// Whether the set can hold no bits.
    pub fn is_empty(&self) -> bool {
        self.num_bits == 0
    }

    /// The number of set bits.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Whether bit `index` is set.
    ///
    /// # Panics
    ///
    /// Panics when `index >= len()`.
    pub fn get(&self, index: usize) -> bool {
        assert!(index < self.num_bits, "index out of range");
        let (block, word, bit) = split(index);
        self.blocks[block].is_some_and(|words| words[word] & (1u64 << bit) != 0)
    }

    /// Sets bit `index`.
    ///
    /// # Panics
    ///
    /// Panics when `index >= len()`.
    pub fn set(&mut self, index: usize) {
        assert!(index < self.num_bits, "index out of range");
        let (block, word, bit) = split(index);
        let words = self.blocks[block].get_or_insert([0u64; BLOCK_WORDS]);
        if words[word] & (1u64 << bit) == 0 {
            words[word] |= 1u64 << bit;
            self.count += 1;
        }
    }

    /// Clears bit `index`, freeing its block when the block becomes empty.
    ///
    /// # Panics
    ///
    /// Panics when `index >= len()`.
    pub fn clear(&mut self, index: usize) {
        assert!(index < self.num_bits, "index out of range");
        let (block, word, bit) = split(index);
        let Some(words) = self.blocks[block].as_mut() else {
            return;
        };
        if words[word] & (1u64 << bit) != 0 {
            words[word] &= !(1u64 << bit);
            self.count -= 1;
            if words.iter().all(|word| *word == 0) {
                self.blocks[block] = None;
            }
        }
    }

    /// Clears every bit.
    pub fn clear_all(&mut self) {
        self.blocks.iter_mut().for_each(|block| *block = None);
        self.count = 0;
    }

    /// The first set bit at or after `from`, or `None`.
    pub fn next_set_bit(&self, from: usize) -> Option<usize> {
        if from >= self.num_bits {
            return None;
        }
        let first_block = from / BLOCK_BITS;
        let within = from % BLOCK_BITS;
        for block in first_block..self.blocks.len() {
            let Some(words) = &self.blocks[block] else {
                continue;
            };
            let start_word = if block == first_block { within / 64 } else { 0 };
            let start_bit = if block == first_block {
                (within % 64) as u32
            } else {
                0
            };
            for (word, word_bits) in words.iter().enumerate().skip(start_word) {
                let mask = if word == start_word {
                    !0u64 << start_bit
                } else {
                    !0u64
                };
                let bits = word_bits & mask;
                if bits != 0 {
                    let index = block * BLOCK_BITS + word * 64 + bits.trailing_zeros() as usize;
                    return (index < self.num_bits).then_some(index);
                }
            }
        }
        None
    }
}

/// Splits a bit index into `(block, word, bit)`.
fn split(index: usize) -> (usize, usize, u32) {
    (
        index / BLOCK_BITS,
        (index % BLOCK_BITS) / 64,
        (index % 64) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_and_count() {
        let mut set = SparseFixedBitSet::new(5000);
        assert_eq!(set.count(), 0);
        set.set(0);
        set.set(63);
        set.set(64);
        set.set(4999);
        assert!(set.get(0) && set.get(63) && set.get(64) && set.get(4999));
        assert!(!set.get(1) && !set.get(500));
        assert_eq!(set.count(), 4);
    }

    #[test]
    fn clear_frees_blocks() {
        let mut set = SparseFixedBitSet::new(4096);
        set.set(2000);
        set.set(2001);
        assert_eq!(set.count(), 2);
        set.clear(2000);
        set.clear(2001);
        assert_eq!(set.count(), 0);
        // Clearing a bit in an unallocated block is a no-op.
        set.clear(3000);
        assert_eq!(set.count(), 0);
    }

    #[test]
    fn next_set_bit_skips_across_blocks() {
        let mut set = SparseFixedBitSet::new(5000);
        for index in [5, 1024, 1025, 4980] {
            set.set(index);
        }
        assert_eq!(set.next_set_bit(0), Some(5));
        assert_eq!(set.next_set_bit(5), Some(5));
        assert_eq!(set.next_set_bit(6), Some(1024));
        assert_eq!(set.next_set_bit(1025), Some(1025));
        assert_eq!(set.next_set_bit(1026), Some(4980));
        assert_eq!(set.next_set_bit(4981), None);
        assert_eq!(set.next_set_bit(5000), None);
    }

    #[test]
    fn clear_all_resets() {
        let mut set = SparseFixedBitSet::new(2048);
        set.set(10);
        set.set(2000);
        set.clear_all();
        assert_eq!(set.count(), 0);
        assert_eq!(set.next_set_bit(0), None);
    }

    #[test]
    fn handles_partial_final_block() {
        let mut set = SparseFixedBitSet::new(70);
        set.set(64);
        set.set(69);
        assert_eq!(set.next_set_bit(0), Some(64));
        assert_eq!(set.next_set_bit(65), Some(69));
        assert_eq!(set.next_set_bit(70), None);
    }
}
