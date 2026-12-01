//! Suggesting word breaks and combinations, Lucene's
//! `search.spell.WordBreakSpellChecker`.
//!
//! Two related repairs to a query term set. [`suggest_word_breaks`] splits one
//! term into several indexed words (`"sunflower"` into `"sun"` + `"flower"`);
//! [`suggest_word_combinations`] merges adjacent terms into one indexed word
//! (`"sun"` + `"flower"` into `"sunflower"`). Both search the reader's own term
//! dictionary, scoring a suggestion by the number of changes it needed — fewer
//! is better.
//!
//! [`suggest_word_breaks`]: WordBreakSpellChecker::suggest_word_breaks
//! [`suggest_word_combinations`]: WordBreakSpellChecker::suggest_word_combinations

use crate::error::Result;
use crate::index::IndexReader;
use crate::util::BoundedPriorityQueue;

use super::{CombineSuggestion, SuggestMode, SuggestWord};

/// The separator that stops adjacent terms from being combined, Lucene's
/// `SEPARATOR_TERM`.
///
/// A term whose field and text are both empty is a barrier:
/// [`suggest_word_combinations`](WordBreakSpellChecker::suggest_word_combinations)
/// never merges across it.
pub const SEPARATOR_TERM: (&str, &str) = ("", "");

/// Whether `term` is the [`SEPARATOR_TERM`] barrier.
pub fn is_separator(term: (&str, &str)) -> bool {
    term == SEPARATOR_TERM
}

/// How word-break suggestions are ranked, Lucene's
/// `BreakSuggestionSortMethod`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BreakSuggestionSortMethod {
    /// Fewest words first, then the largest summed frequency of the parts.
    NumChangesThenSummedFrequency,
    /// Fewest words first, then the largest single part frequency. Lucene's
    /// default.
    #[default]
    NumChangesThenMaxFrequency,
}

/// A checker that suggests word breaks and combinations over an index's terms,
/// Lucene's `search.spell.WordBreakSpellChecker`.
#[derive(Clone, Debug)]
pub struct WordBreakSpellChecker {
    min_suggestion_frequency: i32,
    min_break_word_length: usize,
    max_combine_word_length: usize,
    max_changes: usize,
    max_evaluations: usize,
}

impl Default for WordBreakSpellChecker {
    fn default() -> Self {
        WordBreakSpellChecker::new()
    }
}

impl WordBreakSpellChecker {
    /// Creates a checker with Lucene's defaults.
    pub const fn new() -> Self {
        WordBreakSpellChecker {
            min_suggestion_frequency: 1,
            min_break_word_length: 1,
            max_combine_word_length: 20,
            max_changes: 1,
            max_evaluations: 1000,
        }
    }

    /// The minimum frequency a part of a suggestion must have, Lucene's
    /// `getMinSuggestionFrequency`.
    pub fn min_suggestion_frequency(&self) -> i32 {
        self.min_suggestion_frequency
    }

    /// Sets the minimum frequency a part of a suggestion must have.
    pub fn set_min_suggestion_frequency(&mut self, frequency: i32) {
        self.min_suggestion_frequency = frequency;
    }

    /// The smallest length a broken word may have, Lucene's
    /// `getMinBreakWordLength`.
    pub fn min_break_word_length(&self) -> usize {
        self.min_break_word_length
    }

    /// Sets the smallest length a broken word may have.
    pub fn set_min_break_word_length(&mut self, length: usize) {
        self.min_break_word_length = length;
    }

    /// The longest a combined suggestion may be, Lucene's
    /// `getMaxCombineWordLength`.
    pub fn max_combine_word_length(&self) -> usize {
        self.max_combine_word_length
    }

    /// Sets the longest a combined suggestion may be.
    pub fn set_max_combine_word_length(&mut self, length: usize) {
        self.max_combine_word_length = length;
    }

    /// The largest number of changes a suggestion may make, Lucene's
    /// `getMaxChanges`.
    pub fn max_changes(&self) -> usize {
        self.max_changes
    }

    /// Sets the largest number of changes a suggestion may make.
    pub fn set_max_changes(&mut self, changes: usize) {
        self.max_changes = changes;
    }

    /// The largest number of combinations to evaluate, Lucene's
    /// `getMaxEvaluations`.
    pub fn max_evaluations(&self) -> usize {
        self.max_evaluations
    }

    /// Sets the largest number of combinations to evaluate.
    pub fn set_max_evaluations(&mut self, evaluations: usize) {
        self.max_evaluations = evaluations;
    }

