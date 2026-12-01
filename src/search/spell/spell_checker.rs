//! A spell checker backed by its own index, Lucene's `search.spell.SpellChecker`.
//!
//! Unlike [`DirectSpellChecker`](super::DirectSpellChecker), which reads the
//! terms of the index being searched, a [`SpellChecker`] owns a *separate*
//! dictionary index. Words from a [`Dictionary`] are indexed with their n-grams
//! ([`index_dictionary`](SpellChecker::index_dictionary)); a query is then
//! turned into an n-gram `BooleanQuery` over that index, and the best few hits
//! are re-ranked by a [`StringDistance`].

use std::collections::BTreeSet;
use std::fmt;

use crate::document::{Document, Field, FieldType};
use crate::error::Result;
use crate::index::{IndexOptions, IndexReader, IndexWriter, IndexWriterConfig, OpenMode};
use crate::search::{BooleanQuery, BoostQuery, IndexSearcher, Occur, TermQuery};
use crate::store::Directory;
use crate::suggest::Dictionary;

use super::{
    LevenshteinDistance, StringDistance, SuggestMode, SuggestWord, SuggestWordComparator,
    SuggestWordQueue,
};

/// The field a dictionary word is stored in, Lucene's `F_WORD`. Lucene stores
/// one word per document, so this port does the same.
pub const F_WORD: &str = "word";

/// The field type of the stored, indexed original word: Lucene's
/// `StringField(F_WORD, text, Field.Store.YES)`.
const fn word_field_type() -> FieldType {
    FieldType::new()
        .set_indexed(true)
        .set_stored(true)
        .set_omit_norms(true)
        .set_index_options(IndexOptions::Docs)
}

/// The field type of an n-gram term: Lucene's `StringField.TYPE_NOT_STORED`
/// with `DOCS_AND_FREQS` index options, so the frequencies score the query.
const fn gram_field_type() -> FieldType {
    FieldType::new()
        .set_indexed(true)
        .set_omit_norms(true)
        .set_index_options(IndexOptions::DocsAndFreqs)
}

/// A checker of terms against its own dictionary index, Lucene's
/// `search.spell.SpellChecker`.
///
/// The index lives in the [`Directory`] the checker was built over. Building it
/// is a two-step process, exactly as in Lucene: [`index_dictionary`] fills it
/// from a [`Dictionary`], then [`exist`] and [`suggest_similar`] query it.
///
/// [`index_dictionary`]: SpellChecker::index_dictionary
/// [`exist`]: SpellChecker::exist
/// [`suggest_similar`]: SpellChecker::suggest_similar
pub struct SpellChecker {
    directory: Box<dyn Directory>,
    searcher: IndexSearcher,
    accuracy: f32,
    distance: Box<dyn StringDistance>,
    comparator: SuggestWordComparator,
    b_start: f32,
    b_end: f32,
    closed: bool,
}

