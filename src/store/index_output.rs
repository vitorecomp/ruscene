//! The [`IndexOutput`] trait: an append-only byte stream.

use crate::error::Result;

use super::DataOutput;

/// An append-only stream writing to a [`File`](super::Directory) entry.
///
/// Mirrors Lucene's `IndexOutput`.
pub trait IndexOutput: DataOutput {
    /// The number of bytes written so far.
    fn file_pointer(&self) -> u64;

    /// The name of the file this output writes to.
    fn name(&self) -> &str;

    /// The running checksum of the bytes written, if the output tracks one.
    fn checksum(&self) -> u64 {
        0
    }

    /// Flushes buffered data and releases resources.
    fn close(&mut self) -> Result<()> {
        Ok(())
    }
}
