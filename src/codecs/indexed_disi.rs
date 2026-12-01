//! The disk-based doc-id iterator encoding, Lucene's `IndexedDISI`.
//!
//! Sparse per-document data (norms are the first user) stores "which documents
//! have a value" as a compact block structure instead of a plain bit set.
//! Documents are grouped into blocks of [`BLOCK_SIZE`] (`65536`) and each
//! non-empty block picks the cheapest of three encodings based on its density:
//!
//! ```text
//! BLOCK --> BlockHeader, (SPARSE | DENSE | ALL)*
//! BlockHeader --> BlockNumber (Int16), (NumValues - 1) (Int16)
//! SPARSE --> DocInBlock (Int16) * NumValues            (NumValues <= 4095)
//! DENSE  --> Rank (byte[]), Bitmap (Int64 * 1024)      (4096 <= NumValues < 65536)
//! ALL    --> <nothing>                                 (NumValues == 65536)
//! ```
//!
//! A final `SPARSE` block with block number `32767` and the single value
//! `65535` encodes `NO_MORE_DOCS`. Optionally a jump table of
//! `NumBlocks * (Int32, Int32)` index/offset pairs is appended so a reader can
//! skip whole blocks; it is omitted when it would only cover a single real
//! block. The layout mirrors `IndexedDISI.writeBitSet` byte for byte.

use crate::error::{Error, Result};
use crate::store::{DataOutput, IndexOutput};
use crate::util::bitset::FixedBitSet;

/// The number of doc ids a single block represents.
pub const BLOCK_SIZE: i32 = 65536;

/// The number of 64-bit words in a `DENSE` block's bitmap.
const DENSE_BLOCK_LONGS: usize = (BLOCK_SIZE as usize) / 64;

/// The default distance between `DENSE` rank entries, as a power of two.
/// Lucene's `IndexedDISI.DEFAULT_DENSE_RANK_POWER`: one entry every 512 docs.
pub const DEFAULT_DENSE_RANK_POWER: i8 = 9;

/// Blocks with at most this many values use the `SPARSE` encoding
/// (`IndexedDISI.MAX_ARRAY_LENGTH`).
const MAX_ARRAY_LENGTH: i32 = (1 << 12) - 1;

/// The sentinel doc id that ends every doc-id iterator.
const NO_MORE_DOCS: i32 = i32::MAX;

/// Writes `docs` (sorted, ascending, no duplicates) in the block encoding and
/// returns the jump table entry count, `-1` for no entries.
///
/// `docs` normally comes from a `DocIdSetIterator`; ruscene's callers already
/// hold the sorted doc ids, so they are passed as a slice. `dense_rank_power`
/// must be `7..=15` or `-1` to disable ranks, matching Lucene.
pub fn write_bit_set(out: &mut dyn IndexOutput, docs: &[i32], dense_rank_power: i8) -> Result<i16> {
    if !(7..=15).contains(&dense_rank_power) && dense_rank_power != -1 {
        return Err(Error::illegal_argument(format!(
            "acceptable values for denseRankPower are 7-15 or -1, got {dense_rank_power}"
        )));
    }
    if docs.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(Error::illegal_argument(
            "doc ids must be sorted ascending and unique",
        ));
    }

    let origo = out.file_pointer();
    let mut total_cardinality: i32 = 0;
    let mut jumps: Vec<i32> = Vec::new();
    let mut last_block: i32 = 0;
    let mut buffer = FixedBitSet::new(BLOCK_SIZE as usize);

    let mut cursor = 0usize;
    while cursor < docs.len() {
        let block = docs[cursor] >> 16;
        buffer.clear_all();
        while cursor < docs.len() && (docs[cursor] >> 16) == block {
            buffer.set((docs[cursor] & 0xFFFF) as usize);
            cursor += 1;
        }
        let block_cardinality = buffer.count() as i32;
        set_jumps(
            &mut jumps,
            (out.file_pointer() - origo) as i32,
            total_cardinality,
            last_block,
            block + 1,
        );
        last_block = block + 1;
        flush(out, block, &buffer, block_cardinality, dense_rank_power)?;
        total_cardinality += block_cardinality;
    }

    // A final jump entry covers the block just past the last real one.
    set_jumps(
        &mut jumps,
        (out.file_pointer() - origo) as i32,
        total_cardinality,
        last_block,
        last_block + 1,
    );
    // The always-present `NO_MORE_DOCS` sentinel: a `SPARSE` block with the one
    // value 65535, which reconstructs to `i32::MAX`.
    buffer.clear_all();
    buffer.set((NO_MORE_DOCS & 0xFFFF) as usize);
    flush(out, NO_MORE_DOCS >> 16, &buffer, 1, dense_rank_power)?;

    flush_block_jumps(out, &jumps, last_block + 1)
}