impl fmt::Debug for SpellChecker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SpellChecker")
            .field("accuracy", &self.accuracy)
            .field("distance", &self.distance)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl SpellChecker {
    /// The default minimum similarity a suggestion must reach, Lucene's
    /// `DEFAULT_ACCURACY`.
    pub const DEFAULT_ACCURACY: f32 = 0.5;

    /// Creates a checker over `directory` using a [`LevenshteinDistance`] and
    /// the default score-then-frequency ordering, Lucene's one-argument
    /// constructor.
    ///
    /// The directory is opened if it already holds an index; an empty directory
    /// simply yields an empty dictionary.
    pub fn new(directory: Box<dyn Directory>) -> Result<Self> {
        SpellChecker::with_comparator(
            directory,
            Box::new(LevenshteinDistance::new()),
            SuggestWordQueue::DEFAULT_COMPARATOR,
        )
    }

    /// Creates a checker over `directory` with an explicit [`StringDistance`],
    /// Lucene's `SpellChecker(Directory, StringDistance)`.
    pub fn with_distance(
        directory: Box<dyn Directory>,
        distance: Box<dyn StringDistance>,
    ) -> Result<Self> {
        SpellChecker::with_comparator(directory, distance, SuggestWordQueue::DEFAULT_COMPARATOR)
    }

    /// Creates a checker over `directory` with an explicit metric and ordering,
    /// Lucene's three-argument constructor.
    pub fn with_comparator(
        directory: Box<dyn Directory>,
        distance: Box<dyn StringDistance>,
        comparator: SuggestWordComparator,
    ) -> Result<Self> {
        let reader = IndexReader::open(directory.clone_box())?;
        Ok(SpellChecker {
            directory,
            searcher: IndexSearcher::new(reader),
            accuracy: SpellChecker::DEFAULT_ACCURACY,
            distance,
            comparator,
            b_start: 2.0,
            b_end: 1.0,
            closed: false,
        })
    }

    /// The minimum similarity a suggestion must reach, Lucene's `getAccuracy`.
    pub fn accuracy(&self) -> f32 {
        self.accuracy
    }

    /// Sets the minimum similarity a suggestion must reach, Lucene's
    /// `setAccuracy`. Lucene accepts any value here; this port does too.
    pub fn set_accuracy(&mut self, accuracy: f32) {
        self.accuracy = accuracy;
    }

    /// The metric used to score candidates.
    pub fn distance(&self) -> &dyn StringDistance {
        &*self.distance
    }

    /// Replaces the metric used to score candidates.
    pub fn set_distance(&mut self, distance: Box<dyn StringDistance>) {
        self.distance = distance;
    }

    /// The ordering used to rank candidates.
    pub fn comparator(&self) -> SuggestWordComparator {
        self.comparator
    }

    /// Replaces the ordering used to rank candidates.
    pub fn set_comparator(&mut self, comparator: SuggestWordComparator) {
        self.comparator = comparator;
    }

    /// The boost a word's leading n-gram clause carries, Lucene's `bStart`.
    pub fn start_boost(&self) -> f32 {
        self.b_start
    }

    /// Sets the boost of a word's leading n-gram clause; `0.0` disables it.
    pub fn set_start_boost(&mut self, boost: f32) {
        self.b_start = boost;
    }

    /// The boost a word's trailing n-gram clause carries, Lucene's `bEnd`.
    pub fn end_boost(&self) -> f32 {
        self.b_end
    }

    /// Sets the boost of a word's trailing n-gram clause; `0.0` disables it.
    pub fn set_end_boost(&mut self, boost: f32) {
        self.b_end = boost;
    }

    /// The number of terms in the dictionary index.
    pub fn num_words(&self) -> i32 {
        self.searcher.reader().num_docs()
    }

    /// Fails when the checker has been closed, Lucene's `ensureOpen`.
    fn ensure_open(&self) -> Result<()> {
        if self.closed {
            return Err(crate::error::Error::Other(
                "spell checker has been closed".to_string(),
            ));
        }
        Ok(())
    }

    /// Whether `word` is in the dictionary, Lucene's `exist`.
    pub fn exist(&self, word: &str) -> Result<bool> {
        self.ensure_open()?;
        Ok(self.searcher.reader().doc_freq(F_WORD, word) > 0)
    }

    /// Empties the dictionary index, Lucene's `clearIndex`.
    pub fn clear_index(&mut self) -> Result<()> {
        self.ensure_open()?;
        let config = IndexWriterConfig::default().with_open_mode(OpenMode::Create);
        let mut writer = IndexWriter::create(config, self.directory.clone_box())?;
        writer.close()?;
        self.swap_searcher()
    }

    /// Indexes every word of `dict` that is not already present, Lucene's
    /// `indexDictionary`.
    ///
    /// `config` supplies the analyzer and open mode of the dictionary index;
    /// `full_merge` merges the index into a single segment afterwards. Words
    /// shorter than three characters are skipped, as are words already present,
    /// matching Lucene's duplicate check against the existing terms.
    pub fn index_dictionary(
        &mut self,
        dict: &dyn Dictionary,
        config: IndexWriterConfig,
        full_merge: bool,
    ) -> Result<()> {
        self.ensure_open()?;
        let mut writer = IndexWriter::create(config, self.directory.clone_box())?;
        let existing: BTreeSet<String> = self.searcher.reader().terms(F_WORD).into_iter().collect();

        let mut iterator = dict.entry_iterator();
        while let Some(entry) = iterator.next()? {
            let word = entry.term;
            let len = word.chars().count();
            if len < 3 {
                continue; // too short; "too long" is fine, as in Lucene
            }
            if existing.contains(&word) {
                continue;
            }
            writer.add_document(create_document(&word, min_ngram(len), max_ngram(len)))?;
        }

        if full_merge {
            writer.force_merge()?;
        }
        writer.close()?;
        self.swap_searcher()
    }

    /// Suggests up to `num_sug` corrections for `word`, Lucene's three-argument
    /// `suggestSimilar`.
    ///
    /// Uses the checker's accuracy and the [`SuggestMode::WhenNotInIndex`]
    /// default, with no secondary index.
    ///
    /// [`SuggestMode::WhenNotInIndex`]: SuggestMode::WhenNotInIndex
    pub fn suggest_similar(&self, word: &str, num_sug: usize) -> Result<Vec<String>> {
        self.suggest_similar_with_accuracy(word, num_sug, self.accuracy)
    }

    /// Suggests up to `num_sug` corrections for `word` at a given `accuracy`,
    /// Lucene's three-argument overload with an explicit accuracy.
    pub fn suggest_similar_with_accuracy(
        &self,
        word: &str,
        num_sug: usize,
        accuracy: f32,
    ) -> Result<Vec<String>> {
        self.suggest_similar_in(word, num_sug, None, SuggestMode::Always, accuracy)
    }

    /// Suggests up to `num_sug` corrections for `word`, optionally filtering
    /// and weighing candidates against a secondary index, Lucene's six-argument
    /// `suggestSimilar`.
    ///
    /// When no index is given — or `mode` is [`SuggestMode::Always`] — the
    /// candidates are ordered purely by edit distance. Otherwise `reader` and
    /// `field` supply each candidate's document frequency: `field`'s frequency
    /// for `word` is the popularity floor, and a candidate must appear in the
    /// field at least once.
    ///
    /// [`SuggestMode::Always`]: SuggestMode::Always
    pub fn suggest_similar_in(
        &self,
        word: &str,
        num_sug: usize,
        index: Option<(&IndexReader, &str)>,
        suggest_mode: SuggestMode,
        accuracy: f32,
    ) -> Result<Vec<String>> {
        self.ensure_open()?;
        let mode = match index {
            Some(_) if suggest_mode != SuggestMode::Always => suggest_mode,
            _ => SuggestMode::Always,
        };
        let index = match mode {
            SuggestMode::Always => None,
            _ => index,
        };

        let length_word = word.chars().count();
        let freq = match index {
            Some((reader, field)) => reader.doc_freq(field, word),
            None => 0,
        };
        let goal_freq = if mode == SuggestMode::MorePopular {
            freq
        } else {
            0
        };
        // A word already in the index is its own best correction.
        if mode == SuggestMode::WhenNotInIndex && freq > 0 {
            return Ok(vec![word.to_string()]);
        }

        let mut query = BooleanQuery::new();
        for ng in min_ngram(length_word)..=max_ngram(length_word) {
            let grams = form_grams(word, ng);
            if grams.is_empty() {
                continue;
            }
            if self.b_start > 0.0 {
                add_boost(
                    &mut query,
                    format!("start{ng}"),
                    grams[0].clone(),
                    self.b_start,
                );
            }
            if self.b_end > 0.0 {
                add_boost(
                    &mut query,
                    format!("end{ng}"),
                    grams[grams.len() - 1].clone(),
                    self.b_end,
                );
            }
            let key = format!("gram{ng}");
            for gram in &grams {
                add_plain(&mut query, key.clone(), gram.clone());
            }
        }

        // More hits than needed, since the distance filter prunes some.
        let max_hits = 10 * num_sug;
        let top = self.searcher.search(&query, max_hits)?;
        let mut queue = SuggestWordQueue::with_comparator(num_sug, self.comparator);
        let mut accuracy = accuracy;
        let stop = top.score_docs.len().min(max_hits);
        for hit in top.score_docs.iter().take(stop) {
            let Some(string) = self.searcher.reader().stored_field(hit.doc, F_WORD) else {
                continue;
            };
            let string = string.to_string();
            if string == word {
                continue; // never suggest a word for itself
            }

            let score = self.distance.distance(word, &string);
            if score < accuracy {
                continue;
            }

            let mut freq = 0;
            if let Some((reader, field)) = index {
                freq = reader.doc_freq(field, &string);
                if (mode == SuggestMode::MorePopular && goal_freq > freq) || freq < 1 {
                    continue;
                }
            }

            queue.insert_with_overflow(SuggestWord::new(string, freq, score));
            if queue.size() == num_sug {
                // Keep the weakest score as the floor for later candidates.
                accuracy = queue.top().map(|word| word.score).unwrap_or(accuracy);
            }
        }

        // Drained least first, so the best suggestion lands at index zero.
        let mut list = vec![String::new(); queue.size()];
        for slot in list.iter_mut().rev() {
            *slot = queue.pop().map(|word| word.string).unwrap_or_default();
        }
        Ok(list)
    }

    /// Closes the checker, Lucene's `close`.
    ///
    /// The dictionary index is not deleted; a later checker can reopen it.
    pub fn close(&mut self) {
        self.closed = true;
    }

    /// Re-opens the searcher over the dictionary index, Lucene's
    /// `swapSearcher`.
    fn swap_searcher(&mut self) -> Result<()> {
        let reader = IndexReader::open(self.directory.clone_box())?;
        self.searcher = IndexSearcher::new(reader);
        Ok(())
    }
}

