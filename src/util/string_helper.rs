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
}
