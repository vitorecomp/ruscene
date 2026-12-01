//! A dictionary built from an index's stored fields, Lucene's
//! `DocumentDictionary`.
//!
//! The term field must be stored: the dictionary walks the live documents in
//! order and yields every stored value of that field as one entry. The weight
//! field is optional — it is read from the stored value if present, otherwise
//! from the field's numeric doc values, and defaults to `0`; Lucene reads the
//! same two sources but keeps the weight as a numeric field, while a ruscene
//! field's stored form is text, so the stored value is parsed as an integer.
//! The payload field and the contexts field are optional too; contexts come from
//! a sorted-set doc values field.
//!
//! Like Lucene's, an entry carries the document's weight, payload and contexts,
//! so a document with several term values yields several entries that share
//! them. Unlike Lucene's streaming iterator, this one materialises the entries,
//! which lets [`entry_iterator`](Dictionary::entry_iterator) hand out a fresh
//! iterator and lets callers inspect the whole dictionary.

use std::collections::BTreeSet;

use crate::index::IndexReader;

use super::file_dictionary::Dictionary;
use super::input::{BufferedInputIterator, InputEntry, InputIterator};

/// A dictionary read from an index, Lucene's `DocumentDictionary`.
pub struct DocumentDictionary<'a> {
    reader: &'a IndexReader,
    field: String,
    weight_field: Option<String>,
    payload_field: Option<String>,
    contexts_field: Option<String>,
}

impl<'a> DocumentDictionary<'a> {
    /// Reads terms from `field` at its stored values, with no weights.
    pub fn new(reader: &'a IndexReader, field: impl Into<String>) -> Self {
        DocumentDictionary {
            reader,
            field: field.into(),
            weight_field: None,
            payload_field: None,
            contexts_field: None,
        }
    }

    /// Reads weights from `weight_field`, Lucene's
    /// `DocumentDictionary(reader, field, weightField)`.
    pub fn with_weight_field(mut self, weight_field: impl Into<String>) -> Self {
        self.weight_field = Some(weight_field.into());
        self
    }

    /// Reads payloads from `payload_field`, Lucene's
    /// `DocumentDictionary(reader, field, weightField, payloadField)`.
    pub fn with_payload_field(mut self, payload_field: impl Into<String>) -> Self {
        self.payload_field = Some(payload_field.into());
        self
    }

    /// Reads contexts from `contexts_field`, a sorted-set doc values field,
    /// Lucene's `DocumentDictionary(..., contextsField)`.
    pub fn with_contexts_field(mut self, contexts_field: impl Into<String>) -> Self {
        self.contexts_field = Some(contexts_field.into());
        self
    }

    /// The terms field.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// Collects every entry, in document order.
    ///
    /// Deleted documents are skipped; a live document with no stored value for
    /// the term field contributes nothing.
    pub fn entries(&self) -> Vec<InputEntry> {
        let has_payloads = self.payload_field.is_some();
        let has_contexts = self.contexts_field.is_some();
        let live = self.reader.live_docs();
        let mut entries = Vec::new();
        for doc_id in 0..self.reader.max_doc() {
            if !live.get(doc_id as usize).copied().unwrap_or(false) {
                continue;
            }
            let Some(document) = self.reader.document(doc_id) else {
                continue;
            };
            let terms: Vec<&str> = document
                .iter()
                .filter(|(name, _)| name == &self.field)
                .map(|(_, value)| value.as_str())
                .collect();
            if terms.is_empty() {
                continue;
            }

            let weight = self.weight(doc_id, document);
            let payload = if has_payloads {
                Some(self.payload(document))
            } else {
                None
            };
            let contexts = if has_contexts {
                Some(self.contexts(doc_id))
            } else {
                None
            };

            for term in terms {
                entries.push(InputEntry {
                    term: term.to_string(),
                    weight,
                    payload: payload.clone(),
                    contexts: contexts.clone(),
                });
            }
        }
        entries
    }

    /// The document's weight: its stored value if it has one, otherwise its
    /// numeric doc value, otherwise `0`.
    fn weight(&self, doc_id: i32, document: &[(String, String)]) -> i64 {
        let Some(weight_field) = &self.weight_field else {
            return 0;
        };
        if let Some((_, value)) = document.iter().find(|(name, _)| name == weight_field) {
            return value.parse::<i64>().unwrap_or(0);
        }
        self.reader
            .numeric_doc_value(doc_id, weight_field)
            .unwrap_or(0)
    }

    /// The document's payload, or an empty one when the field has no stored
    /// value — Lucene yields an empty payload rather than none.
    fn payload(&self, document: &[(String, String)]) -> Vec<u8> {
        let Some(payload_field) = &self.payload_field else {
            return Vec::new();
        };
        document
            .iter()
            .find(|(name, _)| name == payload_field)
            .map(|(_, value)| value.as_bytes().to_vec())
            .unwrap_or_default()
    }

    /// The document's contexts, from a sorted-set doc values field.
    fn contexts(&self, doc_id: i32) -> BTreeSet<String> {
        let Some(contexts_field) = &self.contexts_field else {
            return BTreeSet::new();
        };
        self.reader
            .sorted_set_doc_values(doc_id, contexts_field)
            .into_iter()
            .map(str::to_string)
            .collect()
    }
}