    /// Suggests ways to break `term` into several indexed words, Lucene's
    /// `suggestWordBreaks`.
    ///
    /// Returns at most `max_suggestions` suggestions, each a list of words
    /// whose concatenation is `term`; a lower score means fewer breaks. With
    /// [`SuggestMode::WhenNotInIndex`] a term already in the index yields
    /// nothing; with [`SuggestMode::MorePopular`] every part must be at least
    /// as frequent as the query term.
    pub fn suggest_word_breaks(
        &self,
        term: (&str, &str),
        max_suggestions: usize,
        reader: &IndexReader,
        suggest_mode: SuggestMode,
        sort_method: BreakSuggestionSortMethod,
    ) -> Result<Vec<Vec<SuggestWord>>> {
        if max_suggestions < 1 {
            return Ok(Vec::new());
        }
        let (field, text) = term;
        let less_than: fn(&WordArray, &WordArray) -> bool = match sort_method {
            BreakSuggestionSortMethod::NumChangesThenMaxFrequency => less_by_max,
            BreakSuggestionSortMethod::NumChangesThenSummedFrequency => less_by_sum,
        };
        let mut suggestions = BoundedPriorityQueue::new(max_suggestions, less_than);

        let orig_freq = reader.doc_freq(field, text);
        if orig_freq > 0 && suggest_mode == SuggestMode::WhenNotInIndex {
            return Ok(Vec::new());
        }

        let use_min_suggestion_frequency = if suggest_mode == SuggestMode::MorePopular {
            if orig_freq == 0 { 1 } else { orig_freq }
        } else {
            self.min_suggestion_frequency
        };

        self.generate_break_up_suggestions(
            field,
            text,
            reader,
            1,
            max_suggestions,
            use_min_suggestion_frequency,
            &[],
            &mut suggestions,
            0,
        )?;

        // Drained least first, so reversing puts the best suggestion first.
        let mut drained = Vec::with_capacity(suggestions.size());
        while let Some(item) = suggestions.pop() {
            drained.push(item.words);
        }
        drained.reverse();
        Ok(drained)
    }

    /// Suggests ways to combine adjacent terms into one indexed word, Lucene's
    /// `suggestWordCombinations`.
    ///
    /// Each result records both the combined [`SuggestWord`] and the indexes of
    /// the input terms it was built from; its score is the number of terms
    /// combined minus one. Adjacent terms are never merged across a
    /// [`SEPARATOR_TERM`].
    pub fn suggest_word_combinations(
        &self,
        terms: &[(&str, &str)],
        max_suggestions: usize,
        reader: &IndexReader,
        suggest_mode: SuggestMode,
    ) -> Result<Vec<CombineSuggestion>> {
        if max_suggestions < 1 {
            return Ok(Vec::new());
        }

        // Frequencies are only needed to filter and weigh the candidates.
        let orig_freqs: Option<Vec<i32>> = if suggest_mode != SuggestMode::Always {
            Some(
                terms
                    .iter()
                    .map(|(field, text)| reader.doc_freq(field, text))
                    .collect(),
            )
        } else {
            None
        };

        let mut suggestions = BoundedPriorityQueue::new(max_suggestions, less_combined);
        let field = terms.first().map(|(field, _)| *field).unwrap_or("");
        let mut this_time_evaluations = 0usize;

        for i in 0..terms.len().saturating_sub(1) {
            if is_separator(terms[i]) {
                continue;
            }
            let left_term_text = terms[i].1;
            let left_term_length = left_term_text.chars().count();
            if left_term_length > self.max_combine_word_length {
                continue;
            }

            let mut max_freq = 0;
            let mut min_freq = i32::MAX;
            if let Some(freqs) = &orig_freqs {
                max_freq = freqs[i];
                min_freq = freqs[i];
            }

            let mut combined_term_text = left_term_text.to_string();
            let mut combined_length = left_term_length;
            for j in (i + 1)..terms.len() {
                if j - i > self.max_changes {
                    break;
                }
                if is_separator(terms[j]) {
                    break;
                }
                let right_term_text = terms[j].1;
                let right_term_length = right_term_text.chars().count();
                combined_term_text.push_str(right_term_text);
                combined_length += right_term_length;
                if combined_length > self.max_combine_word_length {
                    break;
                }

                if let Some(freqs) = &orig_freqs {
                    max_freq = max_freq.max(freqs[j]);
                    min_freq = min_freq.min(freqs[j]);
                }

                let combined_term_freq = reader.doc_freq(field, &combined_term_text);
                if (suggest_mode != SuggestMode::MorePopular || combined_term_freq >= max_freq)
                    && (suggest_mode != SuggestMode::WhenNotInIndex || min_freq == 0)
                    && combined_term_freq >= self.min_suggestion_frequency
                {
                    let original_term_indexes: Vec<usize> = (i..=j).collect();
                    let word = SuggestWord::new(
                        combined_term_text.clone(),
                        combined_term_freq,
                        (original_term_indexes.len() - 1) as f32,
                    );
                    suggestions.insert_with_overflow(Combined {
                        suggestion: CombineSuggestion::new(word, original_term_indexes.clone()),
                        num_combinations: original_term_indexes.len() - 1,
                    });
                }

                this_time_evaluations += 1;
                if this_time_evaluations == self.max_evaluations {
                    break;
                }
            }
        }

        // Drained least first, so reversing puts the best suggestion first.
        let mut drained = Vec::with_capacity(suggestions.size());
        while let Some(item) = suggestions.pop() {
            drained.push(item.suggestion);
        }
        drained.reverse();
        Ok(drained)
    }

