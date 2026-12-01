//! A dictionary of an index field's frequent terms, Lucene's
//! `search.spell.HighFrequencyDictionary`.

use crate::index::IndexReader;
use crate::suggest::{BufferedInputIterator, InputEntry, InputIterator};

use super::Dictionary;

use std::fmt;

/// A dictionary of the terms of one field that occur in at least a fraction of
/// the documents, Lucene's `search.spell.HighFrequencyDictionary`.
///
/// The threshold is a share of the live document count: a term is kept when its
/// document frequency is at least `thresh * numDocs`. Each entry's weight is
/// the term's document frequency, so a more common term weighs more.
pub struct HighFrequencyDictionary<'a> {
    reader: &'a IndexReader,
    field: String,
    thresh: f32,
}

impl fmt::Debug for HighFrequencyDictionary<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HighFrequencyDictionary")
            .field("field", &self.field)
            .field("thresh", &self.thresh)
            .finish_non_exhaustive()
    }
}

impl<'a> HighFrequencyDictionary<'a> {
    /// Keeps terms appearing in at least `thresh` of the documents.
    pub fn new(reader: &'a IndexReader, field: impl Into<String>, thresh: f32) -> Self {
        HighFrequencyDictionary {
            reader,
            field: field.into(),
            thresh,
        }
    }

    /// The field the terms come from.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The minimum document share a term must reach.
    pub fn thresh(&self) -> f32 {
        self.thresh
    }

    /// The document-frequency floor, Lucene's `minNumDocs`.
    ///
    /// Lucene truncates `thresh * numDocs` toward zero, so this port does too.
    pub fn min_num_docs(&self) -> i32 {
        (self.thresh * self.reader.num_docs() as f32) as i32
    }

    /// Collects the frequent terms, in byte order, weighed by document
    /// frequency.
    pub fn entries(&self) -> Vec<InputEntry> {
        let min_num_docs = self.min_num_docs();
        self.reader
            .terms(&self.field)
            .into_iter()
            .filter_map(|term| {
                let doc_freq = self.reader.doc_freq(&self.field, &term);
                (doc_freq >= min_num_docs).then(|| InputEntry::new(term, i64::from(doc_freq)))
            })
            .collect()
    }
}

impl Dictionary for HighFrequencyDictionary<'_> {
    fn entry_iterator(&self) -> Box<dyn InputIterator> {
        Box::new(BufferedInputIterator::from_entries(self.entries()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, Field};
    use crate::index::{IndexWriter, IndexWriterConfig};
    use crate::store::RamDirectory;

    /// Three documents: "apple" is in all three, "banana" in two, "cherry" in
    /// one.
    fn reader() -> (RamDirectory, IndexReader) {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        for text in ["apple banana cherry", "apple banana", "apple"] {
            let mut document = Document::new();
            document.add(Field::text("body", text));
            writer.add_document(document).unwrap();
        }
        writer.commit().unwrap();
        writer.close().unwrap();
        let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
        (directory, reader)
    }

    #[test]
    fn keeps_terms_above_the_threshold() {
        let (_directory, reader) = reader();
        // A zero threshold keeps everything, weighed by document frequency.
        let dictionary = HighFrequencyDictionary::new(&reader, "body", 0.0);
        let entries = dictionary.entries();
        let terms: Vec<&str> = entries.iter().map(|entry| entry.term.as_str()).collect();
        assert_eq!(terms, ["apple", "banana", "cherry"]);
        assert_eq!(entries[0].weight, 3);
        assert_eq!(entries[1].weight, 2);
        assert_eq!(entries[2].weight, 1);
    }

    #[test]
    fn drops_terms_below_the_threshold() {
        let (_directory, reader) = reader();
        // 0.6 of three documents truncates to a floor of one, so every term
        // still clears it.
        let dictionary = HighFrequencyDictionary::new(&reader, "body", 0.6);
        assert_eq!(dictionary.min_num_docs(), 1);
        let terms: Vec<String> = dictionary
            .entries()
            .into_iter()
            .map(|entry| entry.term)
            .collect();
        assert_eq!(terms, ["apple", "banana", "cherry"]);

        // A full threshold needs all three documents, which only "apple" has.
        let dictionary = HighFrequencyDictionary::new(&reader, "body", 1.0);
        assert_eq!(dictionary.min_num_docs(), 3);
        let terms: Vec<String> = dictionary
            .entries()
            .into_iter()
            .map(|entry| entry.term)
            .collect();
        assert_eq!(terms, ["apple"]);
        assert_eq!(dictionary.thresh(), 1.0);
        assert_eq!(dictionary.field(), "body");
    }

    #[test]
    fn its_iterator_reports_the_frequencies() {
        let (_directory, reader) = reader();
        let dictionary = HighFrequencyDictionary::new(&reader, "body", 0.0);
        let mut iterator = dictionary.entry_iterator();
        assert!(!iterator.has_payloads());
        assert!(!iterator.has_contexts());
        let first = iterator.next().unwrap().unwrap();
        assert_eq!(first.term, "apple");
        assert_eq!(first.weight, 3);
    }
}
