//! Dictionary sources for the suggesters, Lucene's suggest `InputIterator`.
//!
//! A suggester is built from a stream of `(term, weight, payload, contexts)`
//! entries. Lucene models that stream as a cursor-style `InputIterator` whose
//! `next()` returns a `BytesRef` and whose `weight()`/`payload()`/`contexts()`
//! accessors describe the entry just returned. Here the entry travels whole as
//! an [`InputEntry`], which keeps the trait free of the borrow the Java version
//! needs and makes the streaming wrappers straightforward to write.

use std::collections::BTreeSet;
use std::fmt;

use crate::error::Result;

/// One dictionary entry, Lucene's `next()`/`weight()`/`payload()`/`contexts()`
/// cursor position.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputEntry {
    /// The suggestion's surface form.
    pub term: String,
    /// The suggestion's weight; higher numbers mean better suggestions.
    pub weight: i64,
    /// An arbitrary byte string recorded with the suggestion, if any.
    pub payload: Option<Vec<u8>>,
    /// Contexts the suggestion can be filtered by, if any.
    pub contexts: Option<BTreeSet<String>>,
}

impl InputEntry {
    /// Creates an entry with a term and weight and no payload or contexts.
    pub fn new(term: impl Into<String>, weight: i64) -> Self {
        InputEntry {
            term: term.into(),
            weight,
            payload: None,
            contexts: None,
        }
    }

    /// Attaches a payload.
    pub fn with_payload(mut self, payload: impl Into<Vec<u8>>) -> Self {
        self.payload = Some(payload.into());
        self
    }

    /// Attaches a context set.
    pub fn with_contexts<I, S>(mut self, contexts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.contexts = Some(contexts.into_iter().map(Into::into).collect());
        self
    }
}

/// Enumerates term, weight, payload and context entries for a suggester,
/// Lucene's `InputIterator`.
pub trait InputIterator: fmt::Debug {
    /// The next entry, or `None` once the source is exhausted.
    fn next(&mut self) -> Result<Option<InputEntry>>;

    /// Whether entries from this iterator carry payloads.
    fn has_payloads(&self) -> bool;

    /// Whether entries from this iterator carry contexts.
    fn has_contexts(&self) -> bool;

    /// Collects every remaining entry.
    fn collect_entries(&mut self) -> Result<Vec<InputEntry>> {
        let mut entries = Vec::new();
        while let Some(entry) = self.next()? {
            entries.push(entry);
        }
        Ok(entries)
    }
}

/// An iterator over no entries at all, Lucene's `InputIterator.EMPTY`.
#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyInputIterator;

impl EmptyInputIterator {
    /// Creates the empty iterator.
    pub const fn new() -> Self {
        EmptyInputIterator
    }
}

impl InputIterator for EmptyInputIterator {
    fn next(&mut self) -> Result<Option<InputEntry>> {
        Ok(None)
    }

    fn has_payloads(&self) -> bool {
        false
    }

    fn has_contexts(&self) -> bool {
        false
    }
}

/// Presents a list of terms as a suggester source, Lucene's
/// `InputIteratorWrapper`.
///
/// Every weight is `1` and no payloads or contexts are attached.
#[derive(Clone, Debug)]
pub struct InputIteratorWrapper {
    terms: std::vec::IntoIter<String>,
}

impl InputIteratorWrapper {
    /// Wraps `terms`.
    pub fn new<I, S>(terms: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        InputIteratorWrapper {
            terms: terms
                .into_iter()
                .map(Into::into)
                .collect::<Vec<_>>()
                .into_iter(),
        }
    }
}

impl InputIterator for InputIteratorWrapper {
    fn next(&mut self) -> Result<Option<InputEntry>> {
        Ok(self.terms.next().map(|term| InputEntry::new(term, 1)))
    }

    fn has_payloads(&self) -> bool {
        false
    }

    fn has_contexts(&self) -> bool {
        false
    }
}

/// Buffers another iterator's entries, Lucene's `BufferedInputIterator`.
///
/// The entries are held in memory so a wrapper can reorder or replay them;
/// [`entries`](BufferedInputIterator::entries) exposes them for inspection.
#[derive(Clone, Debug)]
pub struct BufferedInputIterator {
    entries: Vec<InputEntry>,
    cursor: usize,
    has_payloads: bool,
    has_contexts: bool,
}

impl BufferedInputIterator {
    /// Drains `source` into a buffer.
    pub fn new(source: &mut dyn InputIterator) -> Result<Self> {
        let has_payloads = source.has_payloads();
        let has_contexts = source.has_contexts();
        Ok(BufferedInputIterator {
            entries: source.collect_entries()?,
            cursor: 0,
            has_payloads,
            has_contexts,
        })
    }

    /// Buffers `entries` directly.
    ///
    /// `has_payloads` and `has_contexts` default to whether any entry carries
    /// one, since a buffer has no upstream to ask.
    pub fn from_entries(entries: Vec<InputEntry>) -> Self {
        let has_payloads = entries.iter().any(|entry| entry.payload.is_some());
        let has_contexts = entries.iter().any(|entry| entry.contexts.is_some());
        BufferedInputIterator {
            entries,
            cursor: 0,
            has_payloads,
            has_contexts,
        }
    }