    /// Runs Lucene's two-phase breadth-first break search over `term_text`.
    ///
    /// Phase one checks every bisection, recording the left splits whose left
    /// word is frequent enough and emitting a suggestion wherever both halves
    /// are. Phase two recurses on the right half of each recorded split.
    #[allow(clippy::too_many_arguments)]
    fn generate_break_up_suggestions(
        &self,
        field: &str,
        term_text: &str,
        reader: &IndexReader,
        number_breaks: usize,
        max_suggestions: usize,
        use_min_suggestion_frequency: i32,
        prefix: &[SuggestWord],
        suggestions: &mut BoundedPriorityQueue<WordArray>,
        mut total_evaluations: usize,
    ) -> Result<usize> {
        let chars: Vec<char> = term_text.chars().collect();
        let term_length = chars.len();
        let use_min_break_word_length = self.min_break_word_length.max(1);

        if term_length < use_min_break_word_length * 2 {
            return Ok(total_evaluations);
        }

        // Phase one: bisections, recording the valid left-split positions.
        let max_split_position = term_length - use_min_break_word_length;
        let mut valid_left_split_positions = Vec::new();
        for i in use_min_break_word_length..=max_split_position {
            if total_evaluations >= self.max_evaluations {
                return Ok(total_evaluations);
            }
            total_evaluations += 1;

            let left_text: String = chars[..i].iter().collect();
            let right_text: String = chars[i..].iter().collect();
            let left_word = generate_suggest_word(reader, field, &left_text);
            if left_word.freq >= use_min_suggestion_frequency {
                valid_left_split_positions.push(i);
                let right_word = generate_suggest_word(reader, field, &right_text);
                if right_word.freq >= use_min_suggestion_frequency {
                    suggestions.insert_with_overflow(WordArray::new(new_suggestion(
                        prefix, left_word, right_word,
                    )));
                }
            }
        }

        // Anything further would need more changes than the queue already
        // holds, so it could never be competitive.
        let new_number_breaks = number_breaks + 1;
        if total_evaluations >= self.max_evaluations
            || new_number_breaks > self.max_changes
            || suggestions.size() >= max_suggestions
        {
            return Ok(total_evaluations);
        }

        // Phase two: recurse on the right half of every valid left split.
        for position in valid_left_split_positions {
            let left_text: String = chars[..position].iter().collect();
            let right_text: String = chars[position..].iter().collect();
            let left_word = generate_suggest_word(reader, field, &left_text);
            total_evaluations = self.generate_break_up_suggestions(
                field,
                &right_text,
                reader,
                new_number_breaks,
                max_suggestions,
                use_min_suggestion_frequency,
                &new_prefix(prefix, left_word),
                suggestions,
                total_evaluations,
            )?;
            if total_evaluations >= self.max_evaluations {
                break;
            }
        }

        Ok(total_evaluations)
    }
}

/// A scored suggestion together with its summed and maximum part frequencies,
/// Lucene's `SuggestWordArrayWrapper`.
struct WordArray {
    words: Vec<SuggestWord>,
    freq_max: i32,
    freq_sum: i32,
}

impl WordArray {
    /// Scores `words`.
    fn new(words: Vec<SuggestWord>) -> Self {
        let freq_sum = words.iter().map(|word| word.freq).sum();
        let freq_max = words.iter().map(|word| word.freq).max().unwrap_or(0);
        WordArray {
            words,
            freq_max,
            freq_sum,
        }
    }
}

