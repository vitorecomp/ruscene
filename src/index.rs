//! Index writing and reading.
//!
//! Mirrors Lucene's `org.apache.lucene.index` package.

pub mod index_config;
pub mod index_writer;

pub use index_config::IndexWriterConfig;
pub use index_writer::IndexWriter;
