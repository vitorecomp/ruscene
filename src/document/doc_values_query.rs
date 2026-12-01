//! Doc-values queries over numeric and sorted columns.
//!
//! A field can carry its queryable values in a columnar doc-values store
//! instead of — or as well as — postings and points. Lucene can answer a range
//! or set question from that store, and calls those queries "slow" because they
//! cannot skip to the next match the way a postings list can; it recommends
//! pairing them with the indexed query in an `IndexOrDocValuesQuery`. ruscene
//! has no pairing type yet, so they are used on their own.
//!
//! Lucene splits the work between a numeric family and a string family, each
//! with a singleton-column class and a multi-valued subclass that forwards to
//! one implementation. ruscene keeps one type per question and reads whichever
//! column the field has: a single [`numeric`](super::Field::numeric) value or a
//! [`sorted_numeric`](super::Field::sorted_numeric) list, a
//! [`sorted`](super::Field::sorted) single term or a
//! [`sorted_set`](super::Field::sorted_set) term list.
//!
//! A document with no value for the field does not match — the single numeric
//! encoding travels with a presence bitset for exactly this reason. Every query
//! scores a match `1.0`, as Lucene's constant-score doc-values queries do.

use std::collections::BTreeSet;

use crate::error::Result;
use crate::index::IndexReader;
use crate::search::{FieldExistsQuery, IndexSearcher, Query};

/// The numeric values a document holds for `field`, whether the column is a
/// single value or a list.
fn numeric_values(reader: &IndexReader, doc: i32, field: &str) -> Vec<i64> {
    match reader.numeric_doc_value(doc, field) {
        Some(value) => vec![value],
        None => reader.sorted_numeric_doc_values(doc, field),
    }
}

/// The sorted terms a document holds for `field`, whether the column is a
/// single term or a set.
fn sorted_values<'a>(reader: &'a IndexReader, doc: i32, field: &str) -> Vec<&'a str> {
    match reader.sorted_doc_value(doc, field) {
        Some(value) => vec![value],
        None => reader.sorted_set_doc_values(doc, field),
    }
}

/// Matches documents whose numeric doc value lies within a closed range.
///
/// Lucene's `NumericDocValuesRangeQuery`, the base of
/// `SortedNumericDocValuesRangeQuery`; the `NumericDocValuesField` and
/// `SortedNumericDocValuesField` factories both build one. A document matches
/// when any of its values falls in `[lower, upper]`, so a multi-valued field
/// matches when a single value is in range.
///
/// The two Lucene rewrite cases are handled in [`Query::matches`]: an empty
/// range (`lower > upper`) matches nothing, and the full `i64` range matches
/// whatever the field-existence query does, exactly as Lucene rewrites it to a
/// `FieldExistsQuery`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericDocValuesRangeQuery {
    field: String,
    lower: i64,
    upper: i64,
}

impl NumericDocValuesRangeQuery {
    /// Creates a range query with the closed bounds `lower` and `upper`.
    pub fn new(field: impl Into<String>, lower: i64, upper: i64) -> Self {
        NumericDocValuesRangeQuery {
            field: field.into(),
            lower,
            upper,
        }
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The lower bound.
    pub fn lower_value(&self) -> i64 {
        self.lower
    }

    /// The upper bound.
    pub fn upper_value(&self) -> i64 {
        self.upper
    }
}

impl Query for NumericDocValuesRangeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        // Lucene rewrites an empty range to `MatchNoDocsQuery` and the full
        // range to `FieldExistsQuery`.
        if self.lower > self.upper {
            return Ok(Vec::new());
        }
        if self.lower == i64::MIN && self.upper == i64::MAX {
            return FieldExistsQuery::new(self.field.clone()).matches(searcher);
        }
        let reader = searcher.reader();
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            let in_range = numeric_values(reader, doc, &self.field)
                .into_iter()
                .any(|value| self.lower <= value && value <= self.upper);
            if in_range {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        format!("{}:[{} TO {}]", self.field, self.lower, self.upper)
    }
}

/// Matches documents whose numeric doc value is one of a set.
///
/// Lucene's `SortedNumericDocValuesSetQuery`, which the `NumericDocValuesField`
/// and `SortedNumericDocValuesField` `newSlowSetQuery` factories build. A
/// document matches when any of its values is in the set; an empty set matches
/// nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericDocValuesSetQuery {
    field: String,
    values: BTreeSet<i64>,
}

