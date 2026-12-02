//! LZ4 block compression, a port of Lucene's `org.apache.lucene.util.compress.LZ4`.
//!
//! Lucene uses this to compress the doc values term dictionary. The byte layout
//! is the standard LZ4 block format, and this port reproduces Lucene's *encoder*
//! choices exactly (hash function, memory usage, dictionary handling and match
//! selection) so the compressed bytes match what `LZ4.compressWithDictionary`
//! produces. The decoder accepts anything the encoder emits.
//!
//! Two hash-table strategies are implemented, matching Lucene: the
//! `FastCompressionHashTable` used by the doc values consumer, and the
//! `HighCompressionHashTable` used by the block-tree suffix writer.

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

/// Maximum distance between two matching sequences (`LZ4.MAX_DISTANCE`).
pub const MAX_DISTANCE: usize = 1 << 16;

/// Log of the memory used by the fast hash table (`LZ4.MEMORY_USAGE`).
const MEMORY_USAGE: u32 = 14;

/// Minimum length of a match (`LZ4.MIN_MATCH`).
const MIN_MATCH: usize = 4;

/// The last literals are always encoded verbatim (`LZ4.LAST_LITERALS`).
const LAST_LITERALS: usize = 5;

/// Log of the high-compression hash table (`LZ4.HASH_LOG_HC`).
const HASH_LOG_HC: u32 = 15;

/// Size of the high-compression hash table (`LZ4.HASH_TABLE_SIZE_HC`).
const HASH_TABLE_SIZE_HC: usize = 1 << HASH_LOG_HC;

/// Maximum number of chain positions tried per match (`LZ4.HighCompressionHashTable`).
const MAX_ATTEMPTS: usize = 256;

/// The LZ4 hash function, `(i * -1640531535) >>> (32 - hash_bits)`.
fn hash(value: u32, hash_bits: u32) -> usize {
    (value.wrapping_mul(0x9E37_79B1) >> (32 - hash_bits)) as usize
}

