//! A term source for a spell checker, Lucene's `search.spell.Dictionary`.
//!
//! A [`Dictionary`] produces the terms a [`SpellChecker`](super::SpellChecker)
//! indexes or a [`DirectSpellChecker`](super::DirectSpellChecker) scans. Lucene
//! declares the interface in `search.spell` and implements it both here
//! ([`PlainTextDictionary`](super::PlainTextDictionary),
//! [`LuceneDictionary`](super::LuceneDictionary),
//! [`HighFrequencyDictionary`](super::HighFrequencyDictionary)) and in the
//! suggest package (`FileDictionary`, `DocumentDictionary`).

use crate::suggest::InputIterator;

/// A dictionary of terms for a suggester or spell checker, Lucene's
/// `search.spell.Dictionary`.
pub trait Dictionary {
    /// An iterator over the dictionary's entries.
    fn entry_iterator(&self) -> Box<dyn InputIterator>;
}
