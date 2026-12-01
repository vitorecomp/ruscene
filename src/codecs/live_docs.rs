//! The live docs file format, Lucene's `Lucene90LiveDocsFormat`.
//!
//! A segment's deletions are stored as one bit per document. Following Lucene,
//! **bit `1` means live and bit `0` means deleted**, the opposite of the
//! "deleted docs" bitset used in memory. The file is optional and only exists
//! when a segment has deletions.
//!
//! ```text
//! .liv --> IndexHeader, Bits, Footer
//! Bits --> writeLong   x  bits2words(maxDoc)
//! ```
//!
//! This matches Lucene's bytes exactly: the `writeIndexHeader` carries the
//! codec name `Lucene90LiveDocs`, version `0`, the segment id and the deletion
//! generation in base 36, and the body is the `FixedBitSet` of live documents
//! written as little-endian `i64` words. The reader recovers `maxDoc` from the
//! segment metadata rather than storing it, exactly as Lucene does.

use crate::error::Result;
use crate::store::{DataInput, DataOutput};
use crate::util::bitset::FixedBitSet;

/// Codec name written into a live docs file header (`Lucene90LiveDocs`).
pub const LIVE_DOCS_CODEC: &str = "Lucene90LiveDocs";

/// On-disk version of the live docs layout (`VERSION_CURRENT`).
pub const LIVE_DOCS_VERSION: i32 = 0;

/// Writes the live docs payload (framing excluded).
///
/// `live` has one entry per document; `true` marks a live document. The payload
/// is `FixedBitSet::bits2words(live.len())` little-endian `i64` words with bit
/// `i` set when `live[i]` is `true`.
pub fn write(out: &mut dyn DataOutput, live: &[bool]) -> Result<()> {
    let mut words = vec![0u64; FixedBitSet::bits2words(live.len())];
    for (index, &alive) in live.iter().enumerate() {
        if alive {
            words[index / 64] |= 1u64 << (index % 64);
        }
    }
    for word in words {
        out.write_long(word as i64)?;
    }
    Ok(())
}

/// Reads a live docs payload written by [`write()`].
///
/// `max_doc` is the number of documents the bit set addresses; it comes from
/// the segment metadata, exactly as in Lucene.
pub fn read(input: &mut dyn DataInput, max_doc: usize) -> Result<Vec<bool>> {
    let mut words = vec![0u64; FixedBitSet::bits2words(max_doc)];
    for word in &mut words {
        *word = input.read_long()? as u64;
    }
    let mut live = vec![false; max_doc];
    for (index, slot) in live.iter_mut().enumerate() {
        *slot = words[index / 64] & (1u64 << (index % 64)) != 0;
    }
    Ok(live)
}

