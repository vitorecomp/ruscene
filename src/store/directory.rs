//! The [`Directory`] trait: a flat namespace of named byte streams.
//!
//! Mirrors Lucene's `org.apache.lucene.store.Directory`. Every index file is
//! identified by a plain name (no path separators); where and how those files
//! are persisted is left to the implementation ([`RamDirectory`](super::RamDirectory)
//! keeps them in memory, [`FsDirectory`](super::FsDirectory) on disk).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::Result;

use super::lock::{Lock, NoLock};
use super::{IOContext, IndexInput, IndexOutput};

/// Builds a process-unique temporary file name.
pub(crate) fn next_temp_name(prefix: &str, suffix: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}{}_{sequence}{suffix}", std::process::id())
}

/// A flat, deletion- and rename-capable namespace of named byte streams.
///
/// All names must be simple file names without separators. Implementations must
/// be safe to share behind a read lock for the read-only methods; the
/// mutating methods take `&self` and are expected to synchronise internally.
///
/// [`RamDirectory`]: super::RamDirectory
/// [`FsDirectory`]: super::FsDirectory
pub trait Directory: fmt::Debug + Send + Sync {
    /// Duplicates this handle, sharing the same underlying files.
    fn clone_box(&self) -> Box<dyn Directory>;

    /// Creates a new, empty file for writing, truncating any existing one.
    fn create_output(&self, name: &str, context: IOContext) -> Result<Box<dyn IndexOutput>>;

    /// Creates a new, uniquely named file for writing.
    fn create_temp_output(
        &self,
        prefix: &str,
        suffix: &str,
        context: IOContext,
    ) -> Result<Box<dyn IndexOutput>>;

    /// Opens an existing file for reading.
    fn open_input(&self, name: &str, context: IOContext) -> Result<Box<dyn IndexInput>>;

    /// Returns the length in bytes of an existing file.
    fn file_length(&self, name: &str) -> Result<u64>;

    /// Deletes a file. Deleting a missing file is not an error.
    fn delete_file(&self, name: &str) -> Result<()>;

    /// Whether a file with this name exists.
    fn file_exists(&self, name: &str) -> bool;

    /// Lists every file in the directory, in lexicographic order.
    fn list_all(&self) -> Result<Vec<String>>;

    /// Atomically renames `source` to `dest`, replacing `dest` if it exists.
    fn rename(&self, source: &str, dest: &str) -> Result<()>;

    /// Forces the named files (or all files, if empty) to stable storage.
    fn sync(&self, names: &[String]) -> Result<()>;

    /// Forces directory metadata to stable storage.
    fn sync_meta_data(&self) -> Result<()>;

    /// Obtains an exclusive lock named `name`.
    ///
    /// The default returns a no-op lock; the filesystem and RAM directories
    /// override this with real mutual exclusion. Callers release the lock by
    /// dropping it or calling [`Lock::close`].
    fn obtain_lock(&self, name: &str) -> Result<Box<dyn Lock>> {
        let _ = name;
        Ok(Box::new(NoLock))
    }

    /// Releases any resources held by the directory.
    fn close(&self) -> Result<()> {
        Ok(())
    }
}

impl Clone for Box<dyn Directory> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}
