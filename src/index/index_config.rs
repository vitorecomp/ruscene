//! Configuration for an [`IndexWriter`](super::IndexWriter).
//!
//! Mirrors Lucene's `IndexWriterConfig`.

use crate::analysis::{Analyzer, StandardAnalyzer};

/// Holds every setting that shapes how an index is written.
///
/// The set of knobs grows alongside the indexing implementation; at the moment
/// the analyzer and compound-file packing are configurable.
pub struct IndexWriterConfig {
    /// The analyzer applied to tokenized fields.
    pub analyzer: Box<dyn Analyzer>,
    /// Whether each new segment's files are packed into one `.cfs`/`.cfe` pair.
    pub use_compound_file: bool,
}

impl IndexWriterConfig {
    /// Creates a configuration using `analyzer`.
    pub fn new(analyzer: impl Analyzer + 'static) -> Self {
        IndexWriterConfig {
            analyzer: Box::new(analyzer),
            use_compound_file: false,
        }
    }

    /// Creates a configuration from an already boxed analyzer.
    pub fn with_boxed_analyzer(analyzer: Box<dyn Analyzer>) -> Self {
        IndexWriterConfig {
            analyzer,
            use_compound_file: false,
        }
    }

    /// Replaces the analyzer.
    pub fn set_analyzer(&mut self, analyzer: impl Analyzer + 'static) {
        self.analyzer = Box::new(analyzer);
    }

    /// Sets whether new segments are written as a single compound file.
    pub fn set_use_compound_file(&mut self, use_compound_file: bool) {
        self.use_compound_file = use_compound_file;
    }

    /// Enables compound-file packing, for chaining.
    pub fn with_use_compound_file(mut self, use_compound_file: bool) -> Self {
        self.use_compound_file = use_compound_file;
        self
    }
}

impl Default for IndexWriterConfig {
    fn default() -> Self {
        IndexWriterConfig::new(StandardAnalyzer::new())
    }
}
