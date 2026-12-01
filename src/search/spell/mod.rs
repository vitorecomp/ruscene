//! Term spelling suggestions, Lucene's `search.spell`.
//!
//! [`DirectSpellChecker`] walks a field's term dictionary, keeps the terms
//! within a small edit distance of the query term, scores them with a
//! [`StringDistance`], and returns the best few. It needs no separate
//! dictionary: the index's own terms are the candidate set.
//!
//! The [`StringDistance`] trait and its implementations mirror Lucene's
//! `search.spell` string metrics — plain [`LevenshteinDistance`], the
//! transposition-aware [`LuceneLevenshteinDistance`], the n-gram
//! [`NGramDistance`] and the [`JaroWinklerDistance`] name-similarity measure.
//!
//! A [`Dictionary`] is where a checker's terms come from.
//! [`PlainTextDictionary`] reads a word list, [`LuceneDictionary`] the terms of
//! one index field and [`HighFrequencyDictionary`] only those frequent enough.

pub mod combine_suggestion;
pub mod dictionary;
pub mod high_frequency_dictionary;
pub mod lucene_dictionary;
pub mod plain_text_dictionary;
pub mod spell_checker;
pub mod suggest_word_queue;
pub mod word_break_spell_checker;

pub use combine_suggestion::CombineSuggestion;
pub use dictionary::Dictionary;
pub use high_frequency_dictionary::HighFrequencyDictionary;
pub use lucene_dictionary::LuceneDictionary;
pub use plain_text_dictionary::PlainTextDictionary;
pub use spell_checker::{F_WORD, SpellChecker};
pub use suggest_word_queue::{
    SuggestWordComparator, SuggestWordQueue, compare_by_frequency, compare_by_score,
};
pub use word_break_spell_checker::{
    BreakSuggestionSortMethod, SEPARATOR_TERM, WordBreakSpellChecker, is_separator,
};

use std::fmt;

use crate::error::Result;

use super::IndexSearcher;
use super::query::within_edits;

/// A spelling correction, Lucene's `search.spell.SuggestWord`.
#[derive(Clone, Debug, PartialEq)]
pub struct SuggestWord {
    /// The suggested term.
    pub string: String,
    /// How many documents the suggestion appears in.
    pub freq: i32,
    /// Its similarity to the query term, as scored by the checker's
    /// [`StringDistance`]; `1.0` is an exact match.
    pub score: f32,
}

impl SuggestWord {
    /// Creates a suggestion.
    pub fn new(string: impl Into<String>, freq: i32, score: f32) -> Self {
        SuggestWord {
            string: string.into(),
            freq,
            score,
        }
    }
}

/// When a [`DirectSpellChecker`] is allowed to return suggestions.
///
/// Lucene's `search.spell.SuggestMode`. The mode sets the minimum document
/// frequency `df` a candidate must clear: `SUGGEST_ALWAYS` asks only that the
/// term exists, `SUGGEST_MORE_POPULAR` that it is more frequent than the query
/// term, and the default also requires the query term to be absent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SuggestMode {
    /// Suggest only when the query term is not already in the index; the
    /// default, matching Lucene's three-argument `suggestSimilar`.
    #[default]
    WhenNotInIndex,
    /// Suggest terms strictly more frequent than the query term, even if the
    /// query term is itself in the index.
    MorePopular,
    /// Suggest any term close to the query, regardless of frequency.
    Always,
}

/// Suggests alternative terms by edit distance over the index's dictionary.
#[derive(Debug)]
pub struct DirectSpellChecker {
    max_edits: usize,
    min_doc_freq: i32,
    accuracy: f32,
    lower_case_terms: bool,
    distance: Box<dyn StringDistance>,
}

impl Default for DirectSpellChecker {
    fn default() -> Self {
        DirectSpellChecker::new()
    }
}

