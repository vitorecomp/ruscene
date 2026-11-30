//! A named, valued field, the Rust counterpart of Lucene's `Field`.
//!
//! Indexing options (tokenized, stored, ...) are carried by the typed field
//! subclasses in Lucene (`TextField`, `StringField`, ...). Those, along with
//! `FieldType` flags, arrive with the indexing milestone; for now a `Field`
//! is just a name and a value so the document model and the store layer have
//! something concrete to move around.

/// A single name/value pair belonging to a [`Document`](super::Document).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    name: String,
    value: String,
}

impl Field {
    /// Creates a field from a name and a value.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field {
            name: name.into(),
            value: value.into(),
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
}
