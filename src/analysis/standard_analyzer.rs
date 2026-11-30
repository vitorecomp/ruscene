//! Lucene's `StandardAnalyzer`, the default analyzer.
//!
//! The real analyzer applies Unicode text segmentation and lowercasing plus a
//! stop word filter. Tokenization arrives with the analysis milestone; for now
//! the type exists so the index writer configuration has a concrete analyzer to
//! hold.

/// Splits and normalises text into indexable terms.
#[derive(Clone, Copy, Debug, Default)]
pub struct StandardAnalyzer;

impl StandardAnalyzer {
    /// Creates a new analyzer with the default (empty) stop word set.
    pub const fn new() -> Self {
        StandardAnalyzer
    }
}