/// Adds a should clause scoring at `boost`, Lucene's `add(q, name, value, boost)`.
fn add_boost(query: &mut BooleanQuery, name: String, value: String, boost: f32) {
    let term = TermQuery::new(name, value);
    query.add(
        Occur::Should,
        Box::new(BoostQuery::new(Box::new(term), boost)),
    );
}

/// Adds an unboosted should clause, Lucene's `add(q, name, value)`.
fn add_plain(query: &mut BooleanQuery, name: String, value: String) {
    query.add(Occur::Should, Box::new(TermQuery::new(name, value)));
}

/// Every n-gram of length `ng`, duplicates kept, Lucene's `formGrams`.
fn form_grams(text: &str, ng: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < ng {
        return Vec::new();
    }
    (0..=chars.len() - ng)
        .map(|start| chars[start..start + ng].iter().collect())
        .collect()
}

/// The shortest n-gram length indexed for a word of length `len`, Lucene's
/// `getMin`.
fn min_ngram(len: usize) -> usize {
    if len > 5 {
        3
    } else if len == 5 {
        2
    } else {
        1
    }
}

/// The longest n-gram length indexed for a word of length `len`, Lucene's
/// `getMax`.
fn max_ngram(len: usize) -> usize {
    if len > 5 {
        4
    } else if len == 5 {
        3
    } else {
        len.min(2)
    }
}

