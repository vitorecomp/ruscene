//! Codec header and footer framing, Lucene's `CodecUtil`.
//!
//! Every Lucene codec file is wrapped in a versioned header and a CRC32 footer
//! so a reader can tell which codec wrote it and detect truncation or
//! corruption. This module mirrors `org.apache.lucene.codecs.CodecUtil`.
//!
//! ```text
//! Header       --> Magic, CodecName, Version
//! IndexHeader  --> Header, ObjectID, ObjectSuffix
//! ObjectID     --> uint8[16]
//! ObjectSuffix --> SuffixLength, SuffixBytes
//! Footer       --> Magic, AlgorithmID, Checksum
//! ```
//!
//! Fixed width integers here are big-endian, matching Lucene's explicit
//! `CodecUtil.writeBEInt`/`writeBELong`; the rest of Lucene's primitive IO is
//! little-endian, so this module uses [`DataOutput::write_be_int`] and
//! [`DataOutput::write_be_long`] (and their read counterparts) rather than the
//! little-endian [`DataOutput::write_int`]/[`DataOutput::write_long`].

use crate::error::{Error, Result};
use crate::store::{ChecksumIndexInput, DataInput, DataOutput, IndexInput, IndexOutput};
use crate::util::constants::ID_LENGTH;

/// Identifies the start of a codec header (`CodecUtil.CODEC_MAGIC`).
pub const CODEC_MAGIC: i32 = 0x3fd7_6c17;

/// Identifies the start of a codec footer (`CodecUtil.FOOTER_MAGIC`).
pub const FOOTER_MAGIC: i32 = !CODEC_MAGIC;

/// Length in bytes of a codec footer (`CodecUtil.footerLength()`).
pub const FOOTER_LENGTH: u64 = 16;

/// Maximum length of a codec name, in ASCII characters.
const MAX_CODEC_NAME_LENGTH: usize = 128;

/// Maximum length of an index header suffix, in ASCII characters.
const MAX_SUFFIX_LENGTH: usize = 256;

/// Writes a codec header.
///
/// `codec` must be simple ASCII and shorter than 128 characters.
pub fn write_header(out: &mut dyn DataOutput, codec: &str, version: i32) -> Result<()> {
    validate_simple_ascii(codec, MAX_CODEC_NAME_LENGTH, "codec")?;
    out.write_be_int(CODEC_MAGIC)?;
    out.write_string(codec)?;
    out.write_be_int(version)
}

/// Writes a codec header for an index file, adding the object id and suffix.
///
/// `id` must be exactly [`ID_LENGTH`] bytes; `suffix` must be simple ASCII and
/// shorter than 256 characters.
pub fn write_index_header(
    out: &mut dyn DataOutput,
    codec: &str,
    version: i32,
    id: &[u8],
    suffix: &str,
) -> Result<()> {
    if id.len() != ID_LENGTH {
        return Err(Error::illegal_argument(format!(
            "invalid id: expected {ID_LENGTH} bytes, got {}",
            id.len()
        )));
    }
    write_header(out, codec, version)?;
    out.write_bytes(id)?;
    validate_simple_ascii(suffix, MAX_SUFFIX_LENGTH, "suffix")?;
    out.write_byte(suffix.len() as u8)?;
    out.write_bytes(suffix.as_bytes())
}

/// The number of bytes written by [`write_header`] for `codec`.
pub fn header_length(codec: &str) -> u64 {
    9 + codec.len() as u64
}

/// The number of bytes written by [`write_index_header`].
pub fn index_header_length(codec: &str, suffix: &str) -> u64 {
    header_length(codec) + ID_LENGTH as u64 + 1 + suffix.len() as u64
}