    /// The buffered entries.
    pub fn entries(&self) -> &[InputEntry] {
        &self.entries
    }

    /// How many entries were buffered.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing was buffered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl InputIterator for BufferedInputIterator {
    fn next(&mut self) -> Result<Option<InputEntry>> {
        let entry = self.entries.get(self.cursor).cloned();
        if entry.is_some() {
            self.cursor += 1;
        }
        Ok(entry)
    }

    fn has_payloads(&self) -> bool {
        self.has_payloads
    }

    fn has_contexts(&self) -> bool {
        self.has_contexts
    }
}

/// Buffers another iterator's entries and yields them in sorted order, Lucene's
/// `SortedInputIterator`.
///
/// Lucene sorts through its `OfflineSorter`, spilling to temporary files; a
/// ruscene dictionary is small enough to sort in memory, which is the one
/// divergence. The order is Lucene's: term ascending, ties broken by weight
/// ascending. Duplicate terms are kept, not merged — suggesters that need one
/// entry per term collapse them when they aggregate weights.
#[derive(Clone, Debug)]
pub struct SortedInputIterator {
    entries: Vec<InputEntry>,
    cursor: usize,
    has_payloads: bool,
    has_contexts: bool,
}

impl SortedInputIterator {
    /// Buffers and sorts `source`.
    pub fn new(source: &mut dyn InputIterator) -> Result<Self> {
        let has_payloads = source.has_payloads();
        let has_contexts = source.has_contexts();
        let mut entries = source.collect_entries()?;
        sort_entries(&mut entries);
        Ok(SortedInputIterator {
            entries,
            cursor: 0,
            has_payloads,
            has_contexts,
        })
    }

    /// Sorts `entries` into Lucene's order: term ascending, then weight.
    pub fn from_entries(mut entries: Vec<InputEntry>) -> Self {
        let has_payloads = entries.iter().any(|entry| entry.payload.is_some());
        let has_contexts = entries.iter().any(|entry| entry.contexts.is_some());
        sort_entries(&mut entries);
        SortedInputIterator {
            entries,
            cursor: 0,
            has_payloads,
            has_contexts,
        }
    }

    /// The sorted entries.
    pub fn entries(&self) -> &[InputEntry] {
        &self.entries
    }
}

fn sort_entries(entries: &mut [InputEntry]) {
    entries.sort_by(|left, right| {
        left.term
            .as_bytes()
            .cmp(right.term.as_bytes())
            .then_with(|| left.weight.cmp(&right.weight))
    });
}

impl InputIterator for SortedInputIterator {
    fn next(&mut self) -> Result<Option<InputEntry>> {
        let entry = self.entries.get(self.cursor).cloned();
        if entry.is_some() {
            self.cursor += 1;
        }
        Ok(entry)
    }

    fn has_payloads(&self) -> bool {
        self.has_payloads
    }

    fn has_contexts(&self) -> bool {
        self.has_contexts
    }
}

/// Buffers another iterator's entries and yields them in a random order, Lucene's
/// `UnsortedInputIterator`.
///
/// Lucene shuffles with an unseeded `java.util.Random`, which makes a failing
/// run hard to reproduce; ruscene shuffles deterministically from a seed (a
/// fixed default, or [`with_seed`](UnsortedInputIterator::with_seed)) so a test
/// that depends on order fails the same way every time.
#[derive(Clone, Debug)]
pub struct UnsortedInputIterator {
    entries: Vec<InputEntry>,
    cursor: usize,
    has_payloads: bool,
    has_contexts: bool,
}

impl UnsortedInputIterator {
    /// The seed used when none is given, an arbitrary odd constant.
    pub const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

    /// Buffers and shuffles `source` with the default seed.
    pub fn new(source: &mut dyn InputIterator) -> Result<Self> {
        Self::with_seed(source, Self::DEFAULT_SEED)
    }

    /// Buffers and shuffles `source` with an explicit seed.
    pub fn with_seed(source: &mut dyn InputIterator, seed: u64) -> Result<Self> {
        let has_payloads = source.has_payloads();
        let has_contexts = source.has_contexts();
        let mut entries = source.collect_entries()?;
        shuffle(&mut entries, seed);
        Ok(UnsortedInputIterator {
            entries,
            cursor: 0,
            has_payloads,
            has_contexts,
        })
    }

    /// The shuffled entries.
    pub fn entries(&self) -> &[InputEntry] {
        &self.entries
    }
}

/// A Fisher–Yates shuffle driven by an xorshift64 generator.
fn shuffle(entries: &mut [InputEntry], seed: u64) {
    let mut state = seed | 1;
    for i in (1..entries.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state % (i as u64 + 1)) as usize;
        entries.swap(i, j);
    }
}

impl InputIterator for UnsortedInputIterator {
    fn next(&mut self) -> Result<Option<InputEntry>> {
        let entry = self.entries.get(self.cursor).cloned();
        if entry.is_some() {
            self.cursor += 1;
        }
        Ok(entry)
    }