impl DirectSpellChecker {
    /// Creates a checker using Lucene's defaults: edit distance `2`, accuracy
    /// `0.5`, lowercase query terms, and [`LuceneLevenshteinDistance`] — the
    /// metric Lucene uses internally, since it also draws the candidates.
    pub fn new() -> Self {
        DirectSpellChecker {
            max_edits: 2,
            min_doc_freq: 0,
            accuracy: 0.5,
            lower_case_terms: true,
            distance: Box::new(LuceneLevenshteinDistance::new()),
        }
    }

    /// Sets the maximum Levenshtein distance a suggestion may have.
    pub fn with_max_edits(mut self, max_edits: usize) -> Self {
        self.max_edits = max_edits;
        self
    }

    /// Ignores candidate terms appearing in fewer than `min_doc_freq` documents.
    pub fn with_min_doc_freq(mut self, min_doc_freq: i32) -> Self {
        self.min_doc_freq = min_doc_freq;
        self
    }

    /// Sets the minimum similarity a suggestion must reach to be returned.
    pub fn with_accuracy(mut self, accuracy: f32) -> Self {
        self.accuracy = accuracy;
        self
    }

    /// Sets whether query terms are lowercased before matching. Lucene
    /// lowercases by default; with it off, case differences count as edits.
    pub fn with_lower_case_terms(mut self, lower_case_terms: bool) -> Self {
        self.lower_case_terms = lower_case_terms;
        self
    }

    /// Sets the metric used to score and filter candidates.
    pub fn with_distance(mut self, distance: impl StringDistance + 'static) -> Self {
        self.distance = Box::new(distance);
        self
    }

    /// The minimum similarity a suggestion must reach.
    pub fn accuracy(&self) -> f32 {
        self.accuracy
    }

    /// The metric used to score and filter candidates.
    pub fn distance(&self) -> &dyn StringDistance {
        &*self.distance
    }

    /// Returns up to `num_suggestions` terms close to `term`, with their
    /// document frequencies and similarity scores.
    ///
    /// Suggestions are ordered by decreasing score, then decreasing document
    /// frequency, then lexicographically, and never include `term` itself. This
    /// is [`suggest_words_with_mode`](DirectSpellChecker::suggest_words_with_mode)
    /// under [`SuggestMode::WhenNotInIndex`], Lucene's default.
    pub fn suggest_words(
        &self,
        searcher: &IndexSearcher,
        field: &str,
        term: &str,
        num_suggestions: usize,
    ) -> Result<Vec<SuggestWord>> {
        self.suggest_words_with_mode(
            searcher,
            field,
            term,
            num_suggestions,
            SuggestMode::WhenNotInIndex,
        )
    }

    /// Returns up to `num_suggestions` terms close to `term`, honoring `mode`.
    ///
    /// `mode` decides which candidates are eligible: [`SuggestMode::Always`]
    /// accepts any close term, and the other two constrain the candidate's
    /// document frequency — [`SuggestMode::MorePopular`] asks for one strictly
    /// above the query term's, and [`SuggestMode::WhenNotInIndex`] additionally
    /// gives up entirely when the query term is itself indexed.
    pub fn suggest_words_with_mode(
        &self,
        searcher: &IndexSearcher,
        field: &str,
        term: &str,
        num_suggestions: usize,
        mode: SuggestMode,
    ) -> Result<Vec<SuggestWord>> {
        let reader = searcher.reader();
        let query = if self.lower_case_terms {
            term.to_lowercase()
        } else {
            term.to_string()
        };
        let needle: Vec<char> = query.chars().collect();

        // The query term's own frequency drives both modes that care about it.
        let term_freq = reader.doc_freq(field, &query);
        if mode == SuggestMode::WhenNotInIndex && term_freq > 0 {
            return Ok(Vec::new());
        }
        let mode_min = match mode {
            SuggestMode::MorePopular => term_freq + 1,
            SuggestMode::Always | SuggestMode::WhenNotInIndex => 0,
        };
        let min_doc_freq = self.min_doc_freq.max(mode_min);

        let mut candidates: Vec<SuggestWord> = Vec::new();
        for candidate in reader.terms(field) {
            if candidate == query {
                continue;
            }
            let chars: Vec<char> = candidate.chars().collect();
            if !within_edits(&needle, &chars, self.max_edits) {
                continue;
            }
            let doc_freq = reader.doc_freq(field, &candidate);
            if doc_freq < min_doc_freq {
                continue;
            }
            let score = self.distance.distance(&query, &candidate);
            if score < self.accuracy {
                continue;
            }
            candidates.push(SuggestWord::new(candidate, doc_freq, score));
        }

        candidates.sort_by(|left, right| {
            right
                .score
                .total_cmp(&left.score)
                .then(right.freq.cmp(&left.freq))
                .then(left.string.cmp(&right.string))
        });
        candidates.truncate(num_suggestions);
        Ok(candidates)
    }