/// Reads and validates a header written by [`write_header`].
///
/// Returns the version stored in the header. The version must lie within
/// `min_version..=max_version`.
pub fn check_header(
    input: &mut dyn DataInput,
    codec: &str,
    min_version: i32,
    max_version: i32,
) -> Result<i32> {
    let actual = input.read_be_int()?;
    if actual != CODEC_MAGIC {
        return Err(Error::corrupt(format!(
            "codec header mismatch: actual header={actual} vs expected header={CODEC_MAGIC}"
        )));
    }
    check_header_no_magic(input, codec, min_version, max_version)
}

/// Like [`check_header`], but assumes the magic int has already been read and
/// validated by the caller.
pub fn check_header_no_magic(
    input: &mut dyn DataInput,
    codec: &str,
    min_version: i32,
    max_version: i32,
) -> Result<i32> {
    let actual_codec = input.read_string()?;
    if actual_codec != codec {
        return Err(Error::corrupt(format!(
            "codec mismatch: actual codec={actual_codec} vs expected codec={codec}"
        )));
    }

    let actual_version = input.read_be_int()?;
    if actual_version < min_version {
        return Err(Error::corrupt(format!(
            "index format too old: actual version={actual_version} (needs {min_version}..={max_version})"
        )));
    }
    if actual_version > max_version {
        return Err(Error::corrupt(format!(
            "index format too new: actual version={actual_version} (needs {min_version}..={max_version})"
        )));
    }
    Ok(actual_version)
}

/// Reads and validates an index header written by [`write_index_header`],
/// including its object id and suffix.
pub fn check_index_header(
    input: &mut dyn DataInput,
    codec: &str,
    min_version: i32,
    max_version: i32,
    expected_id: &[u8],
    expected_suffix: &str,
) -> Result<i32> {
    let version = check_header(input, codec, min_version, max_version)?;
    check_index_header_id(input, expected_id)?;
    check_index_header_suffix(input, expected_suffix)?;
    Ok(version)
}

/// Reads and verifies the object id of an index header.
pub fn check_index_header_id(input: &mut dyn DataInput, expected_id: &[u8]) -> Result<Vec<u8>> {
    let mut id = vec![0u8; ID_LENGTH];
    input.read_bytes(&mut id)?;
    if id != expected_id {
        return Err(Error::corrupt(format!(
            "file mismatch, expected id={} got={}",
            id_to_string(expected_id),
            id_to_string(&id)
        )));
    }
    Ok(id)
}

/// Reads and verifies the suffix of an index header.
pub fn check_index_header_suffix(
    input: &mut dyn DataInput,
    expected_suffix: &str,
) -> Result<String> {
    let suffix_length = input.read_byte()? as usize;
    let mut bytes = vec![0u8; suffix_length];
    input.read_bytes(&mut bytes)?;
    let suffix = String::from_utf8(bytes)
        .map_err(|e| Error::corrupt(format!("invalid UTF-8 suffix: {e}")))?;
    if suffix != expected_suffix {
        return Err(Error::corrupt(format!(
            "file mismatch, expected suffix={expected_suffix} got={suffix}"
        )));
    }
    Ok(suffix)
}

/// Formats an object id the way `StringHelper.idToString` does.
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

/// Writes a codec footer (`FOOTER_MAGIC`, algorithm `0`, then the CRC32).
pub fn write_footer(out: &mut dyn IndexOutput) -> Result<()> {
    out.write_be_int(FOOTER_MAGIC)?;
    out.write_be_int(0)?;
    write_crc(out)
}

/// The number of bytes written by [`write_footer`].
pub const fn footer_length() -> u64 {
    FOOTER_LENGTH
}

/// Writes the running CRC32 of `out` as a big-endian `u64`.
pub fn write_crc(out: &mut dyn IndexOutput) -> Result<()> {
    let value = out.checksum();
    if (value & 0xFFFF_FFFF_0000_0000) != 0 {
        return Err(Error::Other(format!("illegal CRC-32 checksum: {value}")));
    }
    out.write_be_long(value as i64)
}