impl NumericDocValuesSetQuery {
    /// Creates a query matching the given values.
    pub fn new<I: IntoIterator<Item = i64>>(field: impl Into<String>, values: I) -> Self {
        NumericDocValuesSetQuery {
            field: field.into(),
            values: values.into_iter().collect(),
        }
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The values being matched, ascending.
    pub fn values(&self) -> Vec<i64> {
        self.values.iter().copied().collect()
    }
}

impl Query for NumericDocValuesSetQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.values.is_empty() {
            return Ok(Vec::new());
        }
        let reader = searcher.reader();
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            let matched = numeric_values(reader, doc, &self.field)
                .into_iter()
                .any(|value| self.values.contains(&value));
            if matched {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        let values: Vec<String> = self.values.iter().map(i64::to_string).collect();
        format!("{}:[{}]", self.field, values.join(" "))
    }
}

/// Matches documents whose sorted doc value lies within a term range.
///
/// Lucene's `SortedSetDocValuesRangeQuery`, which the `SortedDocValuesField`
/// and `SortedSetDocValuesField` factories build. A document matches when any
/// of its terms falls in the range; a `None` bound is unbounded, and
/// inclusiveness is ignored for an unbounded end, as in Lucene. A document with
/// no value does not match, and when both bounds are `None` the query matches
/// whatever the field-existence query does, exactly as Lucene rewrites it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortedSetDocValuesRangeQuery {
    field: String,
    lower: Option<String>,
    upper: Option<String>,
    lower_inclusive: bool,
    upper_inclusive: bool,
}

impl SortedSetDocValuesRangeQuery {
    /// Creates a term range query; `None` bounds are treated as unbounded and
    /// clear the matching inclusiveness bit, as in Lucene.
    pub fn new(
        field: impl Into<String>,
        lower: Option<String>,
        upper: Option<String>,
        lower_inclusive: bool,
        upper_inclusive: bool,
    ) -> Self {
        SortedSetDocValuesRangeQuery {
            field: field.into(),
            lower_inclusive: lower_inclusive && lower.is_some(),
            upper_inclusive: upper_inclusive && upper.is_some(),
            lower,
            upper,
        }
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The lower bound, or `None` when unbounded.
    pub fn lower_value(&self) -> Option<&str> {
        self.lower.as_deref()
    }

    /// The upper bound, or `None` when unbounded.
    pub fn upper_value(&self) -> Option<&str> {
        self.upper.as_deref()
    }

    /// Whether the lower bound is inclusive.
    pub fn lower_inclusive(&self) -> bool {
        self.lower_inclusive
    }

    /// Whether the upper bound is inclusive.
    pub fn upper_inclusive(&self) -> bool {
        self.upper_inclusive
    }

    /// Whether `term` falls in this range.
    fn contains(&self, term: &str) -> bool {
        let above = match self.lower.as_deref() {
            None => true,
            Some(lower) if self.lower_inclusive => term >= lower,
            Some(lower) => term > lower,
        };
        let below = match self.upper.as_deref() {
            None => true,
            Some(upper) if self.upper_inclusive => term <= upper,
            Some(upper) => term < upper,
        };
        above && below
    }
}

impl Query for SortedSetDocValuesRangeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.lower.is_none() && self.upper.is_none() {
            return FieldExistsQuery::new(self.field.clone()).matches(searcher);
        }
        let reader = searcher.reader();
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            let matched = sorted_values(reader, doc, &self.field)
                .into_iter()
                .any(|term| self.contains(term));
            if matched {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "{}:{}{} TO {}{}",
            self.field,
            if self.lower_inclusive { "[" } else { "{" },
            self.lower.as_deref().unwrap_or("*"),
            self.upper.as_deref().unwrap_or("*"),
            if self.upper_inclusive { "]" } else { "}" },
        )
    }
}

/// Matches documents whose sorted doc value is one of a set of terms.
///
/// Lucene builds this from `TermInSetQuery` with its doc-values rewrite method;
/// ruscene answers it directly from the column. A document matches when any of
/// its terms is in the set; an empty set matches nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortedSetDocValuesSetQuery {
    field: String,
    values: BTreeSet<String>,
}

impl SortedSetDocValuesSetQuery {
    /// Creates a query matching the given terms.
    pub fn new<I, S>(field: impl Into<String>, values: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SortedSetDocValuesSetQuery {
            field: field.into(),
            values: values.into_iter().map(Into::into).collect(),
        }
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The terms being matched, ascending.
    pub fn values(&self) -> Vec<&str> {
        self.values.iter().map(String::as_str).collect()
    }
}

impl Query for SortedSetDocValuesSetQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.values.is_empty() {
            return Ok(Vec::new());
        }
        let reader = searcher.reader();
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            let matched = sorted_values(reader, doc, &self.field)
                .into_iter()
                .any(|term| self.values.contains(term));
            if matched {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        let values: Vec<&str> = self.values.iter().map(String::as_str).collect();
        format!("{}:[{}]", self.field, values.join(" "))
    }
}