    /// Returns up to `num_suggestions` terms close to `term`, best first.
    ///
    /// A convenience wrapper over [`suggest_words`](DirectSpellChecker::suggest_words)
    /// that keeps only the terms.
    pub fn suggest_similar(
        &self,
        searcher: &IndexSearcher,
        field: &str,
        term: &str,
        num_suggestions: usize,
    ) -> Result<Vec<String>> {
        self.suggest_similar_with_mode(
            searcher,
            field,
            term,
            num_suggestions,
            SuggestMode::WhenNotInIndex,
        )
    }

    /// Returns up to `num_suggestions` terms close to `term` under `mode`, best
    /// first.
    ///
    /// A convenience wrapper over
    /// [`suggest_words_with_mode`](DirectSpellChecker::suggest_words_with_mode)
    /// that keeps only the terms.
    pub fn suggest_similar_with_mode(
        &self,
        searcher: &IndexSearcher,
        field: &str,
        term: &str,
        num_suggestions: usize,
        mode: SuggestMode,
    ) -> Result<Vec<String>> {
        Ok(self
            .suggest_words_with_mode(searcher, field, term, num_suggestions, mode)?
            .into_iter()
            .map(|word| word.string)
            .collect())
    }
}

/// Scores how similar two strings are, Lucene's `search.spell.StringDistance`.
///
/// Lucene kept the `getDistance` method name when it flipped the sign of the
/// metric, so the returned value is a **similarity**: `1.0` means the strings
/// are identical and `0.0` means they are maximally different. Higher is more
/// similar throughout this module.
///
/// Lucene compares UTF-16 code units (`String.charAt`), except for
/// [`LuceneLevenshteinDistance`], which — like Lucene's FuzzyTermsEnum — works
/// on full Unicode code points. The implementations here follow that split.
pub trait StringDistance: fmt::Debug + Send + Sync {
    /// Scores how similar `s1` and `s2` are; `1.0` is identical.
    fn distance(&self, s1: &str, s2: &str) -> f32;
}

