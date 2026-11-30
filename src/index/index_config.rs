//! Configuration for an [`IndexWriter`](super::IndexWriter).
//!
//! Mirrors Lucene's `IndexWriterConfig`.

use std::fmt;

use crate::analysis::{Analyzer, StandardAnalyzer};

use super::merge_policy::{MergePolicy, NoMergePolicy};

/// Holds every setting that shapes how an index is written.
///
/// The set of knobs grows alongside the indexing implementation; at the moment
/// the analyzer, compound-file packing and merge policy are configurable.
pub struct IndexWriterConfig {
    /// The analyzer applied to tokenized fields.
    pub analyzer: Box<dyn Analyzer>,
    /// Whether each new segment's files are packed into one `.cfs`/`.cfe` pair.
    pub use_compound_file: bool,
    /// Decides whether the writer merges after a commit.
    pub merge_policy: Box<dyn MergePolicy>,
}

impl fmt::Debug for IndexWriterConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("IndexWriterConfig")
            .field("analyzer", &self.analyzer)
            .field("use_compound_file", &self.use_compound_file)
            .field("merge_policy", &self.merge_policy)
            .finish()
    }
}

impl IndexWriterConfig {
    /// Creates a configuration using `analyzer`.
    pub fn new(analyzer: impl Analyzer + 'static) -> Self {
        IndexWriterConfig {
            analyzer: Box::new(analyzer),
            use_compound_file: false,
            merge_policy: Box::new(NoMergePolicy),
        }
    }

    /// Creates a configuration from an already boxed analyzer.
    pub fn with_boxed_analyzer(analyzer: Box<dyn Analyzer>) -> Self {
        IndexWriterConfig {
            analyzer,
            use_compound_file: false,
            merge_policy: Box::new(NoMergePolicy),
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

    /// Replaces the merge policy.
    pub fn set_merge_policy(&mut self, merge_policy: impl MergePolicy + 'static) {
        self.merge_policy = Box::new(merge_policy);
    }

    /// Sets the merge policy, for chaining.
    pub fn with_merge_policy(mut self, merge_policy: impl MergePolicy + 'static) -> Self {
        self.merge_policy = Box::new(merge_policy);
        self
    }
}

impl Default for IndexWriterConfig {
    fn default() -> Self {
        IndexWriterConfig::new(StandardAnalyzer::new())
    }
}