impl Dictionary for DocumentDictionary<'_> {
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

    fn build_reader(directory: &RamDirectory) -> IndexReader {
        IndexReader::open(Box::new(directory.clone())).unwrap()
    }

    fn directory() -> RamDirectory {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

        let mut first = Document::new();
        first.add(Field::stored("term", "apple"));
        first.add(Field::numeric("weight", 12));
        first.add(Field::stored("payload", "ripe"));
        first.add(Field::sorted_set("contexts", "fruit"));
        first.add(Field::sorted_set("contexts", "food"));
        writer.add_document(first).unwrap();

        let mut second = Document::new();
        second.add(Field::stored("term", "banana"));
        second.add(Field::stored("term", "plantain"));
        second.add(Field::numeric("weight", 7));
        second.add(Field::sorted_set("contexts", "fruit"));
        writer.add_document(second).unwrap();

        let mut third = Document::new();
        third.add(Field::stored("term", "cherry"));
        writer.add_document(third).unwrap();

        writer.commit().unwrap();
        writer.close().unwrap();
        directory
    }

    #[test]
    fn yields_one_entry_per_stored_term_value() {
        let directory = directory();
        let reader = build_reader(&directory);
        let dictionary = DocumentDictionary::new(&reader, "term");
        let entries = dictionary.entries();
        assert_eq!(entries.len(), 4);
        let terms: Vec<&str> = entries.iter().map(|entry| entry.term.as_str()).collect();
        assert_eq!(terms, vec!["apple", "banana", "plantain", "cherry"]);
        assert!(entries.iter().all(|entry| entry.weight == 0));
        assert!(entries.iter().all(|entry| entry.payload.is_none()));
    }

    #[test]
    fn reads_weights_payloads_and_contexts() {
        let directory = directory();
        let reader = build_reader(&directory);
        let dictionary = DocumentDictionary::new(&reader, "term")
            .with_weight_field("weight")
            .with_payload_field("payload")
            .with_contexts_field("contexts");
        let entries = dictionary.entries();
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].weight, 12);
        assert_eq!(entries[0].payload.as_deref(), Some(&b"ripe"[..]));
        assert_eq!(
            entries[0]
                .contexts
                .as_ref()
                .unwrap()
                .iter()
                .collect::<Vec<_>>(),
            vec!["food", "fruit"]
        );
        // A document without the payload field still gets an empty payload.
        assert_eq!(entries[1].weight, 7);
        assert_eq!(entries[1].payload.as_deref(), Some(&b""[..]));
        assert_eq!(entries[1].contexts.as_ref().unwrap().len(), 1);
        // A document without a weight field weighs zero.
        assert_eq!(entries[3].weight, 0);
    }

    #[test]
    fn a_stored_weight_takes_precedence_over_doc_values() {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        let mut document = Document::new();
        document.add(Field::stored("term", "apple"));
        document.add(Field::numeric("weight", 5));
        // A stored text value for the same field shadows the doc value.
        document.add(Field::stored("weight", "9"));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
        writer.close().unwrap();

        let reader = build_reader(&directory);
        let dictionary = DocumentDictionary::new(&reader, "term").with_weight_field("weight");
        assert_eq!(dictionary.entries()[0].weight, 9);

        // Without the stored value the numeric doc value is used.
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        let mut document = Document::new();
        document.add(Field::stored("term", "pear"));
        document.add(Field::numeric("weight", 5));
        writer.add_document(document).unwrap();
        writer.force_merge().unwrap();
        writer.commit().unwrap();
        writer.close().unwrap();

        let reader = build_reader(&directory);
        let dictionary = DocumentDictionary::new(&reader, "term").with_weight_field("weight");
        // `pear` is the second document of the merged segment, after `apple`.
        let entry = dictionary
            .entries()
            .into_iter()
            .find(|entry| entry.term == "pear")
            .unwrap();
        assert_eq!(entry.weight, 5);
    }

    #[test]
    fn deleted_documents_are_skipped() {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        // The term field is indexed so the deletion can match it, and stored so
        // the dictionary can read it back.
        let term = crate::document::FieldType::string().set_stored(true);
        let mut document = Document::new();
        document.add(Field::with_type("term", "apple", term));
        writer.add_document(document).unwrap();
        let mut document = Document::new();
        document.add(Field::with_type("term", "banana", term));
        writer.add_document(document).unwrap();
        writer.delete_documents("term", "apple");
        writer.commit().unwrap();
        writer.close().unwrap();

        let reader = build_reader(&directory);
        let dictionary = DocumentDictionary::new(&reader, "term");
        let terms: Vec<String> = dictionary
            .entries()
            .into_iter()
            .map(|entry| entry.term)
            .collect();
        assert_eq!(terms, vec!["banana".to_string()]);
    }

    #[test]
    fn missing_term_field_contributes_nothing() {
        let directory = directory();
        let reader = build_reader(&directory);
        let dictionary = DocumentDictionary::new(&reader, "absent");
        assert!(dictionary.entries().is_empty());
        assert_eq!(dictionary.field(), "absent");
    }

    #[test]
    fn entry_iterator_hands_out_a_fresh_iterator() {
        let directory = directory();
        let reader = build_reader(&directory);
        let dictionary = DocumentDictionary::new(&reader, "term").with_weight_field("weight");
        let mut first = dictionary.entry_iterator();
        assert!(!first.has_payloads());
        assert!(!first.has_contexts());
        assert_eq!(first.next().unwrap().unwrap().weight, 12);
        let mut second = dictionary.entry_iterator();
        assert_eq!(second.next().unwrap().unwrap().term, "apple");
    }
}