/// Reads a CRC32 written by [`write_crc`].
pub fn read_crc(input: &mut dyn IndexInput) -> Result<u64> {
    let value = input.read_be_long()? as u64;
    if (value & 0xFFFF_FFFF_0000_0000) != 0 {
        return Err(Error::corrupt(format!("illegal CRC-32 checksum: {value}")));
    }
    Ok(value)
}

/// Validates the footer of a checksummed stream and returns its checksum.
///
/// `input` must be positioned exactly at the start of the footer.
pub fn check_footer(input: &mut ChecksumIndexInput) -> Result<u64> {
    validate_footer(&mut *input)?;
    let actual = input.checksum() as u64;
    let expected = read_crc(&mut *input)?;
    if expected != actual {
        return Err(Error::ChecksumMismatch {
            expected: expected as u32,
            actual: actual as u32,
        });
    }
    Ok(actual)
}

/// Returns the checksum stored in a file's footer without recomputing it.
///
/// `input` may be positioned anywhere; it is moved to the footer.
pub fn retrieve_checksum(input: &mut dyn IndexInput) -> Result<u64> {
    if input.length() < FOOTER_LENGTH {
        return Err(Error::corrupt(format!(
            "misplaced codec footer (file truncated?): length={} but footerLength={FOOTER_LENGTH}",
            input.length()
        )));
    }
    input.seek(input.length() - FOOTER_LENGTH)?;
    validate_footer(input)?;
    read_crc(input)
}

/// Like [`retrieve_checksum`], but first asserts the file has exactly
/// `expected_length` bytes.
pub fn retrieve_checksum_with_length(
    input: &mut dyn IndexInput,
    expected_length: u64,
) -> Result<u64> {
    if expected_length < FOOTER_LENGTH {
        return Err(Error::illegal_argument(
            "expectedLength cannot be less than the footer length",
        ));
    }
    if input.length() < expected_length {
        return Err(Error::corrupt(format!(
            "truncated file: length={} but expectedLength={expected_length}",
            input.length()
        )));
    }
    if input.length() > expected_length {
        return Err(Error::corrupt(format!(
            "file too long: length={} but expectedLength={expected_length}",
            input.length()
        )));
    }
    retrieve_checksum(input)
}

/// Reads the whole footer, after validating it, and returns its bytes.
pub fn read_footer(input: &mut dyn IndexInput) -> Result<Vec<u8>> {
    if input.length() < FOOTER_LENGTH {
        return Err(Error::corrupt(format!(
            "misplaced codec footer (file truncated?): length={} but footerLength={FOOTER_LENGTH}",
            input.length()
        )));
    }
    input.seek(input.length() - FOOTER_LENGTH)?;
    validate_footer(input)?;
    input.seek(input.length() - FOOTER_LENGTH)?;
    let mut bytes = vec![0u8; FOOTER_LENGTH as usize];
    input.read_bytes(&mut bytes)?;
    Ok(bytes)
}

/// Reads the whole index header, after validating its magic, and returns its
/// bytes.
pub fn read_index_header(input: &mut dyn IndexInput) -> Result<Vec<u8>> {
    input.seek(0)?;
    let actual = input.read_be_int()?;
    if actual != CODEC_MAGIC {
        return Err(Error::corrupt(format!(
            "codec header mismatch: actual header={actual} vs expected header={CODEC_MAGIC}"
        )));
    }
    let codec = input.read_string()?;
    input.read_be_int()?;
    input.seek(input.file_pointer() + ID_LENGTH as u64)?;
    let suffix_length = input.read_byte()? as u64;
    let length = header_length(&codec) + ID_LENGTH as u64 + 1 + suffix_length;
    input.seek(0)?;
    let mut bytes = vec![0u8; length as usize];
    input.read_bytes(&mut bytes)?;
    Ok(bytes)
}

