//! Streaming document iterators and doc-id sets, a port of the relevant subset
//! of Lucene's `org.apache.lucene.search.{DocIdSetIterator,DocIdSet,BitDocIdSet}`.
//!
//! These are the small, self-contained pieces the eventual streaming scorer
//! builds on: an ordered doc-id cursor and a bitset-backed set that yields one.

use crate::error::Result;
use crate::util::bitset::FixedBitSet;

/// Returned by a [`DocIdSetIterator`] once it is exhausted.
pub const NO_MORE_DOCS: i32 = i32::MAX;

/// Iterates doc ids in strictly increasing order.
///
/// Before the first [`next_doc`](DocIdSetIterator::next_doc) call,
/// [`doc_id`](DocIdSetIterator::doc_id) reports `-1`; afterwards it reports the
/// most recently returned id, and [`NO_MORE_DOCS`] once exhausted.
pub trait DocIdSetIterator {
    /// The current doc id, `-1` before the first call.
    fn doc_id(&self) -> i32;

    /// Advances to the next matching doc, or [`NO_MORE_DOCS`].
    fn next_doc(&mut self) -> Result<i32>;

    /// Advances to the first doc `>= target`, or [`NO_MORE_DOCS`].
    ///
    /// The default walks [`next_doc`](DocIdSetIterator::next_doc); implementations
    /// backed by a sparse structure should override it to skip.
    fn advance(&mut self, target: i32) -> Result<i32> {
        let mut doc = self.doc_id();
        while doc < target {
            doc = self.next_doc()?;
        }
        Ok(doc)
    }

    /// An estimate of the number of matching docs, or `0` when unknown.
    fn cost(&self) -> usize {
        0
    }
}

/// A set of doc ids that can produce a [`DocIdSetIterator`].
pub trait DocIdSet {
    /// A fresh iterator over the set.
    fn iterator(&self) -> Box<dyn DocIdSetIterator + '_>;

    /// An estimate of the number of doc ids in the set.
    fn cost(&self) -> usize {
        0
    }
}

/// Walks the set bits of a [`FixedBitSet`] as a [`DocIdSetIterator`].
#[derive(Clone, Debug)]
pub struct BitSetIterator<'a> {
    bits: &'a FixedBitSet,
    doc: i32,
}

impl<'a> BitSetIterator<'a> {
    /// Iterates the set bits of `bits`.
    pub fn new(bits: &'a FixedBitSet) -> Self {
        BitSetIterator { bits, doc: -1 }
    }
}

impl DocIdSetIterator for BitSetIterator<'_> {
    fn doc_id(&self) -> i32 {
        self.doc
    }

    fn next_doc(&mut self) -> Result<i32> {
        if self.doc == NO_MORE_DOCS {
            return Ok(NO_MORE_DOCS);
        }
        self.seek((self.doc + 1) as usize)
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        if self.doc == NO_MORE_DOCS || target <= self.doc {
            return Ok(self.doc);
        }
        self.seek(target as usize)
    }

    fn cost(&self) -> usize {
        self.bits.count()
    }
}

impl BitSetIterator<'_> {
    /// Positions on the first set bit at or after `from`.
    fn seek(&mut self, from: usize) -> Result<i32> {
        self.doc = match self.bits.next_set_bit(from) {
            Some(bit) => bit as i32,
            None => NO_MORE_DOCS,
        };
        Ok(self.doc)
    }
}

/// A [`DocIdSet`] backed by a [`FixedBitSet`].
#[derive(Clone, Debug)]
pub struct BitDocIdSet {
    bits: FixedBitSet,
}

impl BitDocIdSet {
    /// Wraps `bits`.
    pub fn new(bits: FixedBitSet) -> Self {
        BitDocIdSet { bits }
    }

    /// The underlying bitset.
    pub fn bits(&self) -> &FixedBitSet {
        &self.bits
    }

    /// Consumes the set, returning its bitset.
    pub fn into_bits(self) -> FixedBitSet {
        self.bits
    }

    /// The number of doc ids in the set.
    pub fn count(&self) -> usize {
        self.bits.count()
    }
}

impl DocIdSet for BitDocIdSet {
    fn iterator(&self) -> Box<dyn DocIdSetIterator + '_> {
        Box::new(BitSetIterator::new(&self.bits))
    }

    fn cost(&self) -> usize {
        self.bits.count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> FixedBitSet {
        let mut bits = FixedBitSet::new(16);
        for bit in [1, 3, 4, 10] {
            bits.set(bit);
        }
        bits
    }

    #[test]
    fn iterator_walks_set_bits_in_order() {
        let bits = sample();
        let mut iterator = BitSetIterator::new(&bits);
        assert_eq!(iterator.doc_id(), -1);
        assert_eq!(iterator.next_doc().unwrap(), 1);
        assert_eq!(iterator.doc_id(), 1);
        assert_eq!(iterator.next_doc().unwrap(), 3);
        assert_eq!(iterator.next_doc().unwrap(), 4);
        assert_eq!(iterator.next_doc().unwrap(), 10);
        assert_eq!(iterator.next_doc().unwrap(), NO_MORE_DOCS);
        // Exhausted iterators stay exhausted.
        assert_eq!(iterator.next_doc().unwrap(), NO_MORE_DOCS);
        assert_eq!(iterator.doc_id(), NO_MORE_DOCS);
    }

    #[test]
    fn advance_skips_ahead() {
        let bits = sample();
        let mut iterator = BitSetIterator::new(&bits);
        assert_eq!(iterator.advance(2).unwrap(), 3);
        assert_eq!(iterator.advance(4).unwrap(), 4);
        // Advancing to an already-passed target keeps the current doc.
        assert_eq!(iterator.advance(4).unwrap(), 4);
        assert_eq!(iterator.advance(5).unwrap(), 10);
        assert_eq!(iterator.advance(11).unwrap(), NO_MORE_DOCS);
        assert_eq!(iterator.advance(11).unwrap(), NO_MORE_DOCS);
    }

    #[test]
    fn empty_and_full_sets() {
        let empty = FixedBitSet::new(8);
        let mut iterator = BitSetIterator::new(&empty);
        assert_eq!(iterator.next_doc().unwrap(), NO_MORE_DOCS);

        let mut full = FixedBitSet::new(4);
        full.set_range(0, 4);
        let mut iterator = BitSetIterator::new(&full);
        assert_eq!(iterator.next_doc().unwrap(), 0);
        assert_eq!(iterator.advance(2).unwrap(), 2);
        assert_eq!(iterator.next_doc().unwrap(), 3);
        assert_eq!(iterator.next_doc().unwrap(), NO_MORE_DOCS);
    }

    #[test]
    fn bit_doc_id_set_iterates_and_reports_cost() {
        let set = BitDocIdSet::new(sample());
        assert_eq!(set.count(), 4);
        assert_eq!(set.cost(), 4);
        let collected = {
            let mut collected = Vec::new();
            let mut iterator = set.iterator();
            loop {
                let doc = iterator.next_doc().unwrap();
                if doc == NO_MORE_DOCS {
                    break;
                }
                collected.push(doc);
            }
            collected
        };
        assert_eq!(collected, vec![1, 3, 4, 10]);
        assert_eq!(set.into_bits().count(), 4);
    }
}