/// A combination and its change count, Lucene's `CombineSuggestionWrapper`.
struct Combined {
    suggestion: CombineSuggestion,
    num_combinations: usize,
}

/// Orders word breaks by length then maximum part frequency, Lucene's
/// `LengthThenMaxFreqComparator`.
fn less_by_max(first: &WordArray, second: &WordArray) -> bool {
    if first.words.len() != second.words.len() {
        return first.words.len() > second.words.len();
    }
    if first.freq_max != second.freq_max {
        return first.freq_max < second.freq_max;
    }
    false
}

/// Orders word breaks by length then summed part frequency, Lucene's
/// `LengthThenSumFreqComparator`.
fn less_by_sum(first: &WordArray, second: &WordArray) -> bool {
    if first.words.len() != second.words.len() {
        return first.words.len() > second.words.len();
    }
    if first.freq_sum != second.freq_sum {
        return first.freq_sum < second.freq_sum;
    }
    false
}

/// Orders combinations by change count then frequency, Lucene's
/// `CombinationsThenFreqComparator`.
fn less_combined(first: &Combined, second: &Combined) -> bool {
    if first.num_combinations != second.num_combinations {
        return first.num_combinations > second.num_combinations;
    }
    if first.suggestion.suggestion.freq != second.suggestion.suggestion.freq {
        return first.suggestion.suggestion.freq < second.suggestion.suggestion.freq;
    }
    false
}

/// Expands `prefix` with `append`, Lucene's `newPrefix`.
fn new_prefix(prefix: &[SuggestWord], append: SuggestWord) -> Vec<SuggestWord> {
    let mut extended = prefix.to_vec();
    extended.push(append);
    extended
}

/// Builds a suggestion from `prefix` plus two words, Lucene's `newSuggestion`.
///
/// Every word in the result is scored with the number of breaks the suggestion
/// needed, `prefix.len() + 1`.
fn new_suggestion(
    prefix: &[SuggestWord],
    mut append1: SuggestWord,
    mut append2: SuggestWord,
) -> Vec<SuggestWord> {
    let score = (prefix.len() + 1) as f32;
    let mut words = Vec::with_capacity(prefix.len() + 2);
    for word in prefix {
        words.push(SuggestWord::new(word.string.clone(), word.freq, score));
    }
    append1.score = score;
    append2.score = score;
    words.push(append1);
    words.push(append2);
    words
}