/// Recomputes the checksum of an entire file from a clone of `input`.
///
/// This is deliberately slow; use [`retrieve_checksum`] when only the stored
/// value is needed.
pub fn checksum_entire_file(input: &dyn IndexInput) -> Result<u64> {
    let mut clone = input.clone_box();
    clone.seek(0)?;
    let len = clone.length();
    if len < FOOTER_LENGTH {
        return Err(Error::corrupt(format!(
            "misplaced codec footer (file truncated?): length={len} but footerLength={FOOTER_LENGTH}"
        )));
    }
    let mut checksum = ChecksumIndexInput::new(clone);
    checksum.seek(len - FOOTER_LENGTH)?;
    check_footer(&mut checksum)
}

/// Reads and validates a footer's magic and algorithm id. On return `input` is
/// positioned just past the algorithm id, ready for the CRC to be read.
fn validate_footer(input: &mut dyn IndexInput) -> Result<()> {
    let remaining = input.length() - input.file_pointer();
    if remaining < FOOTER_LENGTH {
        return Err(Error::corrupt(format!(
            "misplaced codec footer (file truncated?): remaining={remaining}, expected={FOOTER_LENGTH}, fp={}",
            input.file_pointer()
        )));
    }
    if remaining > FOOTER_LENGTH {
        return Err(Error::corrupt(format!(
            "misplaced codec footer (file extended?): remaining={remaining}, expected={FOOTER_LENGTH}, fp={}",
            input.file_pointer()
        )));
    }

    let magic = input.read_be_int()?;
    if magic != FOOTER_MAGIC {
        return Err(Error::corrupt(format!(
            "codec footer mismatch (file truncated?): actual footer={magic} vs expected footer={FOOTER_MAGIC}"
        )));
    }

    let algorithm_id = input.read_be_int()?;
    if algorithm_id != 0 {
        return Err(Error::corrupt(format!(
            "codec footer mismatch: unknown algorithmID: {algorithm_id}"
        )));
    }
    Ok(())
}

