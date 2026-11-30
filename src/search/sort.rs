//! Sorting search results, Lucene's `Sort` and `SortField`.
//!
//! A [`Sort`] is an ordered list of [`SortField`]s. Documents are compared
//! field by field; when every field ties, the lower document id comes first, as
//! in Lucene. Missing sort values are treated as smaller than any present value.
//! Fields may be numeric, sorted, or sorted-set doc values; a sorted-set field
//! compares each document's greatest (or least) value.

use std::cmp::Ordering;

use super::{IndexSearcher, ScoreDoc};

/// One key in a [`Sort`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SortField {
    /// Sort by relevance score, highest first.
    Score,
    /// Sort by document id, ascending.
    Doc,
    /// Sort by a numeric doc values field.
    Numeric {
        /// The field name.
        field: String,
        /// Whether the order is descending.
        reverse: bool,
    },
    /// Sort by a sorted doc values field.
    Sorted {
        /// The field name.
        field: String,
        /// Whether the order is descending.
        reverse: bool,
    },
    /// Sort by a sorted-set doc values field.
    SortedSet {
        /// The field name.
        field: String,
        /// Whether to compare each document's greatest value (`true`) or its
        /// least value (`false`).
        max: bool,
        /// Whether the order is descending.
        reverse: bool,
    },
}

impl SortField {
    /// Sorts by relevance score.
    pub fn score() -> Self {
        SortField::Score
    }

    /// Sorts by document id.
    pub fn doc() -> Self {
        SortField::Doc
    }

    /// Sorts ascending by a numeric doc values field.
    pub fn numeric(field: impl Into<String>) -> Self {
        SortField::Numeric {
            field: field.into(),
            reverse: false,
        }
    }

    /// Sorts ascending by a sorted doc values field.
    pub fn sorted(field: impl Into<String>) -> Self {
        SortField::Sorted {
            field: field.into(),
            reverse: false,
        }
    }

    /// Sorts ascending by each document's greatest sorted-set value.
    pub fn sorted_set(field: impl Into<String>) -> Self {
        SortField::SortedSet {
            field: field.into(),
            max: true,
            reverse: false,
        }
    }

    /// Reverses this field's order.
    pub fn reversed(mut self) -> Self {
        match &mut self {
            SortField::Numeric { reverse, .. }
            | SortField::Sorted { reverse, .. }
            | SortField::SortedSet { reverse, .. } => {
                *reverse = !*reverse;
            }
            SortField::Score | SortField::Doc => {}
        }
        self
    }

    /// Compares two scored documents, ignoring the overall tie-break.
    fn compare(&self, searcher: &IndexSearcher, a: &ScoreDoc, b: &ScoreDoc) -> Ordering {
        match self {
            SortField::Score => b.score.total_cmp(&a.score),
            SortField::Doc => a.doc.cmp(&b.doc),
            SortField::Numeric { field, reverse } => {
                let a_value = searcher.reader().numeric_doc_value(a.doc, field);
                let b_value = searcher.reader().numeric_doc_value(b.doc, field);
                let ordering = compare_options(a_value, b_value);
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
            SortField::Sorted { field, reverse } => {
                let a_value = searcher.reader().sorted_doc_value(a.doc, field);
                let b_value = searcher.reader().sorted_doc_value(b.doc, field);
                let ordering = compare_options(a_value, b_value);
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
            SortField::SortedSet {
                field,
                max,
                reverse,
            } => {
                let reader = searcher.reader();
                let value_of = |doc: i32| -> Option<&str> {
                    let values = reader.sorted_set_doc_values(doc, field);
                    if *max {
                        values.into_iter().max()
                    } else {
                        values.into_iter().min()
                    }
                };
                let ordering = compare_options(value_of(a.doc), value_of(b.doc));
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
        }
    }
}

/// An ordered list of sort keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sort {
    fields: Vec<SortField>,
}

impl Default for Sort {
    fn default() -> Self {
        Sort::score()
    }
}

impl Sort {
    /// Sorts by relevance score.
    pub fn score() -> Self {
        Sort {
            fields: vec![SortField::Score],
        }
    }

    /// Sorts by a numeric doc values field.
    pub fn by_numeric(field: impl Into<String>) -> Self {
        Sort {
            fields: vec![SortField::numeric(field)],
        }
    }

    /// Sorts by a sorted doc values field.
    pub fn by_sorted(field: impl Into<String>) -> Self {
        Sort {
            fields: vec![SortField::sorted(field)],
        }
    }

    /// Sorts by a sorted-set doc values field.
    pub fn by_sorted_set(field: impl Into<String>) -> Self {
        Sort {
            fields: vec![SortField::sorted_set(field)],
        }
    }

    /// Builds a sort from an explicit field list.
    pub fn with_fields(fields: Vec<SortField>) -> Self {
        Sort { fields }
    }

    /// Appends a field, returning the sort for chaining.
    pub fn then(mut self, field: SortField) -> Self {
        self.fields.push(field);
        self
    }

    /// Reverses every field.
    pub fn reversed(self) -> Self {
        Sort {
            fields: self.fields.into_iter().map(SortField::reversed).collect(),
        }
    }

    /// The fields making up this sort.
    pub fn fields(&self) -> &[SortField] {
        &self.fields
    }

    /// Compares two scored documents, with document id as the final tie-break.
    pub fn compare(&self, searcher: &IndexSearcher, a: &ScoreDoc, b: &ScoreDoc) -> Ordering {
        for field in &self.fields {
            let ordering = field.compare(searcher, a, b);
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        a.doc.cmp(&b.doc)
    }
}

/// Compares two optional values, ordering `None` before any `Some`.
fn compare_options<T: Ord>(a: Option<T>, b: Option<T>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.cmp(&b),
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_values_sort_first() {
        assert_eq!(compare_options(None::<i64>, Some(1)), Ordering::Less);
        assert_eq!(compare_options(Some(1), None::<i64>), Ordering::Greater);
        assert_eq!(compare_options(Some(1), Some(2)), Ordering::Less);
        assert_eq!(compare_options(None::<i64>, None), Ordering::Equal);
    }

    #[test]
    fn reversed_flips_direction() {
        let field = SortField::numeric("price").reversed();
        match field {
            SortField::Numeric { reverse, .. } => assert!(reverse),
            _ => panic!("expected numeric field"),
        }
    }
}