/// Builds the dictionary document for `text`, Lucene's `createDocument`: the
/// stored word plus its indexed n-grams.
fn create_document(text: &str, ng1: usize, ng2: usize) -> Document {
    let mut document = Document::new();
    document.add(Field::with_type(F_WORD, text, word_field_type()));
    add_gram(text, &mut document, ng1, ng2);
    document
}

/// Adds `text`'s n-grams to `document`, Lucene's `addGram`.
///
/// For each length, every gram is indexed under `gram{ng}`; the leading gram
/// also under `start{ng}` and the trailing one under `end{ng}`. All are single
/// terms, so the corresponding field types omit norms.
fn add_gram(text: &str, document: &mut Document, ng1: usize, ng2: usize) {
    let len = text.chars().count();
    for ng in ng1..=ng2 {
        let key = format!("gram{ng}");
        let mut end = None;
        if len < ng {
            continue;
        }
        for start in 0..=len - ng {
            let gram: String = text.chars().skip(start).take(ng).collect();
            document.add(Field::with_type(
                key.clone(),
                gram.clone(),
                gram_field_type(),
            ));
            if start == 0 {
                document.add(Field::with_type(
                    format!("start{ng}"),
                    gram.clone(),
                    gram_field_type(),
                ));
            }
            end = Some(gram);
        }
        if let Some(end) = end {
            document.add(Field::with_type(format!("end{ng}"), end, gram_field_type()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::spell::PlainTextDictionary;
    use crate::store::RamDirectory;

    /// A checker over a fresh directory holding `words`.
    fn checker(words: &[&str]) -> SpellChecker {
        let mut checker = SpellChecker::new(Box::new(RamDirectory::new())).unwrap();
        let dictionary = PlainTextDictionary::parse(&words.join("\n"));
        let config = IndexWriterConfig::default().with_open_mode(OpenMode::Create);
        checker.index_dictionary(&dictionary, config, true).unwrap();
        checker
    }

    #[test]
    fn indexes_and_finds_dictionary_words() {
        let checker = checker(&["spell", "spelling", "spelt", "spill"]);
        assert!(checker.exist("spell").unwrap());
        assert!(checker.exist("spelling").unwrap());
        assert!(!checker.exist("speel").unwrap());
        assert_eq!(checker.num_words(), 4);
    }

    // The expected suggestions below were verified against Lucene 10.6's own
    // SpellChecker by `tools/spell_checker/java_oracle.sh`.
    #[test]
    fn suggests_close_words_by_edit_distance() {
        let checker = checker(&["book", "books", "look", "cook", "nook", "brook"]);
        assert_eq!(
            checker.suggest_similar("bokk", 2).unwrap(),
            ["book", "books"]
        );
    }

    #[test]
    fn higher_accuracy_keeps_fewer_suggestions() {
        let words = [
            "helpful",
            "helpfully",
            "helpless",
            "help",
            "hopeful",
            "healthful",
        ];
        let checker = checker(&words);
        assert_eq!(
            checker
                .suggest_similar_with_accuracy("helppful", 3, 0.8)
                .unwrap(),
            ["helpful"]
        );
        assert_eq!(
            checker
                .suggest_similar_with_accuracy("helppful", 4, 0.3)
                .unwrap(),
            ["helpful", "healthful", "helpfully", "hopeful"]
        );
    }

    #[test]
    fn never_suggests_the_word_itself() {
        // "apple" itself is skipped; the rest are ranked by edit distance.
        let checker = checker(&["apple", "apples", "apply", "ample", "maple", "ape"]);
        assert_eq!(
            checker.suggest_similar("apple", 3).unwrap(),
            ["apples", "ample", "apply"]
        );
    }

    #[test]
    fn words_shorter_than_three_characters_are_not_indexed() {
        let checker = checker(&["ab", "abc", "abcd", "abdomen", "about"]);
        assert_eq!(checker.num_words(), 4);
        assert!(!checker.exist("ab").unwrap());
        assert!(checker.exist("abc").unwrap());
    }

    #[test]
    fn query_lengths_choose_the_gram_range() {
        // A two-character query uses unigrams and bigrams.
        let short = checker(&["ab", "abc", "abcd", "abdomen", "about"]);
        assert_eq!(short.suggest_similar("ab", 3).unwrap(), ["abc", "abcd"]);
        // A long query uses trigrams and four-grams.
        let long = checker(&["abcdefgh", "abcdefghi", "abcdef", "abzdefgh", "abcdefgz"]);
        assert_eq!(
            long.suggest_similar("abcdefgh", 3).unwrap(),
            ["abcdefghi", "abcdefgz", "abzdefgh"]
        );
    }

    #[test]
    fn a_longer_query_still_finds_a_shorter_word() {
        let checker = checker(&["ab", "abc", "abcd", "abdomen", "about"]);
        assert!(
            checker
                .suggest_similar("ab", 3)
                .unwrap()
                .contains(&"abc".to_string())
        );
    }

    #[test]
    fn clear_index_empties_the_dictionary() {
        let mut checker = checker(&["spell", "spelling"]);
        assert_eq!(checker.num_words(), 2);
        checker.clear_index().unwrap();
        assert_eq!(checker.num_words(), 0);
        assert!(!checker.exist("spell").unwrap());
    }

    #[test]
    fn indexing_is_idempotent() {
        let mut checker = SpellChecker::new(Box::new(RamDirectory::new())).unwrap();
        let dictionary = PlainTextDictionary::parse("spell\nspelling\n");
        let config = IndexWriterConfig::default().with_open_mode(OpenMode::Create);
        checker.index_dictionary(&dictionary, config, true).unwrap();
        assert_eq!(checker.num_words(), 2);
        // Indexing the same dictionary again adds nothing.
        let config = IndexWriterConfig::default().with_open_mode(OpenMode::CreateOrAppend);
        checker.index_dictionary(&dictionary, config, true).unwrap();
        assert_eq!(checker.num_words(), 2);
    }

    #[test]
    fn a_closed_checker_refuses_to_query() {
        let mut checker = checker(&["spell", "spelling"]);
        checker.close();
        assert!(checker.exist("spell").is_err());
        assert!(checker.suggest_similar("spel", 3).is_err());
    }

    #[test]
    fn accuracy_and_distance_are_configurable() {
        let mut checker = checker(&["spell", "spelling"]);
        assert_eq!(checker.accuracy(), SpellChecker::DEFAULT_ACCURACY);
        checker.set_accuracy(0.9);
        assert_eq!(checker.accuracy(), 0.9);
        assert!(checker.distance().distance("spell", "spell") == 1.0);
    }

    #[test]
    fn form_grams_and_the_gram_range_match_lucene() {
        assert_eq!(form_grams("abcd", 2), ["ab", "bc", "cd"]);
        assert_eq!(form_grams("ab", 3), Vec::<String>::new());
        assert_eq!(min_ngram(4), 1);
        assert_eq!(max_ngram(4), 2);
        assert_eq!(min_ngram(5), 2);
        assert_eq!(max_ngram(5), 3);
        assert_eq!(min_ngram(6), 3);
        assert_eq!(max_ngram(6), 4);
    }
}
