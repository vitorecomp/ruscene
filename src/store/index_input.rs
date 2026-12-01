//! The [`IndexInput`] trait: a random access, seekable byte stream.

use crate::error::Result;

use super::DataInput;

/// A seekable stream over a [`File`](super::Directory) entry.
///
/// Adds positioning and slicing on top of [`DataInput`], mirroring Lucene's
/// `IndexInput`. Like Lucene's, it is usable from several threads, which is what
/// lets an [`IndexReader`](crate::index::IndexReader) be shared.
pub trait IndexInput: DataInput + Send + Sync {
    /// Duplicates this input with an independent file pointer.
    fn clone_box(&self) -> Box<dyn IndexInput>;

    /// The current position in the file.
    fn file_pointer(&self) -> u64;

    /// Moves the file pointer to `position`.
    fn seek(&mut self, position: u64) -> Result<()>;

    /// The total length of the file.
    fn length(&self) -> u64;

    /// The name of the file this input reads from.
    fn name(&self) -> &str;

    /// Creates a sub-input viewing `length` bytes starting at `offset`.
    fn slice(&self, description: &str, offset: u64, length: u64) -> Result<Box<dyn IndexInput>>;

    /// Releases any resources held by the input.
    fn close(&mut self) -> Result<()> {
        Ok(())
    }
}

impl Clone for Box<dyn IndexInput> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}
