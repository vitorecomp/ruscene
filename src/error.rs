//! Error types shared across the crate.
//!
//! Lucene signals recoverable storage problems with `IOException` and data
//! corruption with `CorruptIndexException`. Both are represented here by
//! [`enum@Error`], which the rest of the crate returns through [`Result`].

use std::io;

use thiserror::Error;

/// Convenience alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// The crate-wide error type.
#[derive(Debug, Error)]
pub enum Error {
    /// An underlying IO failure.
    #[error("io error: {0}")]
    Io(#[from] io::Error),

    /// The stream ended before the expected number of bytes could be read.
    #[error("unexpected end of input: expected {expected} more byte(s) at offset {offset}")]
    Eof {
        /// Number of bytes the caller tried to read.
        expected: usize,
        /// Offset at which the read was attempted.
        offset: u64,
    },

    /// On-disk data did not match the expected format.
    #[error("corrupt index: {0}")]
    Corrupt(String),

    /// A caller supplied a value that violates a precondition.
    #[error("invalid argument: {0}")]
    IllegalArgument(String),

    /// A stored checksum did not match the recomputed value.
    #[error("checksum mismatch: expected {expected:#010x}, computed {actual:#010x}")]
    ChecksumMismatch {
        /// The checksum that was stored alongside the data.
        expected: u32,
        /// The checksum recomputed from the data.
        actual: u32,
    },

    /// Any other error.
    #[error("{0}")]
    Other(String),
}

impl Error {
    /// Creates a [`Error::Corrupt`] from anything string-like.
    pub fn corrupt(msg: impl Into<String>) -> Self {
        Error::Corrupt(msg.into())
    }

    /// Creates an [`Error::IllegalArgument`] from anything string-like.
    pub fn illegal_argument(msg: impl Into<String>) -> Self {
        Error::IllegalArgument(msg.into())
    }
}

impl From<Error> for io::Error {
    fn from(err: Error) -> io::Error {
        match err {
            Error::Io(io) => io,
            other => io::Error::new(io::ErrorKind::InvalidData, other.to_string()),
        }
    }
}
