//! Directory locks, Lucene's `Lock` and `LockFactory`.
//!
//! An index must be written by a single process at a time. Lucene enforces this
//! with a named exclusive lock (by convention `write.lock`); this port offers
//! the same idea through [`Directory::obtain_lock`](super::Directory::obtain_lock).
//! The filesystem directory backs a lock with an exclusively created file, while
//! the in-memory directory keeps a registry of held lock names.

use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};

/// An exclusive lock over some directory resource.
///
/// Dropping the lock also releases it, so callers that forget to call
/// [`close`](Lock::close) still make progress.
pub trait Lock: fmt::Debug + Send + Sync {
    /// Verifies the lock is still held.
    ///
    /// Mirrors Lucene's `ensureValid`; the filesystem lock reports an error once
    /// its lock file has been removed behind its back.
    fn ensure_valid(&self) -> Result<()>;

    /// Releases the lock.
    fn close(&self) -> Result<()>;
}

/// A lock that does nothing.
///
/// The default for directories that do not implement real locking.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLock;

impl Lock for NoLock {
    fn ensure_valid(&self) -> Result<()> {
        Ok(())
    }

    fn close(&self) -> Result<()> {
        Ok(())
    }
}

/// A lock backed by an exclusively created file on the local filesystem.
#[derive(Debug)]
pub struct FsLock {
    path: PathBuf,
}

impl FsLock {
    /// Creates a lock handle for an already-created lock file at `path`.
    pub fn new(path: PathBuf) -> Self {
        FsLock { path }
    }

    /// The lock file's path.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Lock for FsLock {
    fn ensure_valid(&self) -> Result<()> {
        if self.path.is_file() {
            Ok(())
        } else {
            Err(Error::corrupt(format!(
                "lock file no longer exists: {}",
                self.path.display()
            )))
        }
    }

    fn close(&self) -> Result<()> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }
}

impl Drop for FsLock {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// A lock recorded in a shared in-memory registry.
#[derive(Debug)]
pub struct InMemoryLock {
    name: String,
    registry: LockRegistry,
}

impl Lock for InMemoryLock {
    fn ensure_valid(&self) -> Result<()> {
        if self.registry.lock().unwrap().contains(&self.name) {
            Ok(())
        } else {
            Err(Error::corrupt(format!(
                "lock no longer valid: {}",
                self.name
            )))
        }
    }

    fn close(&self) -> Result<()> {
        self.registry.lock().unwrap().remove(&self.name);
        Ok(())
    }
}

impl Drop for InMemoryLock {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// The shared set of lock names held by an in-memory directory.
pub type LockRegistry = Arc<Mutex<BTreeSet<String>>>;

/// Creates a new, empty lock registry.
pub fn new_lock_registry() -> LockRegistry {
    Arc::new(Mutex::new(BTreeSet::new()))
}

/// Acquires `name` from an in-memory registry, or errors if it is already held.
pub fn acquire_in_memory_lock(registry: &LockRegistry, name: &str) -> Result<Box<dyn Lock>> {
    let mut held = registry.lock().unwrap();
    if held.contains(name) {
        return Err(Error::illegal_argument(format!(
            "lock already held: {name}"
        )));
    }
    held.insert(name.to_string());
    Ok(Box::new(InMemoryLock {
        name: name.to_string(),
        registry: Arc::clone(registry),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_lock_is_always_valid() {
        let lock = NoLock;
        assert!(lock.ensure_valid().is_ok());
        assert!(lock.close().is_ok());
    }

    #[test]
    fn in_memory_locks_are_exclusive() {
        let registry = new_lock_registry();
        let lock = acquire_in_memory_lock(&registry, "write.lock").unwrap();
        assert!(lock.ensure_valid().is_ok());
        assert!(acquire_in_memory_lock(&registry, "write.lock").is_err());

        lock.close().unwrap();
        // After release the name can be acquired again.
        let second = acquire_in_memory_lock(&registry, "write.lock").unwrap();
        drop(second);
        assert!(acquire_in_memory_lock(&registry, "write.lock").is_ok());
    }

    #[test]
    fn dropping_an_in_memory_lock_releases_it() {
        let registry = new_lock_registry();
        {
            let _lock = acquire_in_memory_lock(&registry, "a").unwrap();
            assert!(registry.lock().unwrap().contains("a"));
        }
        assert!(!registry.lock().unwrap().contains("a"));
    }
}
