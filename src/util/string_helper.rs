//! String and identifier helpers, Lucene's `org.apache.lucene.util.StringHelper`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::constants::ID_LENGTH;

/// Generates a random 16-byte identifier, like `StringHelper.randomId`.
///
/// The implementation is a small xorshift seeded from the clock and a process
/// wide counter, so it needs no external RNG dependency while still producing
/// distinct ids for successive segments and commits.
pub fn random_id() -> [u8; ID_LENGTH] {
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let mut state = nanos
        ^ COUNTER
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);

    let mut id = [0u8; ID_LENGTH];
    for chunk in id.chunks_mut(8) {
        // xorshift64: cheap, dependency-free spreading.
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        chunk.copy_from_slice(&state.to_le_bytes()[..chunk.len()]);
    }
    id
}

/// Formats a non-negative generation in base 36 (lowercase), matching
/// `Long.toString(value, Character.MAX_RADIX)`.
///
/// Lucene uses this for the generation suffix of per-segment file names and
/// index headers (`IndexFileNames.fileNameFromGeneration`).
///
/// # Panics
///
/// Panics when `value` is negative; generations are non-negative by
/// construction.
pub fn long_to_base36(value: i64) -> String {
    assert!(value >= 0, "generation must be non-negative");
    if value == 0 {
        return "0".to_string();
    }
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut value = value as u64;
    let mut out = Vec::with_capacity(13);
    while value > 0 {
        out.push(DIGITS[(value % 36) as usize]);
        value /= 36;
    }
    out.reverse();
    String::from_utf8(out).expect("base-36 digits are ASCII")
}

/// Formats an id as uppercase hex, matching `StringHelper.idToString`.
pub fn id_to_string(id: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(2 + id.len() * 2);
    out.push_str("0x");
    for byte in id {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0F) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn random_ids_are_distinct() {
        let ids: HashSet<[u8; ID_LENGTH]> = (0..1000).map(|_| random_id()).collect();
        assert_eq!(ids.len(), 1000);
    }

    #[test]
    fn id_to_string_is_uppercase_hex() {
        assert_eq!(id_to_string(&[0x00, 0xAB, 0xFF]), "0x00ABFF");
    }

    #[test]
    fn long_to_base36_matches_java() {
        assert_eq!(long_to_base36(0), "0");
        assert_eq!(long_to_base36(1), "1");
        assert_eq!(long_to_base36(9), "9");
        assert_eq!(long_to_base36(10), "a");
        assert_eq!(long_to_base36(35), "z");
        assert_eq!(long_to_base36(36), "10");
        assert_eq!(long_to_base36(35 * 36 + 35), "zz");
        assert_eq!(long_to_base36(1_000_000), "lfls");
        assert_eq!(long_to_base36(i64::MAX), "1y2p0ij32e8e7");
    }
}
