//! CRC32 helpers.
//!
//! Lucene uses `java.util.zip.CRC32` (the IEEE polynomial) for its
//! `ChecksumIndexInput`/`ChecksumIndexOutput` framing, so `crc32fast` is a drop
//! in replacement here.

pub use crc32fast::Hasher;

/// Computes the CRC32 checksum of `bytes`.
pub fn crc32(bytes: &[u8]) -> u32 {
    crc32fast::hash(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_vector() {
        // The classic "123456789" CRC32 test vector.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn hasher_accumulates() {
        let mut hasher = Hasher::new();
        hasher.update(b"1234");
        hasher.update(b"56789");
        assert_eq!(hasher.finalize(), 0xCBF4_3926);
    }
}