/// Looks up `text`'s frequency and packages it as a `SuggestWord`, Lucene's
/// `generateSuggestWord`.
fn generate_suggest_word(reader: &IndexReader, field: &str, text: &str) -> SuggestWord {
    SuggestWord::new(text.to_string(), reader.doc_freq(field, text), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, Field};
    use crate::index::{IndexWriter, IndexWriterConfig};
    use crate::store::RamDirectory;

    /// An index holding each `(term, frequency)` as that many documents.
    fn reader_of(entries: &[(&str, usize)]) -> (RamDirectory, IndexReader) {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        for (term, frequency) in entries {
            for _ in 0..*frequency {
                let mut document = Document::new();
                document.add(Field::string("word", *term));
                writer.add_document(document).unwrap();
            }
        }
        writer.commit().unwrap();
        writer.close().unwrap();
        let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
        (directory, reader)
    }

    /// A word with an explicit score.
    fn word(term: &str, freq: i32, score: f32) -> SuggestWord {
        SuggestWord::new(term, freq, score)
    }

    // The expected suggestions below were verified against Lucene 10.6's own
    // WordBreakSpellChecker by `tools/word_break/java_oracle.sh`.
    #[test]
    fn breaks_a_word_into_two_indexed_words() {
        let (_directory, reader) = reader_of(&[("sun", 5), ("flower", 4)]);
        let checker = WordBreakSpellChecker::new();
        let breaks = checker
            .suggest_word_breaks(
                ("word", "sunflower"),
                2,
                &reader,
                SuggestMode::Always,
                BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
            )
            .unwrap();
        assert_eq!(
            breaks,
            vec![vec![word("sun", 5, 1.0), word("flower", 4, 1.0)]]
        );
    }

    #[test]
    fn when_not_in_index_skips_a_term_already_present() {
        let (_directory, reader) = reader_of(&[("sun", 5), ("flower", 4), ("sunflower", 1)]);
        let checker = WordBreakSpellChecker::new();
        let breaks = checker
            .suggest_word_breaks(
                ("word", "sunflower"),
                2,
                &reader,
                SuggestMode::WhenNotInIndex,
                BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
            )
            .unwrap();
        assert!(breaks.is_empty());
    }

    #[test]
    fn a_second_break_needs_max_changes_two() {
        let (_directory, reader) = reader_of(&[("ab", 3), ("cd", 3), ("ef", 3)]);
        let mut checker = WordBreakSpellChecker::new();
        // One change only checks bisections, none of which are all indexed.
        let breaks = checker
            .suggest_word_breaks(
                ("word", "abcdef"),
                5,
                &reader,
                SuggestMode::Always,
                BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
            )
            .unwrap();
        assert!(breaks.is_empty());

        checker.set_max_changes(2);
        let breaks = checker
            .suggest_word_breaks(
                ("word", "abcdef"),
                5,
                &reader,
                SuggestMode::Always,
                BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
            )
            .unwrap();
        assert_eq!(
            breaks,
            vec![vec![
                word("ab", 3, 2.0),
                word("cd", 3, 2.0),
                word("ef", 3, 2.0)
            ]]
        );
    }

    #[test]
    fn the_sort_method_decides_between_two_splits() {
        let (_directory, reader) = reader_of(&[("ab", 10), ("cdef", 1), ("abc", 6), ("def", 6)]);
        let checker = WordBreakSpellChecker::new();

        let by_max = checker
            .suggest_word_breaks(
                ("word", "abcdef"),
                2,
                &reader,
                SuggestMode::Always,
                BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
            )
            .unwrap();
        assert_eq!(
            by_max,
            vec![
                vec![word("ab", 10, 1.0), word("cdef", 1, 1.0)],
                vec![word("abc", 6, 1.0), word("def", 6, 1.0)],
            ]
        );

        let by_sum = checker
            .suggest_word_breaks(
                ("word", "abcdef"),
                2,
                &reader,
                SuggestMode::Always,
                BreakSuggestionSortMethod::NumChangesThenSummedFrequency,
            )
            .unwrap();
        assert_eq!(
            by_sum,
            vec![
                vec![word("abc", 6, 1.0), word("def", 6, 1.0)],
                vec![word("ab", 10, 1.0), word("cdef", 1, 1.0)],
            ]
        );
    }

    #[test]
    fn the_minimum_suggestion_frequency_filters_parts() {
        let (_directory, reader) =
            reader_of(&[("s", 5), ("unflower", 4), ("sun", 2), ("flower", 2)]);
        let mut checker = WordBreakSpellChecker::new();
        let breaks = checker
            .suggest_word_breaks(
                ("word", "sunflower"),
                2,
                &reader,
                SuggestMode::Always,
                BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
            )
            .unwrap();
        assert_eq!(
            breaks,
            vec![
                vec![word("s", 5, 1.0), word("unflower", 4, 1.0)],
                vec![word("sun", 2, 1.0), word("flower", 2, 1.0)],
            ]
        );

        checker.set_min_suggestion_frequency(4);
        let breaks = checker
            .suggest_word_breaks(
                ("word", "sunflower"),
                2,
                &reader,
                SuggestMode::Always,
                BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
            )
            .unwrap();
        assert_eq!(
            breaks,
            vec![vec![word("s", 5, 1.0), word("unflower", 4, 1.0)]]
        );
    }

    #[test]
    fn combines_adjacent_terms_into_one_word() {
        let (_directory, reader) = reader_of(&[("sunflower", 7), ("sun", 5), ("flower", 4)]);
        let checker = WordBreakSpellChecker::new();
        let combinations = checker
            .suggest_word_combinations(
                &[("word", "sun"), ("word", "flower")],
                3,
                &reader,
                SuggestMode::Always,
            )
            .unwrap();
        assert_eq!(
            combinations,
            vec![CombineSuggestion::new(
                word("sunflower", 7, 1.0),
                vec![0, 1]
            )]
        );
    }

    #[test]
    fn more_popular_requires_the_combination_to_beat_its_parts() {
        let (_directory, reader) = reader_of(&[("sunflower", 3), ("sun", 5), ("flower", 4)]);
        let checker = WordBreakSpellChecker::new();
        let combinations = checker
            .suggest_word_combinations(
                &[("word", "sun"), ("word", "flower")],
                3,
                &reader,
                SuggestMode::MorePopular,
            )
            .unwrap();
        assert!(combinations.is_empty());
    }

    #[test]
    fn when_not_in_index_needs_a_part_missing_from_the_index() {
        // Both parts are indexed, so nothing is suggested.
        let (_directory, reader) = reader_of(&[("sunflower", 7), ("sun", 5), ("flower", 4)]);
        let checker = WordBreakSpellChecker::new();
        assert!(
            checker
                .suggest_word_combinations(
                    &[("word", "sun"), ("word", "flower")],
                    3,
                    &reader,
                    SuggestMode::WhenNotInIndex,
                )
                .unwrap()
                .is_empty()
        );

        // With no "flower", the combination is a repair worth offering.
        let (_directory, reader) = reader_of(&[("sunflower", 7), ("sun", 5)]);
        let combinations = checker
            .suggest_word_combinations(
                &[("word", "sun"), ("word", "flower")],
                3,
                &reader,
                SuggestMode::WhenNotInIndex,
            )
            .unwrap();
        assert_eq!(
            combinations,
            vec![CombineSuggestion::new(
                word("sunflower", 7, 1.0),
                vec![0, 1]
            )]
        );
    }

    #[test]
    fn the_separator_stops_a_combination() {
        let (_directory, reader) = reader_of(&[("sunflower", 7), ("sun", 5), ("flower", 4)]);
        let checker = WordBreakSpellChecker::new();
        let combinations = checker
            .suggest_word_combinations(
                &[("word", "sun"), SEPARATOR_TERM, ("word", "flower")],
                3,
                &reader,
                SuggestMode::Always,
            )
            .unwrap();
        assert!(combinations.is_empty());
        assert!(is_separator(SEPARATOR_TERM));
        assert!(!is_separator(("word", "sun")));
    }

    #[test]
    fn only_adjacent_terms_within_max_changes_are_combined() {
        let (_directory, reader) = reader_of(&[("ab", 3), ("abc", 2)]);
        let checker = WordBreakSpellChecker::new();
        let combinations = checker
            .suggest_word_combinations(
                &[("word", "a"), ("word", "b"), ("word", "c")],
                3,
                &reader,
                SuggestMode::Always,
            )
            .unwrap();
        assert_eq!(
            combinations,
            vec![CombineSuggestion::new(word("ab", 3, 1.0), vec![0, 1])]
        );
    }

    #[test]
    fn max_combine_word_length_caps_the_result() {
        let (_directory, reader) = reader_of(&[("sunflower", 7), ("sun", 5), ("flower", 4)]);
        let mut checker = WordBreakSpellChecker::new();
        checker.set_max_combine_word_length(4);
        let combinations = checker
            .suggest_word_combinations(
                &[("word", "sun"), ("word", "flower")],
                3,
                &reader,
                SuggestMode::Always,
            )
            .unwrap();
        assert!(combinations.is_empty());
    }

    #[test]
    fn configuration_round_trips() {
        let mut checker = WordBreakSpellChecker::new();
        assert_eq!(checker.min_suggestion_frequency(), 1);
        assert_eq!(checker.min_break_word_length(), 1);
        assert_eq!(checker.max_combine_word_length(), 20);
        assert_eq!(checker.max_changes(), 1);
        assert_eq!(checker.max_evaluations(), 1000);

        checker.set_min_suggestion_frequency(3);
        checker.set_min_break_word_length(2);
        checker.set_max_combine_word_length(12);
        checker.set_max_changes(4);
        checker.set_max_evaluations(50);
        assert_eq!(checker.min_suggestion_frequency(), 3);
        assert_eq!(checker.min_break_word_length(), 2);
        assert_eq!(checker.max_combine_word_length(), 12);
        assert_eq!(checker.max_changes(), 4);
        assert_eq!(checker.max_evaluations(), 50);
        assert_eq!(
            BreakSuggestionSortMethod::default(),
            BreakSuggestionSortMethod::NumChangesThenMaxFrequency
        );
    }

    #[test]
    fn no_suggestions_are_asked_for_at_zero() {
        let (_directory, reader) = reader_of(&[("sun", 5), ("flower", 4)]);
        let checker = WordBreakSpellChecker::new();
        assert!(
            checker
                .suggest_word_breaks(
                    ("word", "sunflower"),
                    0,
                    &reader,
                    SuggestMode::Always,
                    BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
                )
                .unwrap()
                .is_empty()
        );
        assert!(
            checker
                .suggest_word_combinations(
                    &[("word", "sun"), ("word", "flower")],
                    0,
                    &reader,
                    SuggestMode::Always,
                )
                .unwrap()
                .is_empty()
        );
    }
}