/// Writes one block: its header plus the cheapest encoding for `cardinality`.
fn flush(
    out: &mut dyn DataOutput,
    block: i32,
    buffer: &FixedBitSet,
    cardinality: i32,
    dense_rank_power: i8,
) -> Result<()> {
    out.write_short(block as i16)?;
    out.write_short((cardinality - 1) as i16)?;
    if cardinality > MAX_ARRAY_LENGTH {
        if cardinality != BLOCK_SIZE {
            // DENSE: an optional rank array followed by the full bitmap.
            if dense_rank_power != -1 {
                out.write_bytes(&create_rank(buffer, dense_rank_power))?;
            }
            for word in buffer.words() {
                out.write_long(*word as i64)?;
            }
        }
    } else {
        // SPARSE: the low 16 bits of each doc id, ascending.
        let mut cursor = 0usize;
        while let Some(index) = buffer.next_set_bit(cursor) {
            out.write_short(index as i16)?;
            cursor = index + 1;
        }
    }
    Ok(())
}

/// Builds a `DENSE` block's rank array: the count of set bits before every
/// `2^dense_rank_power`-th document, each stored as two big-endian bytes
/// (`IndexedDISI.createRank`).
fn create_rank(buffer: &FixedBitSet, dense_rank_power: i8) -> Vec<u8> {
    let longs_per_rank = 1 << (dense_rank_power - 6);
    let rank_mark = longs_per_rank - 1;
    let rank_index_shift = dense_rank_power - 7;
    let mut rank = vec![0u8; DENSE_BLOCK_LONGS >> rank_index_shift];
    let bits = buffer.words();
    let mut bit_count: i32 = 0;
    for (word, &word_bits) in bits.iter().enumerate() {
        if (word as i32 & rank_mark) == 0 {
            let slot = word >> rank_index_shift;
            rank[slot] = (bit_count >> 8) as u8;
            rank[slot + 1] = (bit_count & 0xFF) as u8;
        }
        bit_count += word_bits.count_ones() as i32;
    }
    rank
}

/// Records the jump table entry for every block in `[start_block, end_block)`.
fn set_jumps(jumps: &mut Vec<i32>, offset: i32, index: i32, start_block: i32, end_block: i32) {
    let needed = (end_block as usize) * 2;
    if jumps.len() < needed {
        jumps.resize(needed, 0);
    }
    for block in start_block..end_block {
        jumps[(block as usize) * 2] = index;
        jumps[(block as usize) * 2 + 1] = offset;
    }
}

/// Writes `block_count` `(index, offset)` pairs and returns the entry count.
///
/// A table covering just one real block plus the sentinel is pure overhead, so
/// it is dropped and `-1`-free `0` is returned (`IndexedDISI.flushBlockJumps`).
fn flush_block_jumps(out: &mut dyn DataOutput, jumps: &[i32], block_count: i32) -> Result<i16> {
    let block_count = if block_count == 2 { 0 } else { block_count };
    for index in 0..block_count {
        out.write_int(jumps[(index as usize) * 2])?;
        out.write_int(jumps[(index as usize) * 2 + 1])?;
    }
    Ok(block_count as i16)
}