    fn has_payloads(&self) -> bool {
        self.has_payloads
    }

    fn has_contexts(&self) -> bool {
        self.has_contexts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms() -> Vec<&'static str> {
        vec!["banana", "apricot", "cherry", "apple"]
    }

    #[test]
    fn empty_yields_nothing() {
        let mut empty = EmptyInputIterator::new();
        assert!(empty.next().unwrap().is_none());
        assert!(!empty.has_payloads());
        assert!(!empty.has_contexts());
    }

    #[test]
    fn wrapper_weights_every_term_by_one() {
        let mut wrapper = InputIteratorWrapper::new(terms());
        let entries = wrapper.collect_entries().unwrap();
        assert_eq!(entries.len(), 4);
        assert!(entries.iter().all(|entry| entry.weight == 1));
        assert!(entries.iter().all(|entry| entry.payload.is_none()));
        assert!(!wrapper.has_payloads());
        assert_eq!(entries[0].term, "banana");
    }

    #[test]
    fn buffered_preserves_order_and_flags() {
        let mut source = InputIteratorWrapper::new(terms());
        let mut buffered = BufferedInputIterator::new(&mut source).unwrap();
        assert_eq!(buffered.len(), 4);
        assert!(!buffered.is_empty());
        let first = buffered.next().unwrap().unwrap();
        assert_eq!(first.term, "banana");
        assert_eq!(buffered.entries()[2].term, "cherry");
        assert_eq!(buffered.collect_entries().unwrap().len(), 3);
    }

    #[test]
    fn buffered_detects_payloads_and_contexts() {
        let entries = vec![
            InputEntry::new("a", 1).with_payload(vec![1u8, 2]),
            InputEntry::new("b", 2).with_contexts(["news"]),
        ];
        let mut buffered = BufferedInputIterator::from_entries(entries);
        assert!(buffered.has_payloads());
        assert!(buffered.has_contexts());
        let first = buffered.next().unwrap().unwrap();
        assert_eq!(first.payload.as_deref(), Some(&[1u8, 2][..]));
        assert_eq!(buffered.next().unwrap().unwrap().contexts.unwrap().len(), 1);
    }

    #[test]
    fn sorted_orders_by_term_then_weight() {
        let mut source = BufferedInputIterator::from_entries(vec![
            InputEntry::new("banana", 3),
            InputEntry::new("apple", 10),
            InputEntry::new("apple", 2),
            InputEntry::new("cherry", 1),
        ]);
        let mut sorted = SortedInputIterator::new(&mut source).unwrap();
        let entries = sorted.collect_entries().unwrap();
        let seen: Vec<(String, i64)> = entries
            .iter()
            .map(|entry| (entry.term.clone(), entry.weight))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("apple".to_string(), 2),
                ("apple".to_string(), 10),
                ("banana".to_string(), 3),
                ("cherry".to_string(), 1),
            ]
        );
    }

    #[test]
    fn sorted_compares_terms_as_bytes() {
        // Uppercase sorts before lowercase byte-wise.
        let sorted = SortedInputIterator::from_entries(vec![
            InputEntry::new("a", 1),
            InputEntry::new("B", 1),
        ]);
        assert_eq!(sorted.entries()[0].term, "B");
        assert_eq!(sorted.entries()[1].term, "a");
    }

    #[test]
    fn unsorted_is_a_permutation_and_is_reproducible() {
        let mut source = InputIteratorWrapper::new(terms());
        let mut first = UnsortedInputIterator::new(&mut source).unwrap();
        let shuffled = first.collect_entries().unwrap();
        let mut seen: Vec<&str> = shuffled.iter().map(|entry| entry.term.as_str()).collect();
        let mut expected = terms();
        expected.sort_unstable();
        seen.sort_unstable();
        assert_eq!(seen, expected);

        // The same seed must produce the same order.
        let mut source = InputIteratorWrapper::new(terms());
        let mut second =
            UnsortedInputIterator::with_seed(&mut source, UnsortedInputIterator::DEFAULT_SEED)
                .unwrap();
        let again: Vec<String> = second
            .collect_entries()
            .unwrap()
            .into_iter()
            .map(|entry| entry.term)
            .collect();
        let first_order: Vec<String> = shuffled.into_iter().map(|entry| entry.term).collect();
        assert_eq!(first_order, again);
        // ...and the shuffle must actually have reordered something.
        assert_ne!(first_order, terms());
    }

    #[test]
    fn unsorted_shuffles_with_a_different_seed() {
        let mut source = InputIteratorWrapper::new(terms());
        let mut other = UnsortedInputIterator::with_seed(&mut source, 7).unwrap();
        let order: Vec<String> = other
            .collect_entries()
            .unwrap()
            .into_iter()
            .map(|entry| entry.term)
            .collect();
        let mut expected = terms();
        expected.sort_unstable();
        let mut seen = order.clone();
        seen.sort_unstable();
        assert_eq!(seen, expected);
    }
}