/// Rejects strings that are not simple ASCII or that exceed `max_length`.
fn validate_simple_ascii(value: &str, max_length: usize, what: &str) -> Result<()> {
    if !value.is_ascii() || value.len() >= max_length {
        return Err(Error::illegal_argument(format!(
            "{what} must be simple ASCII, less than {max_length} characters in length [got {value}]"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};
    use crate::util::crc32;

    use super::*;

    /// An [`IndexOutput`] that appends to a `Vec` and keeps a running CRC32.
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
            "vec"
        }

        fn checksum(&self) -> u64 {
            self.hasher.clone().finalize() as u64
        }
    }

    fn into_checksum_input(bytes: Vec<u8>) -> ChecksumIndexInput {
        ChecksumIndexInput::new(Box::new(ByteArrayDataInput::new(bytes)))
    }

    #[test]
    fn header_lengths_are_exact() {
        let out = ByteArrayDataOutput::new();
        let before = out.len();
        let mut out = out;
        write_header(&mut out, "Lucene90", 1).unwrap();
        assert_eq!(out.len() - before, header_length("Lucene90") as usize);
    }

    #[test]
    fn index_header_roundtrip() {
        let id = [7u8; ID_LENGTH];
        let mut out = ByteArrayDataOutput::new();
        write_index_header(&mut out, "Lucene10", 3, &id, "seg1").unwrap();
        assert_eq!(out.len() as u64, index_header_length("Lucene10", "seg1"));

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let version = check_index_header(&mut input, "Lucene10", 1, 5, &id, "seg1").unwrap();
        assert_eq!(version, 3);
    }

    #[test]
    fn header_roundtrip_and_version_bounds() {
        let mut out = ByteArrayDataOutput::new();
        write_header(&mut out, "TestCodec", 2).unwrap();

        let bytes = out.into_bytes();
        assert_eq!(
            check_header(
                &mut ByteArrayDataInput::new(bytes.clone()),
                "TestCodec",
                1,
                2
            )
            .unwrap(),
            2
        );
        // Too new.
        assert!(matches!(
            check_header(
                &mut ByteArrayDataInput::new(bytes.clone()),
                "TestCodec",
                1,
                1
            ),
            Err(Error::Corrupt(_))
        ));
        // Too old.
        assert!(matches!(
            check_header(&mut ByteArrayDataInput::new(bytes), "TestCodec", 3, 3),
            Err(Error::Corrupt(_))
        ));
    }

    #[test]
    fn wrong_magic_is_corrupt() {
        let mut out = ByteArrayDataOutput::new();
        out.write_be_int(0x1234_5678).unwrap();
        assert!(matches!(
            check_header(
                &mut ByteArrayDataInput::new(out.into_bytes()),
                "TestCodec",
                1,
                1
            ),
            Err(Error::Corrupt(_))
        ));
    }

    #[test]
    fn footer_roundtrip_verifies() {
        let mut out = VecOutput::default();
        out.write_string("payload").unwrap();
        out.write_int(42).unwrap();
        write_footer(&mut out).unwrap();

        let total = out.bytes.len() as u64;
        // The stored CRC covers the body plus the footer magic and algorithm id,
        // i.e. every byte except the 8-byte checksum itself.
        let checksum = crc32::crc32(&out.bytes[..out.bytes.len() - 8]) as u64;
        let bytes = out.bytes;

        let mut input = into_checksum_input(bytes.clone());
        assert_eq!(input.read_string().unwrap(), "payload");
        assert_eq!(input.read_int().unwrap(), 42);
        assert_eq!(check_footer(&mut input).unwrap(), checksum);

        // retrieve_checksum agrees.
        assert_eq!(
            retrieve_checksum(&mut ByteArrayDataInput::new(bytes.clone())).unwrap(),
            checksum
        );
        assert_eq!(
            retrieve_checksum_with_length(&mut ByteArrayDataInput::new(bytes.clone()), total)
                .unwrap(),
            checksum
        );
        assert_eq!(
            checksum_entire_file(&ByteArrayDataInput::new(bytes)).unwrap(),
            checksum
        );
    }

    #[test]
    fn corrupted_body_fails_checksum() {
        let mut out = VecOutput::default();
        out.write_int(42).unwrap();
        write_footer(&mut out).unwrap();

        let mut bytes = out.bytes;
        let total = bytes.len() as u64;
        bytes[0] ^= 0xFF;
        let mut input = into_checksum_input(bytes);
        // Forward seeking reads through the (corrupted) body into the digest.
        input.seek(total - FOOTER_LENGTH).unwrap();
        assert!(matches!(
            check_footer(&mut input),
            Err(Error::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn bad_id_and_suffix_are_reported() {
        let id = [1u8; ID_LENGTH];
        let mut out = ByteArrayDataOutput::new();
        write_index_header(&mut out, "C", 1, &id, "seg").unwrap();

        let bytes = out.into_bytes();
        assert!(matches!(
            check_index_header(
                &mut ByteArrayDataInput::new(bytes.clone()),
                "C",
                1,
                1,
                &[2u8; ID_LENGTH],
                "seg"
            ),
            Err(Error::Corrupt(_))
        ));
        assert!(matches!(
            check_index_header(&mut ByteArrayDataInput::new(bytes), "C", 1, 1, &id, "other"),
            Err(Error::Corrupt(_))
        ));
    }

    #[test]
    fn non_ascii_codec_is_rejected() {
        let mut out = ByteArrayDataOutput::new();
        assert!(matches!(
            write_header(&mut out, "côdec", 1),
            Err(Error::IllegalArgument(_))
        ));
    }

    #[test]
    fn id_to_string_is_uppercase_hex() {
        assert_eq!(id_to_string(&[0x00, 0xAB, 0xFF]), "0x00ABFF");
    }
}
