//! An in-memory document: an ordered collection of [`Field`]s.

use super::field::Field;

/// A document being indexed or returned from a search.
///
/// Mirrors Lucene's `Document`. Fields keep insertion order, and a name may
/// repeat, exactly as in Lucene.
#[derive(Clone, Debug, Default)]
pub struct Document {
    fields: Vec<Field>,
}

impl Document {
    /// Creates an empty document.
    pub fn new() -> Self {
        Document::default()
    }

    /// Appends a field.
    pub fn add(&mut self, field: Field) {
        self.fields.push(field);
    }

    /// All fields, in insertion order.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Returns the first field with this name, if any.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_and_finds_fields() {
        let mut document = Document::new();
        document.add(Field::new("title", "Ruscene"));
        document.add(Field::new("body", "a Lucene port"));

        assert_eq!(document.fields().len(), 2);
        assert_eq!(document.field("title").unwrap().value(), "Ruscene");
        assert!(document.field("missing").is_none());
    }
}
