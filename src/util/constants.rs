//! Format constants and version identifiers.

/// Maximum length of an array used by Lucene's variable length encoders.
///
/// Matches `ArrayUtil.MAX_ARRAY_LENGTH` (`(1 << 31) - 2 - 8`).
pub const MAX_ARRAY_LENGTH: usize = (1usize << 31) - 2 - 8;

/// Default byte block size used by the byte block pool.
///
/// Matches `ByteBlockPool.BYTE_BLOCK_SIZE`.
pub const BYTE_BLOCK_SIZE: usize = 1 << 15;

/// Length in bytes of a Lucene object identifier.
///
/// Matches `org.apache.lucene.util.StringHelper.ID_LENGTH`.
pub const ID_LENGTH: usize = 16;

/// An encoded Lucene version.
///
/// Lucene packs a version into an `int` as `major << 24 | minor << 16 | bug << 8`
/// (see `org.apache.lucene.util.Version`). The exact value only matters once we
/// start emitting Lucene compatible codec headers, but carrying it now keeps the
/// reference target explicit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// Major component.
    pub major: i32,
    /// Minor component.
    pub minor: i32,
    /// Bugfix component.
    pub bug: i32,
}

impl Version {
    /// Creates a version from its components.
    pub const fn new(major: i32, minor: i32, bug: i32) -> Self {
        Version { major, minor, bug }
    }

    /// Lucene 10.0.0.
    pub const LUCENE_10_0_0: Version = Version::new(10, 0, 0);

    /// Lucene 10.6.0, the release this port mirrors.
    pub const LUCENE_10_6_0: Version = Version::new(10, 6, 0);

    /// The version this port currently mirrors.
    pub const LATEST: Version = Version::LUCENE_10_6_0;

    /// Encodes the version the way Lucene does.
    pub const fn encode(self) -> i32 {
        (self.major << 24) | (self.minor << 16) | (self.bug << 8)
    }

    /// Decodes a version encoded by [`Version::encode`].
    pub const fn decode(encoded: i32) -> Self {
        Version {
            major: (encoded >> 24) & 0xFF,
            minor: (encoded >> 16) & 0xFF,
            bug: (encoded >> 8) & 0xFF,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_encode_roundtrip() {
        let v = Version::new(9, 11, 2);
        assert_eq!(Version::decode(v.encode()), v);
        assert_eq!(Version::LUCENE_10_0_0.encode(), 10 << 24);
    }
}