/// Reads four bytes as a little-endian `u32`, Lucene's `readInt`.
///
/// Lucene uses the native byte order; little-endian is the native order on the
/// platforms this port targets.
fn read_int(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// The number of matching bytes at `o1` and `o2`, up to `limit`.
///
/// Mirrors `Arrays.mismatch(b, o1, limit, b, o2, limit)`. The two ranges share
/// the same end and `o1 < o2`, so this returns the length of the shorter range
/// when one is a prefix of the other.
fn common_bytes(bytes: &[u8], o1: usize, o2: usize, limit: usize) -> usize {
    let len1 = limit - o1;
    let len2 = limit - o2;
    let count = len1.min(len2);
    let mut i = 0;
    while i < count && bytes[o1 + i] == bytes[o2 + i] {
        i += 1;
    }
    if i == count && len1 != len2 { count } else { i }
}

/// Lucene's `FastCompressionHashTable`: the last occurrence of each hashed
/// four-byte sequence, in at most 16 kB of memory.
///
/// The table is reused across calls and is deliberately *not* cleared between
/// them; `get` validates every candidate against the current buffer. This is
/// observable in the compressed output, so it is preserved here verbatim.
#[derive(Clone, Debug)]
pub struct HashTable {
    /// Hash table entries, storing offsets relative to `base`.
    table: Vec<u32>,
    /// Whether entries hold full `u32` offsets (otherwise the low 16 bits).
    bits: u32,
    base: usize,
    last_off: i64,
    end: usize,
    hash_log: u32,
}

impl Default for HashTable {
    fn default() -> Self {
        HashTable::new()
    }
}

/// A strategy for finding candidate matches during compression.
///
/// Mirrors Lucene's `LZ4.HashTable` hierarchy: the fast strategy keeps only the
/// last occurrence of each hash, while the high-compression one walks a chain of
/// up to 256 occurrences.
trait HashTableImpl {
    /// Resets the table for a new compression of `bytes[off..off + len]`.
    fn reset(&mut self, bytes: &[u8], off: usize, len: usize);
    /// Seeds the table with every position in the dictionary region.
    fn init_dictionary(&mut self, bytes: &[u8], dict_len: usize);
    /// Returns the position of an earlier equal four-byte sequence, if any.
    fn get(&mut self, bytes: &[u8], off: usize) -> Option<usize>;
    /// Returns an older equal four-byte sequence than `off`, if any.
    ///
    /// Only the high-compression table tracks these.
    fn previous(&mut self, bytes: &[u8], off: usize) -> Option<usize>;
}

impl HashTable {
    /// Creates an empty hash table (`LZ4.FastCompressionHashTable`).
    pub fn new() -> Self {
        HashTable {
            table: Vec::new(),
            bits: 0,
            base: 0,
            last_off: -1,
            end: 0,
            hash_log: 0,
        }
    }

    /// Stores `value` at `slot`, truncating to the table's width.
    fn set(&mut self, slot: usize, value: u32) {
        if self.bits == 16 {
            self.table[slot] = value & 0xFFFF;
        } else {
            self.table[slot] = value;
        }
    }

    /// The value currently stored at `slot`, then stores `value`.
    fn get_and_set(&mut self, slot: usize, value: u32) -> u32 {
        let previous = self.table[slot];
        if self.bits == 16 {
            self.table[slot] = value & 0xFFFF;
        } else {
            self.table[slot] = value;
        }
        previous
    }
}

impl HashTableImpl for HashTable {
    fn reset(&mut self, _bytes: &[u8], off: usize, len: usize) {
        self.base = off;
        self.end = off + len;
        let bits_per_offset: u32 = if len - LAST_LITERALS < (1 << 16) {
            16
        } else {
            32
        };
        let bits_per_offset_log = 32 - (bits_per_offset - 1).leading_zeros();
        self.hash_log = MEMORY_USAGE + 3 - bits_per_offset_log;
        let needed = 1usize << self.hash_log;
        if self.table.is_empty() || self.table.len() < needed || self.bits < bits_per_offset {
            self.table = vec![0u32; needed];
            self.bits = bits_per_offset;
        }
        self.last_off = off as i64 - 1;
    }

    fn init_dictionary(&mut self, bytes: &[u8], dict_len: usize) {
        for i in 0..dict_len {
            let value = read_int(bytes, self.base + i);
            let slot = hash(value, self.hash_log);
            self.set(slot, i as u32);
        }
        self.last_off += dict_len as i64;
    }

    fn get(&mut self, bytes: &[u8], off: usize) -> Option<usize> {
        let value = read_int(bytes, off);
        let slot = hash(value, self.hash_log);
        let reference = self.base + self.get_and_set(slot, (off - self.base) as u32) as usize;
        self.last_off = off as i64;
        if reference < off && off - reference < MAX_DISTANCE && read_int(bytes, reference) == value
        {
            Some(reference)
        } else {
            None
        }
    }

    fn previous(&mut self, _bytes: &[u8], _off: usize) -> Option<usize> {
        None
    }
}

/// Lucene's `LZ4.HighCompressionHashTable`: chains of up to 256 occurrences of
/// each hashed four-byte sequence within the last 64 kB.
///
/// The table is reused across calls and, like Lucene's, is only partially
/// cleared between them; the stale entries are validated by the `get`/`previous`
/// guards, and this reuse is observable in the compressed output.
#[derive(Clone, Debug)]
pub struct HighCompressionHashTable {
    /// The most recent offset of each hash, as an absolute file offset (`-1` for
    /// empty). Stale entries from earlier calls are filtered by `get`.
    hash_table: Vec<i32>,
    /// The delta to the previous occurrence of the four bytes ending at a
    /// position, indexed by the position modulo [`MAX_DISTANCE`] (`0xFFFF` for
    /// none).
    chain_table: Vec<u16>,
    base: usize,
    next: usize,
    end: usize,
    attempts: usize,
}

impl Default for HighCompressionHashTable {
    fn default() -> Self {
        HighCompressionHashTable::new()
    }
}

impl HighCompressionHashTable {
    /// Creates an empty high-compression hash table.
    pub fn new() -> Self {
        HighCompressionHashTable {
            hash_table: vec![-1; HASH_TABLE_SIZE_HC],
            chain_table: vec![0xFFFF; MAX_DISTANCE],
            base: 0,
            next: 0,
            end: 0,
            attempts: 0,
        }
    }

    /// The hash-bucket index of a four-byte sequence, `LZ4.hashHC`.
    fn hash_hc(value: u32) -> usize {
        hash(value, HASH_LOG_HC)
    }

    /// Records the four bytes at `off` in both tables (`addHash`).
    fn add_hash(&mut self, bytes: &[u8], off: usize) {
        let value = read_int(bytes, off);
        let slot = Self::hash_hc(value);
        let mut delta = off as i64 - self.hash_table[slot] as i64;
        if delta <= 0 || delta >= MAX_DISTANCE as i64 {
            delta = (MAX_DISTANCE - 1) as i64;
        }
        self.chain_table[off & (MAX_DISTANCE - 1)] = delta as u16;
        self.hash_table[slot] = off as i32;
    }
}

impl HashTableImpl for HighCompressionHashTable {
    fn reset(&mut self, _bytes: &[u8], off: usize, len: usize) {
        if self.end.saturating_sub(self.base) < self.chain_table.len() {
            // The previous call covered less than 64 kB: clear only the chain
            // entries it could have written, keeping the rest of the table.
            let start_offset = self.base & (MAX_DISTANCE - 1);
            let end_offset = if self.end == 0 {
                0
            } else {
                ((self.end - 1) & (MAX_DISTANCE - 1)) + 1
            };
            if start_offset < end_offset {
                self.chain_table[start_offset..end_offset].fill(0xFFFF);
            } else {
                self.chain_table[..end_offset].fill(0xFFFF);
                self.chain_table[start_offset..].fill(0xFFFF);
            }
        } else {
            self.hash_table.fill(-1);
            self.chain_table.fill(0xFFFF);
        }
        self.base = off;
        self.next = off;
        self.end = off + len;
    }

    fn init_dictionary(&mut self, bytes: &[u8], dict_len: usize) {
        for i in 0..dict_len {
            self.add_hash(bytes, self.base + i);
        }
        self.next += dict_len;
    }

    fn get(&mut self, bytes: &[u8], off: usize) -> Option<usize> {
        while self.next < off {
            self.add_hash(bytes, self.next);
            self.next += 1;
        }

        let value = read_int(bytes, off);
        let slot = Self::hash_hc(value);
        self.attempts = 0;
        let reference = self.hash_table[slot];
        if reference < 0 || reference as usize >= off {
            // Remainder from a previous call to `compress`.
            return None;
        }
        let min = self.base.max(off.saturating_sub(MAX_DISTANCE - 1));
        let mut r = reference as usize;
        while r >= min && self.attempts < MAX_ATTEMPTS {
            if read_int(bytes, r) == value {
                return Some(r);
            }
            let delta = self.chain_table[r & (MAX_DISTANCE - 1)] as usize;
            if delta > r {
                break;
            }
            r -= delta;
            self.attempts += 1;
        }
        None
    }

    fn previous(&mut self, bytes: &[u8], off: usize) -> Option<usize> {
        let value = read_int(bytes, off);
        let mut reference = off as i64 - (self.chain_table[off & (MAX_DISTANCE - 1)] as i64);
        while reference >= self.base as i64 && self.attempts < MAX_ATTEMPTS {
            let r = reference as usize;
            if read_int(bytes, r) == value {
                return Some(r);
            }
            reference -= self.chain_table[r & (MAX_DISTANCE - 1)] as i64;
            self.attempts += 1;
        }
        None
    }
}

/// Writes `l` using LZ4's variable-length integer encoding.
fn encode_len(l: usize, out: &mut dyn DataOutput) -> Result<()> {
    let mut remaining = l;
    while remaining >= 0xFF {
        out.write_byte(0xFF)?;
        remaining -= 0xFF;
    }
    out.write_byte(remaining as u8)
}

/// Writes a token plus the literal bytes it announces.
fn encode_literals(
    bytes: &[u8],
    token: u8,
    anchor: usize,
    literal_len: usize,
    out: &mut dyn DataOutput,
) -> Result<()> {
    out.write_byte(token)?;
    if literal_len >= 0x0F {
        encode_len(literal_len - 0x0F, out)?;
    }
    out.write_bytes(&bytes[anchor..anchor + literal_len])
}

/// Encodes one literal run followed by a match.
fn encode_sequence(
    bytes: &[u8],
    anchor: usize,
    match_ref: usize,
    match_off: usize,
    match_len: usize,
    out: &mut dyn DataOutput,
) -> Result<()> {
    let literal_len = match_off - anchor;
    let token = ((literal_len.min(0x0F) as u8) << 4) | (match_len - MIN_MATCH).min(0x0F) as u8;
    encode_literals(bytes, token, anchor, literal_len, out)?;

    let match_dec = match_off - match_ref;
    out.write_short(match_dec as i16)?;

    if match_len >= MIN_MATCH + 0x0F {
        encode_len(match_len - 0x0F - MIN_MATCH, out)?;
    }
    Ok(())
}

/// Writes the trailing literals that close a block.
fn encode_last_literals(
    bytes: &[u8],
    anchor: usize,
    literal_len: usize,
    out: &mut dyn DataOutput,
) -> Result<()> {
    let token = (literal_len.min(0x0F) as u8) << 4;
    encode_literals(bytes, token, anchor, literal_len, out)
}

/// The shared LZ4 compression loop, generic over the match-finding strategy.
fn compress_impl<H: HashTableImpl>(
    bytes: &[u8],
    dict_off: usize,
    dict_len: usize,
    len: usize,
    out: &mut dyn DataOutput,
    ht: &mut H,
) -> Result<()> {
    if dict_len > MAX_DISTANCE {
        return Err(Error::illegal_argument(format!(
            "dictLen must not be greater than 64kB, but got {dict_len}"
        )));
    }

    let end = dict_off + dict_len + len;
    let mut off = dict_off + dict_len;
    let mut anchor = off;

    if len > LAST_LITERALS + MIN_MATCH {
        let limit = end - LAST_LITERALS;
        let match_limit = limit - MIN_MATCH;
        ht.reset(bytes, dict_off, dict_len + len);
        ht.init_dictionary(bytes, dict_len);

        'main: while off <= limit {
            let mut reference;
            loop {
                if off >= match_limit {
                    break 'main;
                }
                match ht.get(bytes, off) {
                    Some(found) => {
                        reference = found;
                        break;
                    }
                    None => off += 1,
                }
            }

            let mut match_len =
                MIN_MATCH + common_bytes(bytes, reference + MIN_MATCH, off + MIN_MATCH, limit);

            // Try to find a better (more distant, longer) match, as the
            // high-compression table does.
            let min = off.saturating_sub(MAX_DISTANCE - 1).max(dict_off);
            let mut r = ht.previous(bytes, reference);
            while let Some(previous) = r {
                if previous < min {
                    break;
                }
                let previous_len =
                    MIN_MATCH + common_bytes(bytes, previous + MIN_MATCH, off + MIN_MATCH, limit);
                if previous_len > match_len {
                    reference = previous;
                    match_len = previous_len;
                }
                r = ht.previous(bytes, previous);
            }

            encode_sequence(bytes, anchor, reference, off, match_len, out)?;
            off += match_len;
            anchor = off;
        }
    }

    encode_last_literals(bytes, anchor, end - anchor, out)
}