/// The UTF-16 code units of `value`, matching Java's `String.charAt` indexing.
fn utf16(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

/// Plain Levenshtein edit similarity, Lucene's `LevenshteinDistance`.
///
/// The score is `1 - edits / max(len(s1), len(s2))`, so it is in `[0, 1]`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LevenshteinDistance;

impl LevenshteinDistance {
    /// Creates a Levenshtein similarity.
    pub const fn new() -> Self {
        LevenshteinDistance
    }
}

impl StringDistance for LevenshteinDistance {
    fn distance(&self, target: &str, other: &str) -> f32 {
        let sa = utf16(target);
        let n = sa.len();
        let ta = utf16(other);
        let m = ta.len();
        if n == 0 || m == 0 {
            return if n == m { 1.0 } else { 0.0 };
        }

        // Two rolling rows of the dynamic-programming matrix.
        let mut previous: Vec<usize> = (0..=n).collect();
        let mut current = vec![0usize; n + 1];
        for j in 1..=m {
            let t_j = ta[j - 1];
            current[0] = j;
            for i in 1..=n {
                let cost = usize::from(sa[i - 1] != t_j);
                current[i] = (current[i - 1] + 1)
                    .min(previous[i] + 1)
                    .min(previous[i - 1] + cost);
            }
            std::mem::swap(&mut previous, &mut current);
        }
        1.0 - (previous[n] as f32 / n.max(m) as f32)
    }
}

/// Damerau-Levenshtein (optimal string alignment) similarity.
///
/// Lucene's `LuceneLevenshteinDistance`: adjacent transpositions count as a
/// single edit and characters are full Unicode code points, matching the metric
/// Lucene's `FuzzyTermsEnum` scores with. The score is
/// `1 - edits / min(len(s1), len(s2))`, so it can fall outside `[0, 1]` for
/// strings of very different lengths.
#[derive(Clone, Copy, Debug, Default)]
pub struct LuceneLevenshteinDistance;

impl LuceneLevenshteinDistance {
    /// Creates a Damerau-Levenshtein similarity.
    pub const fn new() -> Self {
        LuceneLevenshteinDistance
    }
}

impl StringDistance for LuceneLevenshteinDistance {
    fn distance(&self, target: &str, other: &str) -> f32 {
        let target: Vec<u32> = target.chars().map(u32::from).collect();
        let other: Vec<u32> = other.chars().map(u32::from).collect();
        let n = target.len();
        let m = other.len();
        if n == 0 || m == 0 {
            // Lucene returns a raw distance here rather than a similarity; the
            // asymmetry is part of the metric's observable behaviour.
            return if n == m { 0.0 } else { n.max(m) as f32 };
        }

        let mut d = vec![vec![0usize; m + 1]; n + 1];
        for (i, row) in d.iter_mut().enumerate() {
            row[0] = i;
        }
        for (j, cell) in d[0].iter_mut().enumerate() {
            *cell = j;
        }
        for j in 1..=m {
            let t_j = other[j - 1];
            for i in 1..=n {
                let cost = usize::from(target[i - 1] != t_j);
                d[i][j] = (d[i - 1][j] + 1)
                    .min(d[i][j - 1] + 1)
                    .min(d[i - 1][j - 1] + cost);
                // A transposition of the last two characters.
                if i > 1 && j > 1 && target[i - 1] == other[j - 2] && target[i - 2] == other[j - 1]
                {
                    d[i][j] = d[i][j].min(d[i - 2][j - 2] + cost);
                }
            }
        }
        1.0 - (d[n][m] as f32 / m.min(n) as f32)
    }
}

/// N-gram edit similarity, Lucene's `NGramDistance`.
///
/// Based on Kondrak's "N-gram similarity and distance": the strings are
/// compared through their overlapping n-grams, with a null-character prefix of
/// `n - 1` so the first character sits in as many n-grams as a middle one.
/// Prefix matches are discounted so unrelated strings score `0.0`.
#[derive(Clone, Copy, Debug)]
pub struct NGramDistance {
    n: usize,
}

impl Default for NGramDistance {
    fn default() -> Self {
        NGramDistance::bigram()
    }
}

impl NGramDistance {
    /// Creates an n-gram similarity using n-grams of size `n`.
    ///
    /// # Panics
    ///
    /// Panics if `n` is `0`.
    pub fn new(n: usize) -> Self {
        assert!(n > 0, "ngram size must be positive");
        NGramDistance { n }
    }

    /// Creates an n-gram similarity using bigrams, the default.
    pub const fn bigram() -> Self {
        NGramDistance { n: 2 }
    }

    /// The n-gram size in use.
    pub const fn size(&self) -> usize {
        self.n
    }
}

impl StringDistance for NGramDistance {
    fn distance(&self, source: &str, target: &str) -> f32 {
        let source = utf16(source);
        let target = utf16(target);
        let sl = source.len();
        let tl = target.len();
        if sl == 0 || tl == 0 {
            return if sl == tl { 1.0 } else { 0.0 };
        }
        let n = self.n;

        // Shorter than one n-gram on either side: a positional character match.
        if sl < n || tl < n {
            let shared = (0..sl.min(tl)).filter(|&i| source[i] == target[i]).count();
            return shared as f32 / sl.max(tl) as f32;
        }

        // `sa` is `source` prefixed with `n - 1` null characters.
        let mut sa = vec![0u16; sl + n - 1];
        sa[n - 1..].copy_from_slice(&source);

        let mut previous: Vec<f32> = (0..=sl).map(|i| i as f32).collect();
        let mut current = vec![0f32; sl + 1];
        for j in 1..=tl {
            // The j-th n-gram of `target`, null-padded at its front.
            let gram: Vec<u16> = if j < n {
                let mut gram = vec![0u16; n];
                gram[n - j..].copy_from_slice(&target[..j]);
                gram
            } else {
                target[j - n..j].to_vec()
            };
            current[0] = j as f32;
            for i in 1..=sl {
                let mut cost = 0usize;
                let mut compared = n;
                for (ni, &gram_char) in gram.iter().enumerate() {
                    if sa[i - 1 + ni] != gram_char {
                        cost += 1;
                    } else if sa[i - 1 + ni] == 0 {
                        // A match on the null prefix is discounted.
                        compared -= 1;
                    }
                }
                let edit_cost = cost as f32 / compared as f32;
                current[i] = (current[i - 1] + 1.0)
                    .min(previous[i] + 1.0)
                    .min(previous[i - 1] + edit_cost);
            }
            std::mem::swap(&mut previous, &mut current);
        }
        1.0 - (previous[sl] / tl.max(sl) as f32)
    }
}

/// Jaro-Winkler name similarity, Lucene's `JaroWinklerDistance`.
///
/// The Jaro similarity, boosted by a bonus proportional to the length of the
/// shared prefix once the score clears a threshold. The default threshold is
/// `0.7`; any threshold above `1.0` disables the bonus and yields plain Jaro.
#[derive(Clone, Copy, Debug)]
pub struct JaroWinklerDistance {
    threshold: f32,
}

impl Default for JaroWinklerDistance {
    fn default() -> Self {
        JaroWinklerDistance::new()
    }
}

impl JaroWinklerDistance {
    /// Creates a Jaro-Winkler similarity with Lucene's default threshold `0.7`.
    pub const fn new() -> Self {
        JaroWinklerDistance { threshold: 0.7 }
    }

    /// The similarity below which the Winkler prefix bonus is not applied.
    pub const fn threshold(&self) -> f32 {
        self.threshold
    }

    /// Sets the prefix-bonus threshold.
    ///
    /// The bonus applies only when the plain Jaro score is at least the
    /// threshold, so a value above `1.0` disables it and returns plain Jaro.
    /// (Lucene's javadoc suggests a negative value for the same purpose, but its
    /// comparison runs the other way and always boosts.)
    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold;
        self
    }

    /// The Jaro match window: half the longer string, minus one.
    ///
    /// Returns `(matches, transpositions, prefix, max_len)` where
    /// `transpositions` is already halved, matching Lucene's `matches`.
    fn matches(s1: &[u16], s2: &[u16]) -> (usize, usize, usize, usize) {
        let (max, min) = if s1.len() > s2.len() {
            (s1, s2)
        } else {
            (s2, s1)
        };
        let range = (max.len() / 2).saturating_sub(1);

        let mut matched_in_min = vec![false; min.len()];
        let mut matched_in_max = vec![false; max.len()];
        let mut matches = 0usize;
        for mi in 0..min.len() {
            let candidate = min[mi];
            let start = mi.saturating_sub(range);
            let end = (mi + range + 1).min(max.len());
            for xi in start..end {
                if !matched_in_max[xi] && candidate == max[xi] {
                    matched_in_min[mi] = true;
                    matched_in_max[xi] = true;
                    matches += 1;
                    break;
                }
            }
        }

        let min_matches: Vec<u16> = (0..min.len())
            .filter(|&i| matched_in_min[i])
            .map(|i| min[i])
            .collect();
        let max_matches: Vec<u16> = (0..max.len())
            .filter(|&i| matched_in_max[i])
            .map(|i| max[i])
            .collect();
        let transpositions = min_matches
            .iter()
            .zip(&max_matches)
            .filter(|(left, right)| left != right)
            .count();

        let mut prefix = 0usize;
        for mi in 0..min.len() {
            if s1[mi] == s2[mi] {
                prefix += 1;
            } else {
                break;
            }
        }
        (matches, transpositions / 2, prefix, max.len())
    }
}

