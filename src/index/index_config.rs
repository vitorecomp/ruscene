//! Configuration for an [`IndexWriter`](super::IndexWriter).
//!
//! Mirrors Lucene's `IndexWriterConfig`.

use crate::analysis::standard_analyzer::StandardAnalyzer;

/// Holds every setting that shapes how an index is written.
///
/// The set of knobs grows alongside the indexing implementation; at the moment
/// only the analyzer is configurable.
pub struct IndexWriterConfig {
    /// The analyzer applied to tokenized fields.
    pub analyzer: StandardAnalyzer,
}

impl IndexWriterConfig {
    /// Creates a configuration using `analyzer`.
    pub fn new(analyzer: StandardAnalyzer) -> Self {
        IndexWriterConfig { analyzer }
    }
}

impl Default for IndexWriterConfig {
    fn default() -> Self {
        IndexWriterConfig::new(StandardAnalyzer::new())
    }
}
