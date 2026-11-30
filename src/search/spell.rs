//! Term spelling suggestions, Lucene's `search.spell.DirectSpellChecker`.
//!
//! [`DirectSpellChecker`] walks a field's term dictionary, keeps the terms
//! within a small edit distance of the query term, and returns them ordered by
//! document frequency. It needs no separate dictionary: the index's own terms
//! are the candidate set.

use crate::error::Result;

use super::IndexSearcher;
use super::query::within_edits;

/// Suggests alternative terms by edit distance over the index's dictionary.
#[derive(Clone, Copy, Debug)]
pub struct DirectSpellChecker {
    max_edits: usize,
    min_doc_freq: i32,
}

impl Default for DirectSpellChecker {
    fn default() -> Self {
        DirectSpellChecker::new()
    }
}

impl DirectSpellChecker {
    /// Creates a checker using Lucene's default edit distance of `2`.
    pub const fn new() -> Self {
        DirectSpellChecker {
            max_edits: 2,
            min_doc_freq: 0,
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

    /// Returns up to `num_suggestions` terms close to `term`.
    ///
    /// Suggestions are ordered by decreasing document frequency, then
    /// lexicographically, and never include `term` itself.
    pub fn suggest_similar(
        &self,
        searcher: &IndexSearcher,
        field: &str,
        term: &str,
        num_suggestions: usize,
    ) -> Result<Vec<String>> {
        let reader = searcher.reader();
        let needle: Vec<char> = term.chars().collect();

        let mut candidates: Vec<(String, i32)> = Vec::new();
        for candidate in reader.terms(field) {
            if candidate == term {
                continue;
            }
            let chars: Vec<char> = candidate.chars().collect();
            if !within_edits(&needle, &chars, self.max_edits) {
                continue;
            }
            let doc_freq = reader.doc_freq(field, &candidate);
            if doc_freq < self.min_doc_freq {
                continue;
            }
            candidates.push((candidate, doc_freq));
        }

        candidates.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
        candidates.truncate(num_suggestions);
        Ok(candidates.into_iter().map(|(term, _)| term).collect())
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
}
