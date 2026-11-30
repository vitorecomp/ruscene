//! Writing documents into a [`Directory`], Lucene's `IndexWriter`.
//!
//! Only the shape of the API is in place for this milestone: the writer owns a
//! configuration and a directory, and the document pipeline itself will be
//! filled in with the codec work.

use crate::document::Document;
use crate::error::Result;
use crate::store::Directory;

use super::index_config::IndexWriterConfig;

/// Adds documents to an index and makes them searchable on commit.
pub struct IndexWriter {
    /// The configuration this writer was created with.
    pub config: IndexWriterConfig,
    /// The directory the index is written to.
    pub directory: Box<dyn Directory>,
}

impl IndexWriter {
    /// Creates a writer that stores its index in `directory`.
    pub fn new(config: IndexWriterConfig, directory: Box<dyn Directory>) -> Self {
        IndexWriter { config, directory }
    }

    /// Buffers a document for indexing.
    pub fn add_document(&mut self, document: Document) {
        let _ = document;
        todo!("indexing is not implemented yet")
    }

    /// Flushes buffered changes and makes them visible to readers.
    pub fn commit(&mut self) -> Result<()> {
        todo!("indexing is not implemented yet")
    }

    /// Commits outstanding changes and releases the directory.
    pub fn close(&mut self) -> Result<()> {
        todo!("indexing is not implemented yet")
    }
}
