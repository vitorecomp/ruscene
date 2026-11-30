//! Human-readable score explanations, Lucene's `Explanation`.
//!
//! An [`Explanation`] is a tree: a leaf carries a value and a description of how
//! it was computed, and an interior node aggregates its children. Lucene's
//! `IndexSearcher.explain` returns one of these to make relevance debugging
//! possible.

use std::fmt;

/// A node in a score explanation tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Explanation {
    value: f32,
    description: String,
    details: Vec<Explanation>,
}

impl Explanation {
    /// Creates a leaf explanation.
    pub fn new(value: f32, description: impl Into<String>) -> Self {
        Explanation {
            value,
            description: description.into(),
            details: Vec::new(),
        }
    }

    /// Creates an explanation with child details.
    pub fn with_details(
        value: f32,
        description: impl Into<String>,
        details: Vec<Explanation>,
    ) -> Self {
        Explanation {
            value,
            description: description.into(),
            details,
        }
    }

    /// The score this node contributes.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Why this node has its value.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The child explanations, empty for a leaf.
    pub fn details(&self) -> &[Explanation] {
        &self.details
    }

    /// Whether this node represents a non-zero (matching) contribution.
    pub fn is_match(&self) -> bool {
        self.value != 0.0
    }

    /// Whether this node has child explanations.
    pub fn has_details(&self) -> bool {
        !self.details.is_empty()
    }
}

impl fmt::Display for Explanation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} = {}", self.value, self.description)?;
        for detail in &self.details {
            write!(formatter, "\n  {detail}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_tree() {
        let explanation = Explanation::with_details(
            2.0,
            "sum of",
            vec![
                Explanation::new(1.0, "term a"),
                Explanation::new(1.0, "term b"),
            ],
        );
        assert!(explanation.is_match());
        assert!(explanation.has_details());
        assert_eq!(explanation.details().len(), 2);
        assert_eq!(
            explanation.to_string(),
            "2 = sum of\n  1 = term a\n  1 = term b"
        );
    }

    #[test]
    fn zero_is_not_a_match() {
        assert!(!Explanation::new(0.0, "no match").is_match());
    }
}