/// Decodes all doc ids from a block slice produced by [`write_bit_set`].
///
/// `block_bytes` is the block region only, i.e. the `DocsWithFieldLength` minus
/// the `jump_table_entry_count * 8` jump table bytes. The returned doc ids are
/// ascending and their position is the doc's value index, which is what makes
/// the compact value encoding work.
pub fn decode_docs(block_bytes: &[u8], dense_rank_power: i8) -> Result<Vec<i32>> {
    let mut docs = Vec::new();
    let mut pos = 0usize;
    loop {
        let block = read_u16(block_bytes, pos)? as i32;
        let num_values = read_u16(block_bytes, pos + 2)? as i32 + 1;
        pos += 4;
        let block_base = block << 16;
        if num_values <= MAX_ARRAY_LENGTH {
            for _ in 0..num_values {
                let doc = block_base | read_u16(block_bytes, pos)? as i32;
                pos += 2;
                if doc == NO_MORE_DOCS {
                    return Ok(docs);
                }
                docs.push(doc);
            }
        } else if num_values == BLOCK_SIZE {
            for offset in 0..BLOCK_SIZE {
                let doc = block_base | offset;
                if doc == NO_MORE_DOCS {
                    return Ok(docs);
                }
                docs.push(doc);
            }
        } else {
            if dense_rank_power != -1 {
                pos += DENSE_BLOCK_LONGS >> (dense_rank_power - 7);
            }
            for word_index in 0..DENSE_BLOCK_LONGS {
                let mut word = read_u64(block_bytes, pos)?;
                pos += 8;
                while word != 0 {
                    let bit = word.trailing_zeros() as i32;
                    word &= word - 1;
                    let doc = block_base | ((word_index as i32) << 6) | bit;
                    if doc == NO_MORE_DOCS {
                        return Ok(docs);
                    }
                    docs.push(doc);
                }
            }
        }
    }
}