/// Compresses `bytes[dict_off + dict_len..dict_off + dict_len + len]` into `out`.
///
/// `bytes[dict_off..dict_off + dict_len]` is used as a preset dictionary and
/// must be at most [`MAX_DISTANCE`] bytes. This is Lucene's
/// `LZ4.compressWithDictionary` with a [`HashTable`].
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] if `dict_len` exceeds [`MAX_DISTANCE`].
pub fn compress_with_dictionary(
    bytes: &[u8],
    dict_off: usize,
    dict_len: usize,
    len: usize,
    out: &mut dyn DataOutput,
    ht: &mut HashTable,
) -> Result<()> {
    compress_impl(bytes, dict_off, dict_len, len, out, ht)
}

/// Compresses `bytes[off..off + len]` into `out` with the high-compression
/// match finder, Lucene's `LZ4.compress(byte[], int, int, DataOutput, HashTable)`
/// when passed a `HighCompressionHashTable`.
pub fn compress(
    bytes: &[u8],
    off: usize,
    len: usize,
    out: &mut dyn DataOutput,
    ht: &mut HighCompressionHashTable,
) -> Result<()> {
    compress_impl(bytes, off, 0, len, out, ht)
}

/// Decompresses `decompressed_len` bytes into `dest[d_off..]`.
///
/// `dest[..d_off]` must already hold the dictionary the block was compressed
/// with, exactly as Lucene's `LZ4.decompress`. Returns the end offset
/// (`d_off + decompressed_len`).
///
/// # Errors
///
/// Returns [`Error::Corrupt`] for a zero or out-of-range match offset, and
/// propagates IO errors from `compressed`.
pub fn decompress(
    compressed: &mut dyn DataInput,
    decompressed_len: usize,
    dest: &mut [u8],
    d_off: usize,
) -> Result<usize> {
    let dest_end = d_off + decompressed_len;
    let mut d = d_off;

    loop {
        let token = compressed.read_byte()?;
        let mut literal_len = (token >> 4) as usize;
        if literal_len != 0 {
            if literal_len == 0x0F {
                loop {
                    let len = compressed.read_byte()?;
                    literal_len += len as usize;
                    if len != 0xFF {
                        break;
                    }
                }
            }
            compressed.read_bytes(&mut dest[d..d + literal_len])?;
            d += literal_len;
        }

        if d >= dest_end {
            break;
        }

        let match_dec = compressed.read_short()? as u16 as usize;
        if match_dec == 0 {
            return Err(Error::corrupt("offset 0 is invalid"));
        }
        if match_dec > d {
            return Err(Error::corrupt(format!(
                "match offset {match_dec} is invalid, only {d} bytes are available"
            )));
        }

        let mut match_len = (token & 0x0F) as usize;
        if match_len == 0x0F {
            loop {
                let len = compressed.read_byte()?;
                match_len += len as usize;
                if len != 0xFF {
                    break;
                }
            }
        }
        match_len += MIN_MATCH;

        let fast_len = (match_len + 7) & !7;
        if match_dec < match_len || d + fast_len > dest_end {
            // Overlapping copy, byte by byte.
            let mut reference = d - match_dec;
            let end = d + match_len;
            while d < end {
                dest[d] = dest[reference];
                d += 1;
                reference += 1;
            }
        } else {
            dest.copy_within(d - match_dec..d - match_dec + fast_len, d);
            d += match_len;
        }
    }

    Ok(d)
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    fn compress_bytes(bytes: &[u8], dict_len: usize) -> Vec<u8> {
        let mut out = ByteArrayDataOutput::new();
        let mut ht = HashTable::new();
        compress_with_dictionary(
            bytes,
            0,
            dict_len,
            bytes.len() - dict_len,
            &mut out,
            &mut ht,
        )
        .unwrap();
        out.into_bytes()
    }

    fn decompress_bytes(compressed: &[u8], dict: &[u8], len: usize) -> Vec<u8> {
        let mut dest = vec![0u8; dict.len() + len];
        dest[..dict.len()].copy_from_slice(dict);
        let mut input = ByteArrayDataInput::new(compressed.to_vec());
        let end = decompress(&mut input, len, &mut dest, dict.len()).unwrap();
        assert_eq!(end, dict.len() + len);
        dest[dict.len()..].to_vec()
    }

    #[test]
    fn roundtrips_short_input_without_matches() {
        // Shorter than LAST_LITERALS + MIN_MATCH, so it is all literals.
        let bytes = b"hello";
        let compressed = compress_bytes(bytes, 0);
        assert_eq!(compressed[0], 0x50); // literal length 5 in the high nibble
        assert_eq!(decompress_bytes(&compressed, &[], bytes.len()), bytes);
    }

    #[test]
    fn roundtrips_repetitive_input() {
        let bytes = b"the quick brown fox the quick brown fox the quick brown fox";
        let compressed = compress_bytes(bytes, 0);
        assert!(compressed.len() < bytes.len());
        assert_eq!(decompress_bytes(&compressed, &[], bytes.len()), bytes);
    }

    #[test]
    fn roundtrips_with_a_dictionary() {
        let dict = b"the quick brown ";
        let mut bytes = dict.to_vec();
        bytes.extend_from_slice(b"the quick brown fox");
        let compressed = compress_bytes(&bytes, dict.len());
        assert_eq!(
            decompress_bytes(&compressed, dict, bytes.len() - dict.len()),
            &bytes[dict.len()..]
        );
    }

    #[test]
    fn roundtrips_long_runs() {
        for len in [0usize, 1, 4, 12, 100, 1000, 70_000] {
            let bytes: Vec<u8> = (0..len).map(|i| (i % 7) as u8).collect();
            let compressed = compress_bytes(&bytes, 0);
            assert_eq!(decompress_bytes(&compressed, &[], len), bytes, "len {len}");
        }
    }

    #[test]
    fn roundtrips_highly_compressible_input() {
        let bytes = vec![0u8; 100_000];
        let compressed = compress_bytes(&bytes, 0);
        assert!(compressed.len() < bytes.len() / 50);
        assert_eq!(decompress_bytes(&compressed, &[], bytes.len()), bytes);
    }
}