/// Creates a numeric doc-values range query, Lucene's
/// `NumericDocValuesField.newSlowRangeQuery` and
/// `SortedNumericDocValuesField.newSlowRangeQuery`.
pub fn numeric_slow_range_query(
    field: impl Into<String>,
    lower: i64,
    upper: i64,
) -> Box<dyn Query> {
    Box::new(NumericDocValuesRangeQuery::new(field, lower, upper))
}

/// Creates a numeric doc-values set query, Lucene's
/// `NumericDocValuesField.newSlowSetQuery` and
/// `SortedNumericDocValuesField.newSlowSetQuery`.
pub fn numeric_slow_set_query<I: IntoIterator<Item = i64>>(
    field: impl Into<String>,
    values: I,
) -> Box<dyn Query> {
    Box::new(NumericDocValuesSetQuery::new(field, values))
}

/// Creates a query matching one exact numeric doc value, Lucene's
/// `newSlowExactQuery`, which is the degenerate range `[value, value]`.
pub fn numeric_slow_exact_query(field: impl Into<String>, value: i64) -> Box<dyn Query> {
    numeric_slow_range_query(field, value, value)
}

/// Creates a sorted doc-values term range query, Lucene's
/// `SortedDocValuesField.newSlowRangeQuery` and
/// `SortedSetDocValuesField.newSlowRangeQuery`.
pub fn sorted_set_slow_range_query(
    field: impl Into<String>,
    lower: Option<impl Into<String>>,
    upper: Option<impl Into<String>>,
    lower_inclusive: bool,
    upper_inclusive: bool,
) -> Box<dyn Query> {
    Box::new(SortedSetDocValuesRangeQuery::new(
        field,
        lower.map(Into::into),
        upper.map(Into::into),
        lower_inclusive,
        upper_inclusive,
    ))
}

/// Creates a sorted doc-values set query, Lucene's
/// `SortedDocValuesField.newSlowSetQuery` and
/// `SortedSetDocValuesField.newSlowSetQuery`.
pub fn sorted_set_slow_set_query<I, S>(field: impl Into<String>, values: I) -> Box<dyn Query>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    Box::new(SortedSetDocValuesSetQuery::new(field, values))
}

/// Creates a query matching one exact sorted doc value, Lucene's
/// `newSlowExactQuery`, which is the degenerate inclusive range `[value, value]`.
pub fn sorted_set_slow_exact_query(
    field: impl Into<String>,
    value: impl Into<String>,
) -> Box<dyn Query> {
    let value = value.into();
    Box::new(SortedSetDocValuesRangeQuery::new(
        field,
        Some(value.clone()),
        Some(value),
        true,
        true,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_numeric_range_reports_its_bounds() {
        let query = NumericDocValuesRangeQuery::new("age", 5, 10);
        assert_eq!(query.field(), "age");
        assert_eq!(query.lower_value(), 5);
        assert_eq!(query.upper_value(), 10);
        assert_eq!(query.describe(), "age:[5 TO 10]");
    }

    #[test]
    fn a_numeric_set_reports_its_values() {
        let query = NumericDocValuesSetQuery::new("rank", [3, 1, 2]);
        assert_eq!(query.field(), "rank");
        assert_eq!(query.values(), vec![1, 2, 3]);
        assert_eq!(query.describe(), "rank:[1 2 3]");
    }

    #[test]
    fn an_unbounded_sorted_range_clears_its_inclusiveness() {
        let query =
            SortedSetDocValuesRangeQuery::new("color", None, Some("red".to_string()), true, true);
        assert!(!query.lower_inclusive());
        assert!(query.upper_inclusive());
        assert_eq!(query.describe(), "color:{* TO red]");
    }

    #[test]
    fn a_sorted_set_reports_its_terms() {
        let query = SortedSetDocValuesSetQuery::new("color", ["red", "blue"]);
        assert_eq!(query.field(), "color");
        assert_eq!(query.values(), vec!["blue", "red"]);
        assert_eq!(query.describe(), "color:[blue red]");
    }

    #[test]
    fn a_sorted_range_compares_terms_bytewise() {
        let query = SortedSetDocValuesRangeQuery::new(
            "color",
            Some("b".to_string()),
            Some("d".to_string()),
            true,
            false,
        );
        assert!(query.contains("b"));
        assert!(query.contains("c"));
        assert!(!query.contains("d"));
        assert!(!query.contains("a"));
    }
}
