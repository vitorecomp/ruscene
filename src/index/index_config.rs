//! Configuration for an [`IndexWriter`](super::IndexWriter).
//!
//! Mirrors Lucene's `IndexWriterConfig`.

use crate::analysis::{Analyzer, StandardAnalyzer};

/// Holds every setting that shapes how an index is written.
///
/// The set of knobs grows alongside the indexing implementation; at the moment
/// only the analyzer is configurable.
pub struct IndexWriterConfig {
    /// The analyzer applied to tokenized fields.
    pub analyzer: Box<dyn Analyzer>,
}

impl IndexWriterConfig {
    /// Creates a configuration using `analyzer`.
    pub fn new(analyzer: impl Analyzer + 'static) -> Self {
        IndexWriterConfig {
            analyzer: Box::new(analyzer),
        }
    }

    /// Creates a configuration from an already boxed analyzer.
    pub fn with_boxed_analyzer(analyzer: Box<dyn Analyzer>) -> Self {
        IndexWriterConfig { analyzer }
    }

    /// Replaces the analyzer.
    pub fn set_analyzer(&mut self, analyzer: impl Analyzer + 'static) {
        self.analyzer = Box::new(analyzer);
    }
}

impl Default for IndexWriterConfig {
    fn default() -> Self {
        IndexWriterConfig::new(StandardAnalyzer::new())
    }
}
