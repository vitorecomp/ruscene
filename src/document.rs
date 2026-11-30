//! The in-memory document and field model.
//!
//! Mirrors Lucene's `org.apache.lucene.document` package.

// The `document` package in Lucene holds a `Document` class, so the obvious
// Rust layout nests `document::document`. Keep the Lucene-parallel name and
// silence clippy's module-inception lint.
#[allow(clippy::module_inception)]
pub mod document;
pub mod field;
pub mod field_type;

pub use document::Document;
pub use field::Field;
pub use field_type::FieldType;
