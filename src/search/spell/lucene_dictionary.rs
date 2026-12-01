//! A dictionary of an index field's terms, Lucene's
//! `search.spell.LuceneDictionary`.

use crate::index::IndexReader;
use crate::suggest::{EmptyInputIterator, InputIterator, InputIteratorWrapper};

use super::Dictionary;

use std::fmt;

/// A dictionary whose terms are the terms of one indexed field, Lucene's
/// `search.spell.LuceneDictionary`.
///
/// Every term weighs `1`: Lucene wraps the field's `TermsEnum` in an
/// `InputIteratorWrapper`, whose weight is always one.
pub struct LuceneDictionary<'a> {
    reader: &'a IndexReader,
    field: String,
}

impl fmt::Debug for LuceneDictionary<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LuceneDictionary")
            .field("field", &self.field)
            .finish_non_exhaustive()
    }
}

impl<'a> LuceneDictionary<'a> {
    /// Reads terms from `field`. A field with no terms yields nothing.
    pub fn new(reader: &'a IndexReader, field: impl Into<String>) -> Self {
        LuceneDictionary {
            reader,
            field: field.into(),
        }
    }

    /// The field the terms come from.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The field's distinct terms, in byte order.
    pub fn terms(&self) -> Vec<String> {
        self.reader.terms(&self.field)
    }
}

impl Dictionary for LuceneDictionary<'_> {
    fn entry_iterator(&self) -> Box<dyn InputIterator> {
        let terms = self.reader.terms(&self.field);
        if terms.is_empty() {
            Box::new(EmptyInputIterator::new())
        } else {
            Box::new(InputIteratorWrapper::new(terms))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, Field};
    use crate::index::{IndexWriter, IndexWriterConfig};
    use crate::store::RamDirectory;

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
    fn yields_every_term_once_in_order() {
        let (_directory, reader) = reader();
        let dictionary = LuceneDictionary::new(&reader, "body");
        assert_eq!(dictionary.terms(), ["apple", "banana", "cherry"]);

        let mut iterator = dictionary.entry_iterator();
        let first = iterator.next().unwrap().unwrap();
        assert_eq!(first.term, "apple");
        // Lucene's wrapper weighs every term one.
        assert_eq!(first.weight, 1);
        assert_eq!(iterator.next().unwrap().unwrap().term, "banana");
        assert_eq!(iterator.next().unwrap().unwrap().term, "cherry");
        assert!(iterator.next().unwrap().is_none());
    }

    #[test]
    fn an_absent_field_yields_nothing() {
        let (_directory, reader) = reader();
        let dictionary = LuceneDictionary::new(&reader, "missing");
        assert!(dictionary.entry_iterator().next().unwrap().is_none());
    }
}
