//! IO context hints, Lucene's `IOContext`.

use std::fmt;

/// A compact set of flags describing why a file is being opened.
///
/// The flags are advisory: a [`super::Directory`] may use them to pick an access
/// strategy (for example, memory mapping a merge input but not a flush).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct IOContext {
    flags: u8,
}

impl IOContext {
    const FLUSH_BIT: u8 = 1 << 0;
    const READ_ONCE_BIT: u8 = 1 << 1;
    const MERGE_BIT: u8 = 1 << 2;

    /// The default context.
    pub const DEFAULT: IOContext = IOContext { flags: 0 };

    /// Used when writing a segment during a flush.
    pub const FLUSH: IOContext = IOContext {
        flags: Self::FLUSH_BIT,
    };

    /// Used when reading a file exactly once (for example, a commit).
    pub const READ_ONCE: IOContext = IOContext {
        flags: Self::READ_ONCE_BIT,
    };

    /// Used when writing a merged segment.
    pub const MERGE: IOContext = IOContext {
        flags: Self::MERGE_BIT,
    };

    /// Returns a copy with the flush flag set.
    pub const fn with_flush(self) -> IOContext {
        IOContext {
            flags: self.flags | Self::FLUSH_BIT,
        }
    }

    /// Returns a copy with the read-once flag set.
    pub const fn with_read_once(self) -> IOContext {
        IOContext {
            flags: self.flags | Self::READ_ONCE_BIT,
        }
    }

    /// Returns a copy with the merge flag set.
    pub const fn with_merge(self) -> IOContext {
        IOContext {
            flags: self.flags | Self::MERGE_BIT,
        }
    }

    /// Whether the flush flag is set.
    pub const fn is_flush(self) -> bool {
        self.flags & Self::FLUSH_BIT != 0
    }

    /// Whether the read-once flag is set.
    pub const fn is_read_once(self) -> bool {
        self.flags & Self::READ_ONCE_BIT != 0
    }

    /// Whether the merge flag is set.
    pub const fn is_merge(self) -> bool {
        self.flags & Self::MERGE_BIT != 0
    }
}

impl fmt::Debug for IOContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        if self.is_flush() {
            parts.push("flush");
        }
        if self.is_read_once() {
            parts.push("readOnce");
        }
        if self.is_merge() {
            parts.push("merge");
        }
        if parts.is_empty() {
            parts.push("default");
        }
        write!(f, "IOContext({})", parts.join("|"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_combine() {
        let ctx = IOContext::FLUSH.with_read_once();
        assert!(ctx.is_flush());
        assert!(ctx.is_read_once());
        assert!(!ctx.is_merge());
        assert_eq!(IOContext::default(), IOContext::DEFAULT);
    }
}
