//! Ranking suggestions by score and frequency, Lucene's
//! `search.spell.SuggestWordQueue` and its two comparators.

use std::cmp::Ordering;

use crate::util::BoundedPriorityQueue;

use super::SuggestWord;

/// Compares by score first, then frequency, then term, Lucene's
/// `SuggestWordScoreComparator`.
///
/// Ties on both numbers are broken by the term in *descending* order, which is
/// Lucene's `second.string.compareTo(first.string)`.
pub fn compare_by_score(first: &SuggestWord, second: &SuggestWord) -> Ordering {
    first
        .score
        .partial_cmp(&second.score)
        .unwrap_or(Ordering::Equal)
        .then_with(|| first.freq.cmp(&second.freq))
        .then_with(|| second.string.cmp(&first.string))
}

/// Compares by frequency first, then score, then term, Lucene's
/// `SuggestWordFrequencyComparator`.
pub fn compare_by_frequency(first: &SuggestWord, second: &SuggestWord) -> Ordering {
    first
        .freq
        .cmp(&second.freq)
        .then_with(|| {
            first
                .score
                .partial_cmp(&second.score)
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| second.string.cmp(&first.string))
}

/// The comparison a [`SuggestWordQueue`] ranks with.
///
/// Lucene passes a `Comparator<SuggestWord>` object; a function pointer carries
/// the same two comparators here without a trait.
pub type SuggestWordComparator = fn(&SuggestWord, &SuggestWord) -> Ordering;

/// A bounded queue of the best suggestions, Lucene's `SuggestWordQueue`.
///
/// It keeps the `size` greatest suggestions by the comparator and hands the
/// rest back through [`insert_with_overflow`](Self::insert_with_overflow).
/// [`into_sorted_vec`](Self::into_sorted_vec) drains them least first, so a
/// caller filling a result array from the back gets them best first.
pub struct SuggestWordQueue {
    queue: BoundedPriorityQueue<SuggestWord>,
}

impl SuggestWordQueue {
    /// The default ordering: score, then frequency.
    pub const DEFAULT_COMPARATOR: SuggestWordComparator = compare_by_score;

    /// Creates a queue of `size`, ordered by [`DEFAULT_COMPARATOR`].
    ///
    /// [`DEFAULT_COMPARATOR`]: Self::DEFAULT_COMPARATOR
    pub fn new(size: usize) -> Self {
        SuggestWordQueue::with_comparator(size, Self::DEFAULT_COMPARATOR)
    }

    /// Creates a queue of `size` ordered by `comparator`.
    pub fn with_comparator(size: usize, comparator: SuggestWordComparator) -> Self {
        SuggestWordQueue {
            queue: BoundedPriorityQueue::new(size, move |first, second| {
                comparator(first, second) == Ordering::Less
            }),
        }
    }

    /// The number of suggestions held.
    pub fn size(&self) -> usize {
        self.queue.size()
    }

    /// Whether no suggestions are held.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// The least suggestion, Lucene's `top`.
    pub fn top(&self) -> Option<&SuggestWord> {
        self.queue.top()
    }

    /// Adds `suggestion`, returning the least one if the queue overflowed.
    pub fn insert_with_overflow(&mut self, suggestion: SuggestWord) -> Option<SuggestWord> {
        self.queue.insert_with_overflow(suggestion)
    }

    /// Removes the least suggestion.
    pub fn pop(&mut self) -> Option<SuggestWord> {
        self.queue.pop()
    }

    /// Drains the queue, least first.
    pub fn into_sorted_vec(self) -> Vec<SuggestWord> {
        self.queue.into_sorted_vec()
    }
}

impl std::fmt::Debug for SuggestWordQueue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SuggestWordQueue")
            .field("size", &self.queue.size())
            .field("max_size", &self.queue.max_size())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(term: &str, freq: i32, score: f32) -> SuggestWord {
        SuggestWord::new(term, freq, score)
    }

    #[test]
    fn keeps_the_highest_scores() {
        let mut queue = SuggestWordQueue::new(2);
        queue.insert_with_overflow(word("a", 1, 0.5));
        queue.insert_with_overflow(word("b", 1, 0.9));
        // "c" scores above both, so the weakest suggestion overflows.
        let overflow = queue.insert_with_overflow(word("c", 1, 0.7));
        assert_eq!(overflow.map(|word| word.string), Some("a".to_string()));
        let words: Vec<String> = queue
            .into_sorted_vec()
            .into_iter()
            .map(|word| word.string)
            .collect();
        // Drained least first.
        assert_eq!(words, ["c", "b"]);
    }

    #[test]
    fn equal_scores_fall_back_to_frequency() {
        let mut queue = SuggestWordQueue::new(2);
        queue.insert_with_overflow(word("a", 1, 0.5));
        queue.insert_with_overflow(word("b", 5, 0.5));
        queue.insert_with_overflow(word("c", 3, 0.5));
        let words: Vec<String> = queue
            .into_sorted_vec()
            .into_iter()
            .map(|word| word.string)
            .collect();
        // "b" (5) beats "c" (3) beats "a" (1).
        assert_eq!(words, ["c", "b"]);
    }

    #[test]
    fn the_frequency_comparator_swaps_the_priority() {
        let mut queue = SuggestWordQueue::with_comparator(2, compare_by_frequency);
        queue.insert_with_overflow(word("a", 1, 0.9));
        queue.insert_with_overflow(word("b", 5, 0.5));
        queue.insert_with_overflow(word("c", 3, 0.7));
        let words: Vec<String> = queue
            .into_sorted_vec()
            .into_iter()
            .map(|word| word.string)
            .collect();
        assert_eq!(words, ["c", "b"]);
    }

    #[test]
    fn a_tie_on_both_numbers_is_ordered_by_descending_term() {
        let mut queue = SuggestWordQueue::new(2);
        queue.insert_with_overflow(word("a", 1, 0.5));
        queue.insert_with_overflow(word("b", 1, 0.5));
        queue.insert_with_overflow(word("c", 1, 0.5));
        let words: Vec<String> = queue
            .into_sorted_vec()
            .into_iter()
            .map(|word| word.string)
            .collect();
        // A tie on score and frequency falls to the term in *descending* order,
        // so "a" outranks "b" outranks "c" and the worst one is drained first.
        assert_eq!(words, ["b", "a"]);
    }
}