#[cfg(test)]
mod tests {
    use crate::codecs::codec_util::{
        CODEC_MAGIC, FOOTER_LENGTH, FOOTER_MAGIC, check_index_header, write_footer,
        write_index_header,
    };
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput, DataOutput, IndexOutput};
    use crate::util::crc32;
    use crate::util::string_helper::long_to_base36;

    use super::*;

    /// An [`IndexOutput`] that appends to a `Vec` and keeps a running CRC32,
    /// mirroring Lucene's `ChecksumIndexOutput`.
    #[derive(Default)]
    struct VecOutput {
        bytes: Vec<u8>,
        hasher: crc32::Hasher,
    }

    impl DataOutput for VecOutput {
        fn write_byte(&mut self, byte: u8) -> Result<()> {
            self.bytes.push(byte);
            self.hasher.update(&[byte]);
            Ok(())
        }

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
            self.bytes.extend_from_slice(bytes);
            self.hasher.update(bytes);
            Ok(())
        }
    }

    impl IndexOutput for VecOutput {
        fn file_pointer(&self) -> u64 {
            self.bytes.len() as u64
        }

        fn name(&self) -> &str {
            "live"
        }

        fn checksum(&self) -> u64 {
            self.hasher.clone().finalize() as u64
        }
    }

    #[test]
    fn payload_roundtrip_preserves_bits() {
        for count in 0..200usize {
            let live: Vec<bool> = (0..count).map(|index| index % 3 != 0).collect();
            let mut out = ByteArrayDataOutput::new();
            write(&mut out, &live).unwrap();
            // One little-endian i64 per 64 documents.
            assert_eq!(out.len(), FixedBitSet::bits2words(count) * 8);

            let mut input = ByteArrayDataInput::new(out.into_bytes());
            assert_eq!(read(&mut input, count).unwrap(), live);
        }
    }

    #[test]
    fn payload_is_little_endian_words_with_live_equals_one() {
        // Documents {0, 3} live out of 5 => word 0 == 1 | (1 << 3) == 9.
        let live = [true, false, false, true, false];
        let mut out = ByteArrayDataOutput::new();
        write(&mut out, &live).unwrap();
        assert_eq!(out.into_bytes(), 9i64.to_le_bytes());
    }

    /// Byte-for-byte proof against Lucene's documented framing: the exact
    /// `IndexHeader` (magic, codec name, version, id, base-36 generation
    /// suffix), the live-docs words and the `Footer` (magic, algorithm id,
    /// big-endian CRC32) must come out in that order.
    #[test]
    fn framed_file_is_byte_for_byte_lucene() {
        let id = [0xABu8; 16];
        let generation = 36; // base 36 => "10"
        let live = [true, false, false, true, false];

        let mut out = VecOutput::default();
        write_index_header(
            &mut out,
            LIVE_DOCS_CODEC,
            LIVE_DOCS_VERSION,
            &id,
            &long_to_base36(generation),
        )
        .unwrap();
        write(&mut out, &live).unwrap();
        write_footer(&mut out).unwrap();

        // Expected bytes, assembled from the documented layout.
        let mut expected = Vec::new();
        expected.extend_from_slice(&CODEC_MAGIC.to_be_bytes()); // 0x3fd76c17
        expected.push(LIVE_DOCS_CODEC.len() as u8); // vint length of the codec name
        expected.extend_from_slice(LIVE_DOCS_CODEC.as_bytes());
        expected.extend_from_slice(&LIVE_DOCS_VERSION.to_be_bytes());
        expected.extend_from_slice(&id);
        expected.push(2); // suffix length ("10")
        expected.extend_from_slice(b"10");
        expected.extend_from_slice(&9i64.to_le_bytes()); // live docs word
        expected.extend_from_slice(&FOOTER_MAGIC.to_be_bytes());
        expected.extend_from_slice(&0i32.to_be_bytes()); // algorithm id
        let checksum = crc32::crc32(&expected) as u64;
        expected.extend_from_slice(&checksum.to_be_bytes());

        assert_eq!(out.bytes, expected);
        assert_eq!(
            out.bytes.len() as u64,
            crate::codecs::codec_util::index_header_length(LIVE_DOCS_CODEC, "10")
                + 8
                + FOOTER_LENGTH
        );
    }

    /// The framed file reads back through ruscene's own reader helpers.
    #[test]
    fn framed_file_reads_back() {
        let id = [0x01u8; 16];
        let generation = 7;
        let live = vec![false, true, true, true, false, true, false];

        let mut out = VecOutput::default();
        write_index_header(
            &mut out,
            LIVE_DOCS_CODEC,
            LIVE_DOCS_VERSION,
            &id,
            &long_to_base36(generation),
        )
        .unwrap();
        write(&mut out, &live).unwrap();
        write_footer(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.bytes);
        let version = check_index_header(
            &mut input,
            LIVE_DOCS_CODEC,
            LIVE_DOCS_VERSION,
            LIVE_DOCS_VERSION,
            &id,
            &long_to_base36(generation),
        )
        .unwrap();
        assert_eq!(version, LIVE_DOCS_VERSION);
        assert_eq!(read(&mut input, live.len()).unwrap(), live);
    }

    #[test]
    fn read_rejects_a_truncated_payload() {
        let mut input = ByteArrayDataInput::new(Vec::new());
        assert!(read(&mut input, 64).is_err());
    }
}