fn read_u16(bytes: &[u8], pos: usize) -> Result<u16> {
    let slice = bytes
        .get(pos..pos + 2)
        .ok_or_else(|| Error::corrupt("IndexedDISI ran past the end of its slice"))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u64(bytes: &[u8], pos: usize) -> Result<u64> {
    let slice = bytes
        .get(pos..pos + 8)
        .ok_or_else(|| Error::corrupt("IndexedDISI ran past the end of its slice"))?;
    let mut buf = [0u8; 8];
    buf.copy_from_slice(slice);
    Ok(u64::from_le_bytes(buf))
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, DataInput};

    use super::*;

    /// An [`IndexOutput`] over a `Vec` that tracks its file pointer.
    #[derive(Default)]
    struct VecOutput {
        bytes: Vec<u8>,
    }

    impl DataOutput for VecOutput {
        fn write_byte(&mut self, byte: u8) -> Result<()> {
            self.bytes.push(byte);
            Ok(())
        }

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
            self.bytes.extend_from_slice(bytes);
            Ok(())
        }
    }

    impl IndexOutput for VecOutput {
        fn file_pointer(&self) -> u64 {
            self.bytes.len() as u64
        }

        fn name(&self) -> &str {
            "disi"
        }
    }

    fn encode(docs: &[i32]) -> Vec<u8> {
        let mut out = VecOutput::default();
        write_bit_set(&mut out, docs, DEFAULT_DENSE_RANK_POWER).unwrap();
        out.bytes
    }

    #[test]
    fn sparse_block_is_byte_for_byte_lucene() {
        // Two documents in block 0 plus the mandatory NO_MORE_DOCS sentinel.
        // There is no jump table (a single real block never gets one).
        let bytes = encode(&[2, 3]);
        assert_eq!(
            bytes,
            vec![
                0x00, 0x00, // block 0
                0x01, 0x00, // num values - 1 = 1
                0x02, 0x00, // doc 2
                0x03, 0x00, // doc 3
                0xFF, 0x7F, // block 32767 (NO_MORE_DOCS >>> 16)
                0x00, 0x00, // num values - 1 = 0
                0xFF, 0xFF, // doc 65535
            ]
        );
        assert_eq!(
            decode_docs(&bytes, DEFAULT_DENSE_RANK_POWER).unwrap(),
            [2, 3]
        );
    }

    #[test]
    fn round_trips_every_density() {
        // A sparse block, a dense block (5000 docs), a full ALL block and a
        // trailing single-doc block.
        let mut docs: Vec<i32> = vec![0, 5, 65535];
        for doc in 0..5000 {
            docs.push(65536 + doc);
        }
        for doc in 0..65536 {
            docs.push(2 * 65536 + doc);
        }
        docs.push(3 * 65536 + 7);
        let bytes = encode(&docs);
        assert_eq!(decode_docs(&bytes, DEFAULT_DENSE_RANK_POWER).unwrap(), docs);
    }

    #[test]
    fn all_block_writes_only_its_header() {
        // One full block of 65536 docs: header (4 bytes) + the sentinel block
        // (6 bytes), no bitmap.
        let docs: Vec<i32> = (0..65536).collect();
        let bytes = encode(&docs);
        assert_eq!(
            bytes,
            vec![
                0x00, 0x00, // block 0
                0xFF, 0xFF, // num values - 1 = 65535
                0xFF, 0x7F, // sentinel block
                0x00, 0x00, // sentinel num values - 1
                0xFF, 0xFF, // sentinel doc
            ]
        );
    }

    #[test]
    fn dense_block_has_rank_and_bitmap() {
        // 5000 docs in block 0 -> DENSE. The header, 256 rank bytes and a
        // 1024-long bitmap, then the sentinel.
        let docs: Vec<i32> = (0..5000).collect();
        let bytes = encode(&docs);
        assert_eq!(bytes.len(), 4 + 256 + 1024 * 8 + 6);
        // Hand-checked rank entries: the rank array starts at offset 4 (after
        // the block header) and holds the set-bit count before every 512th doc,
        // as two big-endian bytes. Before doc 512 the count is 512 -> (2, 0).
        assert_eq!(&bytes[4 + 2..4 + 4], &[2, 0]);
        // Before doc 2560 the count is 2560 -> 2560 >> 8 = 10, low byte 0.
        assert_eq!(&bytes[4 + 10..4 + 12], &[10, 0]);
        assert_eq!(decode_docs(&bytes, DEFAULT_DENSE_RANK_POWER).unwrap(), docs);
    }

    #[test]
    fn multiple_blocks_write_a_jump_table() {
        // Docs in blocks 0 and 2 (block 1 empty): 4 jump entries are written,
        // so 4 * 8 = 32 trailing bytes.
        let docs = [1, 2 * 65536 + 4];
        let mut out = VecOutput::default();
        let entries = write_bit_set(&mut out, &docs, DEFAULT_DENSE_RANK_POWER).unwrap();
        assert_eq!(entries, 4);
        // The jump table is the trailing `entries * 8` bytes.
        let jump_table = &out.bytes[out.bytes.len() - 32..];
        let mut input = ByteArrayDataInput::new(jump_table.to_vec());
        // (index, offset) pairs: block 0 -> (0, 0); block 1 (empty) and block 2
        // both -> (1, 6); block 3 (past the last real block) -> (2, 12).
        assert_eq!(input.read_int().unwrap(), 0);
        assert_eq!(input.read_int().unwrap(), 0);
        assert_eq!(input.read_int().unwrap(), 1);
        assert_eq!(input.read_int().unwrap(), 6);
        assert_eq!(input.read_int().unwrap(), 1);
        assert_eq!(input.read_int().unwrap(), 6);
        assert_eq!(input.read_int().unwrap(), 2);
        assert_eq!(input.read_int().unwrap(), 12);

        let block_bytes = &out.bytes[..out.bytes.len() - 32];
        assert_eq!(
            decode_docs(block_bytes, DEFAULT_DENSE_RANK_POWER).unwrap(),
            docs
        );
    }

    #[test]
    fn decodes_a_truncated_slice_as_corrupt() {
        let mut input = ByteArrayDataInput::new(vec![0u8]);
        // `read_byte` is not reached; this only asserts the slice helper is used.
        assert!(input.read_byte().unwrap() == 0);
        assert!(decode_docs(&[0x00], DEFAULT_DENSE_RANK_POWER).is_err());
    }
}