impl StringDistance for JaroWinklerDistance {
    fn distance(&self, s1: &str, s2: &str) -> f32 {
        let s1 = utf16(s1);
        let s2 = utf16(s2);
        let (matches, transpositions, prefix, max_len) = Self::matches(&s1, &s2);
        if matches == 0 {
            return 0.0;
        }
        let m = matches as f32;
        let jaro =
            (m / s1.len() as f32 + m / s2.len() as f32 + (m - transpositions as f32) / m) / 3.0;
        if jaro < self.threshold {
            jaro
        } else {
            let bonus = 0.1f32.min(1.0 / max_len as f32) * prefix as f32;
            jaro + bonus * (1.0 - jaro)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::document::{Document, Field};
    use crate::index::{IndexReader, IndexWriter, IndexWriterConfig};
    use crate::store::RamDirectory;

    use super::*;

    fn searcher() -> IndexSearcher {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        // "quick" appears three times, "quack" once, "quik" once.
        for body in ["quick brown", "quick red", "quick blue", "quack", "quik"] {
            let mut document = Document::new();
            document.add(Field::text("body", body));
            writer.add_document(document).unwrap();
        }
        writer.commit().unwrap();
        writer.close().unwrap();
        IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
    }

    #[test]
    fn suggests_close_terms_by_frequency() {
        let searcher = searcher();
        let suggestions = DirectSpellChecker::new()
            .suggest_similar(&searcher, "body", "quic", 5)
            .unwrap();
        // "quick" (distance 1, freq 3) outranks "quik" (distance 0? excluded) and
        // "quack" (distance 2).
        assert_eq!(suggestions.first().map(String::as_str), Some("quick"));
        assert!(suggestions.contains(&"quack".to_string()));
        // The query term itself is never suggested.
        assert!(!suggestions.contains(&"quic".to_string()));
    }

    #[test]
    fn max_edits_and_min_doc_freq_filter() {
        let searcher = searcher();
        let strict = DirectSpellChecker::new()
            .with_max_edits(1)
            .suggest_similar(&searcher, "body", "quic", 5)
            .unwrap();
        assert_eq!(strict, vec!["quick".to_string(), "quik".to_string()]);

        let popular = DirectSpellChecker::new()
            .with_min_doc_freq(2)
            .suggest_similar(&searcher, "body", "quic", 5)
            .unwrap();
        assert_eq!(popular, vec!["quick".to_string()]);
    }

    #[test]
    fn suggest_words_reports_score_and_frequency() {
        let searcher = searcher();
        let checker = DirectSpellChecker::new().with_max_edits(1);
        // The default metric is Lucene's internal Damerau-Levenshtein, scaled by
        // the shorter length, so a one-edit suggestion scores 1 - 1/4 = 0.75.
        assert_eq!(checker.distance().distance("quic", "quick"), 0.75);
        assert_eq!(checker.accuracy(), 0.5);

        let words = checker.suggest_words(&searcher, "body", "quic", 5).unwrap();
        assert_eq!(
            words,
            vec![
                SuggestWord::new("quick", 3, 0.75),
                SuggestWord::new("quik", 1, 0.75),
            ]
        );
    }

    #[test]
    fn suggest_words_ranks_by_the_configured_distance() {
        let searcher = searcher();
        // The default metric puts "quick" first; the trigram metric favours the
        // equal-length "quik", which shares the "qui" run plus its own trigram.
        let default_first = DirectSpellChecker::new()
            .suggest_words(&searcher, "body", "quic", 5)
            .unwrap()
            .remove(0);
        assert_eq!(default_first.string, "quick");

        let checker = DirectSpellChecker::new()
            .with_distance(NGramDistance::new(3))
            .with_accuracy(0.0);
        let words = checker.suggest_words(&searcher, "body", "quic", 5).unwrap();
        assert_eq!(words.first().map(|word| word.string.as_str()), Some("quik"));
        // Whatever the metric, the result is ordered by descending score.
        assert!(
            words.windows(2).all(|pair| pair[0].score >= pair[1].score),
            "expected descending scores, got {words:?}"
        );
        // A high accuracy threshold drops everything but an exact match, and the
        // query term itself is never a candidate.
        let strict = checker.with_accuracy(0.95);
        assert!(
            strict
                .suggest_words(&searcher, "body", "quic", 5)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn lower_case_terms_folds_the_query() {
        let searcher = searcher();
        let folded = DirectSpellChecker::new()
            .suggest_similar(&searcher, "body", "QUIC", 5)
            .unwrap();
        assert_eq!(folded.first().map(String::as_str), Some("quick"));

        // With folding off, the uppercase query no longer matches the lowercase
        // dictionary terms.
        let exact = DirectSpellChecker::new()
            .with_lower_case_terms(false)
            .suggest_similar(&searcher, "body", "QUIC", 5)
            .unwrap();
        assert!(exact.is_empty());
    }

    #[test]
    fn suggest_mode_when_not_in_index_skips_known_terms() {
        let searcher = searcher();
        let checker = DirectSpellChecker::new();
        // "quick" is indexed, so the default mode returns nothing.
        assert!(
            checker
                .suggest_similar(&searcher, "body", "quick", 5)
                .unwrap()
                .is_empty()
        );
        // A term that is absent falls through to the candidates as before.
        assert!(
            !checker
                .suggest_similar(&searcher, "body", "quic", 5)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn suggest_mode_always_ignores_the_query_term_frequency() {
        let searcher = searcher();
        let mut suggestions = DirectSpellChecker::new()
            .suggest_similar_with_mode(&searcher, "body", "quick", 5, SuggestMode::Always)
            .unwrap();
        suggestions.sort();
        // The one-edit neighbours are offered even though the query term is in
        // the index; the term itself still never appears.
        assert_eq!(suggestions, vec!["quack".to_string(), "quik".to_string()]);
    }

    #[test]
    fn suggest_mode_more_popular_requires_a_higher_frequency() {
        let searcher = searcher();
        let checker = DirectSpellChecker::new();
        // "quik" and "quack" both occur once, below "quick"'s three documents,
        // so none of its neighbours outranks it.
        assert!(
            checker
                .suggest_similar_with_mode(&searcher, "body", "quick", 5, SuggestMode::MorePopular)
                .unwrap()
                .is_empty()
        );
        // From the rarer "quik", "quick" is a strictly more popular neighbour.
        assert_eq!(
            checker
                .suggest_similar_with_mode(&searcher, "body", "quik", 5, SuggestMode::MorePopular)
                .unwrap(),
            vec!["quick".to_string()]
        );
    }

    /// Compares with Lucene's own tolerance of `0.001`.
    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.001,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn levenshtein_distance_matches_lucene() {
        let distance = LevenshteinDistance::new();
        assert_close(distance.distance("al", "al"), 1.0);
        assert_close(distance.distance("martha", "marhta"), 0.6666);
        assert_close(distance.distance("jones", "johnson"), 0.4285);
        assert_close(distance.distance("abcvwxyz", "cabvwxyz"), 0.75);
        assert_close(distance.distance("dwayne", "duane"), 0.666);
        assert_close(distance.distance("dixon", "dicksonx"), 0.5);
        assert_close(distance.distance("six", "ten"), 0.0);
        // Empty strings: equal is a perfect score, otherwise no similarity.
        assert_close(distance.distance("", ""), 1.0);
        assert_close(distance.distance("", "al"), 0.0);
    }

    #[test]
    fn lucene_levenshtein_distance_counts_transpositions() {
        let distance = LuceneLevenshteinDistance::new();
        assert_close(distance.distance("al", "al"), 1.0);
        // A single adjacent transposition, scaled by the shorter length.
        assert_close(distance.distance("ab", "ba"), 0.5);
        // "ab" and "bca" are distance 3, per Lucene's own documentation; with
        // the shorter length as the divisor this drops below zero.
        assert_close(distance.distance("ab", "bca"), -0.5);
        // Lucene returns a raw distance in the empty case, not a similarity.
        assert_close(distance.distance("", ""), 0.0);
        assert_close(distance.distance("", "ab"), 2.0);
    }

    #[test]
    fn ngram_distance_matches_lucene() {
        let bigram = NGramDistance::new(2);
        assert_eq!(bigram.size(), 2);
        assert_close(bigram.distance("al", "al"), 1.0);
        assert_close(bigram.distance("a", "a"), 1.0);
        assert_close(bigram.distance("b", "a"), 0.0);
        // Shorter than one n-gram on the left: a positional character match.
        assert_close(bigram.distance("a", "aa"), 0.5);
        assert_close(bigram.distance("martha", "marhta"), 0.6666);
        assert_close(bigram.distance("jones", "johnson"), 0.4285);
        assert_close(bigram.distance("natural", "contrary"), 0.25);
        assert_close(bigram.distance("abcvwxyz", "cabvwxyz"), 0.625);
        assert_close(bigram.distance("dwayne", "duane"), 0.5833);
        assert_close(bigram.distance("dixon", "dicksonx"), 0.5);
        assert_close(bigram.distance("six", "ten"), 0.0);
        assert_close(bigram.distance("", "al"), 0.0);

        let trigram = NGramDistance::new(3);
        assert_close(trigram.distance("martha", "marhta"), 0.7222);
        assert_close(trigram.distance("jones", "johnson"), 0.4762);
        assert_close(trigram.distance("abcvwxyz", "cabvwxyz"), 0.5625);
        assert_close(trigram.distance("dwayne", "duane"), 0.5277);
    }

    #[test]
    fn jaro_winkler_distance_matches_lucene() {
        let distance = JaroWinklerDistance::new();
        assert_eq!(distance.threshold(), 0.7);
        assert_eq!(distance.distance("al", "al"), 1.0);
        assert!(distance.distance("martha", "marhta") > 0.961);
        assert!(distance.distance("martha", "marhta") < 0.962);
        assert!(distance.distance("jones", "johnson") > 0.832);
        assert!(distance.distance("jones", "johnson") < 0.833);
        assert!(distance.distance("abcvwxyz", "cabvwxyz") > 0.958);
        assert!(distance.distance("abcvwxyz", "cabvwxyz") < 0.959);
        assert!(distance.distance("dwayne", "duane") > 0.84);
        assert!(distance.distance("dwayne", "duane") < 0.841);
        assert!(distance.distance("dixon", "dicksonx") > 0.813);
        assert!(distance.distance("dixon", "dicksonx") < 0.814);
        assert_eq!(distance.distance("fvie", "ten"), 0.0);

        // Ranking by the metric: a closer misspelling scores higher.
        let near = distance.distance("zac ephron", "zac efron");
        let far = distance.distance("zac ephron", "kai ephron");
        assert!(near > far);
    }

    #[test]
    fn jaro_winkler_threshold_disables_the_prefix_bonus() {
        let default = JaroWinklerDistance::new();
        // The bonus is applied only when `jaro >= threshold`; a threshold above
        // one therefore yields the plain Jaro score.
        let plain_jaro = JaroWinklerDistance::new().with_threshold(1.0);
        // "martha"/"marhta" share a three-character prefix, so the default
        // boosts the plain Jaro score while a raised threshold does not.
        let boosted = default.distance("martha", "marhta");
        let plain = plain_jaro.distance("martha", "marhta");
        assert!(boosted > plain);
        // The plain Jaro value for this pair is 0.9444…
        assert!((plain - 0.9444).abs() < 0.001);
    }

    #[test]
    fn string_distances_are_usable_as_trait_objects() {
        let distances: Vec<Box<dyn StringDistance>> = vec![
            Box::new(LevenshteinDistance::new()),
            Box::new(LuceneLevenshteinDistance::new()),
            Box::new(NGramDistance::bigram()),
            Box::new(JaroWinklerDistance::new()),
        ];
        for distance in &distances {
            // Every metric scores identical strings highest and symmetric pairs
            // equally.
            assert_close(distance.distance("abc", "abc"), 1.0);
            assert_close(
                distance.distance("abc", "abd"),
                distance.distance("abd", "abc"),
            );
        }
    }
}
