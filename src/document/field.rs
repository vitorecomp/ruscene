//! A named, valued field, the Rust counterpart of Lucene's `Field`.
//!
//! Lucene splits fields into typed subclasses (`TextField`, `StringField`,
//! `StoredField`, ...), all of which are a `Field` plus a [`FieldType`]. This
//! port keeps a single [`Field`] and offers the same presets as constructors:
//! [`Field::text`], [`Field::string`] and [`Field::stored`].

use super::field_type::FieldType;
use crate::index::DocValuesType;

/// A single name/value pair belonging to a [`Document`](super::Document).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    name: String,
    value: String,
    field_type: FieldType,
}

impl Field {
    /// Creates a tokenized, indexed text field.
    ///
    /// Equivalent to [`Field::text`]; the value is split into terms and indexed
    /// with positions, but not stored for retrieval.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::text(name, value)
    }

    /// Creates a tokenized, indexed text field.
    pub fn text(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::text())
    }

    /// Creates a tokenized, indexed text field that also stores term vectors.
    pub fn text_with_vectors(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::text().set_store_term_vectors(true))
    }

    /// Creates an exact-value field indexed as a single term.
    pub fn string(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::string())
    }

    /// Creates a field that is only stored, never indexed.
    pub fn stored(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::stored())
    }

    /// Creates a numeric doc values field.
    ///
    /// The value is not indexed or stored; it is available column-wise for
    /// sorting and aggregation via
    /// [`IndexReader::numeric_doc_value`](crate::index::IndexReader::numeric_doc_value).
    pub fn numeric(name: impl Into<String>, value: i64) -> Self {
        Field::with_type(
            name,
            value.to_string(),
            FieldType::new().set_doc_values_type(DocValuesType::Numeric),
        )
    }

    /// Creates a 32-bit integer points field.
    ///
    /// The value is indexed into a BKD tree so range queries can run off the
    /// points index (see
    /// [`IndexReader::points_intersect`](crate::index::IndexReader::points_intersect)).
    pub fn int_point(name: impl Into<String>, value: i32) -> Self {
        Field::with_type(name, value.to_string(), FieldType::int_point())
    }

    /// Creates a 64-bit integer points field.
    pub fn long_point(name: impl Into<String>, value: i64) -> Self {
        Field::with_type(name, value.to_string(), FieldType::long_point())
    }

    /// Creates a sorted doc values field.
    pub fn sorted(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(
            name,
            value,
            FieldType::new().set_doc_values_type(DocValuesType::Sorted),
        )
    }

    /// Creates a binary doc values field.
    pub fn binary(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(
            name,
            value,
            FieldType::new().set_doc_values_type(DocValuesType::Binary),
        )
    }

    /// Creates a sorted numeric doc values field.
    ///
    /// Add several fields with the same name to give a document multiple values.
    pub fn sorted_numeric(name: impl Into<String>, value: i64) -> Self {
        Field::with_type(
            name,
            value.to_string(),
            FieldType::new().set_doc_values_type(DocValuesType::SortedNumeric),
        )
    }

    /// Creates a sorted set doc values field.
    ///
    /// Add several fields with the same name to give a document multiple values.
    pub fn sorted_set(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(
            name,
            value,
            FieldType::new().set_doc_values_type(DocValuesType::SortedSet),
        )
    }

    /// Creates a field with an explicit [`FieldType`].
    pub fn with_type(
        name: impl Into<String>,
        value: impl Into<String>,
        field_type: FieldType,
    ) -> Self {
        Field {
            name: name.into(),
            value: value.into(),
            field_type,
        }
    }

    /// The field name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The field value.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// How the field is indexed and stored.
    pub fn field_type(&self) -> FieldType {
        self.field_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_name_and_value() {
        let field = Field::new("title", "Ruscene");
        assert_eq!(field.name(), "title");
        assert_eq!(field.value(), "Ruscene");
    }

    #[test]
    fn presets_carry_the_right_type() {
        assert!(Field::text("a", "x").field_type().is_tokenized());
        assert!(!Field::string("a", "x").field_type().is_tokenized());
        assert!(Field::stored("a", "x").field_type().is_stored());
    }
}
