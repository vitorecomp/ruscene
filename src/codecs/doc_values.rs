//! The in-memory doc values model shared across the codec.
//!
//! Doc values are a columnar, per-document store of a field's value — the
//! complement of the inverted index, and what Lucene uses for sorting, faceting
//! and aggregation. [`DocValuesColumn`] is the representation the rest of
//! ruscene passes around; the on-disk format is written and read by
//! [`super::lucene90_doc_values`], which matches Lucene's
//! `Lucene90DocValuesFormat` byte-for-byte.
//!
//! A column has one of five shapes, mirroring Lucene's five doc values types:
//!
//! * [`DocValuesColumn::Numeric`] — a single optional numeric value per document
//! * [`DocValuesColumn::Binary`] — one byte string per document (empty = missing)
//! * [`DocValuesColumn::Sorted`] — a dictionary plus one ordinal per document
//! * [`DocValuesColumn::SortedNumeric`] — one ascending `i64` list per document
//! * [`DocValuesColumn::SortedSet`] — a dictionary plus ordinal lists per document

use std::collections::BTreeSet;

/// One field's doc values, one value (or list) per document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocValuesColumn {
    /// A single numeric value per document, or `None` when the document has no
    /// value for the field.
    Numeric(Vec<Option<i64>>),
    /// A single binary value per document; an empty vector means the document
    /// has no value, since a zero-length value is indistinguishable from one.
    Binary(Vec<Vec<u8>>),
    /// A single sorted term per document, stored as a dictionary and ordinals.
    ///
    /// An ordinal of `-1` means the document has no value for the field.
    Sorted {
        /// Every distinct value, sorted ascending.
        dictionary: Vec<String>,
        /// One ordinal per document, or `-1` for a missing value.
        ordinals: Vec<i32>,
    },
    /// One or more numeric values per document, ascending.
    SortedNumeric(Vec<Vec<i64>>),
    /// One or more sorted terms per document, stored as a dictionary and
    /// per-document ordinal lists.
    SortedSet {
        /// Every distinct value, sorted ascending.
        dictionary: Vec<String>,
        /// One sorted list of ordinals per document.
        ordinals: Vec<Vec<i32>>,
    },
}

impl DocValuesColumn {
    /// The number of documents covered by this column.
    pub fn doc_count(&self) -> usize {
        match self {
            DocValuesColumn::Numeric(values) => values.len(),
            DocValuesColumn::Binary(values) => values.len(),
            DocValuesColumn::Sorted { ordinals, .. } => ordinals.len(),
            DocValuesColumn::SortedNumeric(values) => values.len(),
            DocValuesColumn::SortedSet { ordinals, .. } => ordinals.len(),
        }
    }
}

/// Builds a sorted-set column from one value list per document.
///
/// Values within each document are de-duplicated and sorted by ordinal.
pub fn sorted_set_column(values: Vec<Vec<String>>) -> DocValuesColumn {
    let dictionary: BTreeSet<String> = values.iter().flatten().cloned().collect();
    let dictionary: Vec<String> = dictionary.into_iter().collect();
    let ordinals = values
        .into_iter()
        .map(|doc| {
            let mut ordinals: Vec<i32> = doc
                .into_iter()
                .filter_map(|value| {
                    dictionary
                        .binary_search(&value)
                        .ok()
                        .map(|ordinal| ordinal as i32)
                })
                .collect();
            ordinals.sort_unstable();
            ordinals.dedup();
            ordinals
        })
        .collect();
    DocValuesColumn::SortedSet {
        dictionary,
        ordinals,
    }
}

/// Builds a sorted column from one optional value per document.
pub fn sorted_column(values: Vec<Option<String>>) -> DocValuesColumn {
    let dictionary: BTreeSet<String> = values.iter().flatten().cloned().collect();
    let dictionary: Vec<String> = dictionary.into_iter().collect();
    let ordinals = values
        .into_iter()
        .map(|value| match value {
            Some(value) => dictionary
                .binary_search(&value)
                .map(|ordinal| ordinal as i32)
                .unwrap_or(-1),
            None => -1,
        })
        .collect();
    DocValuesColumn::Sorted {
        dictionary,
        ordinals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_set_builds_deduplicated_sorted_ordinals() {
        let column = sorted_set_column(vec![
            vec!["b".to_string(), "a".to_string(), "b".to_string()],
            vec![],
            vec!["c".to_string()],
        ]);
        match column {
            DocValuesColumn::SortedSet {
                dictionary,
                ordinals,
            } => {
                assert_eq!(dictionary, ["a", "b", "c"]);
                assert_eq!(ordinals, [vec![0, 1], vec![], vec![2]]);
            }
            _ => panic!("expected a sorted-set column"),
        }
    }

    #[test]
    fn sorted_column_builds_ordinals() {
        let column = sorted_column(vec![Some("z".to_string()), Some("a".to_string()), None]);
        match column {
            DocValuesColumn::Sorted {
                dictionary,
                ordinals,
            } => {
                assert_eq!(dictionary, ["a", "z"]);
                assert_eq!(ordinals, [1, 0, -1]);
            }
            _ => panic!("expected sorted column"),
        }
    }

    #[test]
    fn doc_count_matches_the_document_span() {
        assert_eq!(DocValuesColumn::Numeric(vec![Some(1), None]).doc_count(), 2);
        assert_eq!(
            DocValuesColumn::SortedSet {
                dictionary: vec!["a".to_string()],
                ordinals: vec![vec![0], vec![]],
            }
            .doc_count(),
            2
        );
    }
}
