//! A byte-array compression for mostly-ASCII data, a port of Lucene's
//! `org.apache.lucene.util.compress.LowercaseAsciiCompression`.
//!
//! The scheme is efficient for arrays whose bytes mostly fall in `[0x1F,0x3F)`
//! or `[0x5F,0x7F)`, which includes digits, lowercase letters, `.`, `-` and
//! `_`. Four such bytes are packed into three (6 bits each) and the rare
//! out-of-range bytes are stored as "exceptions". [`compress`] returns `false`
//! when the input does not fit the profile or would not shrink, leaving the
//! caller free to store it uncompressed; [`decompress`] is driven by the
//! original (uncompressed) length.

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

/// Whether `b` is in one of the two compressible ranges (`isCompressible`).
fn is_compressible(b: u8) -> bool {
    let high3_bits = ((b as u32) + 1) & !0x1F;
    high3_bits == 0x20 || high3_bits == 0x60
}

/// Compresses `input` into `out`, returning whether it was compressed.
///
/// Returns `Ok(false)` for inputs shorter than 8 bytes, with too many
/// exceptions, or that are not in the compressible ranges; nothing is written in
/// that case. Otherwise the bytes written are guaranteed to be fewer than
/// `input.len()`.
pub fn compress(input: &[u8], out: &mut dyn DataOutput) -> Result<bool> {
    let len = input.len();
    if len < 8 {
        return Ok(false);
    }

    // 1. Count exceptions and give up if there are too many of them.
    let max_exceptions = len >> 5;
    let mut previous_exception_index = 0usize;
    let mut num_exceptions = 0usize;
    for (i, &b) in input.iter().enumerate() {
        if !is_compressible(b) {
            while i - previous_exception_index > 0xFF {
                num_exceptions += 1;
                previous_exception_index += 0xFF;
            }
            num_exceptions += 1;
            if num_exceptions > max_exceptions {
                return Ok(false);
            }
            previous_exception_index = i;
        }
    }

    // 2. Move every byte into the [0, 0x40) range (6 bits).
    let compressed_len = len - (len >> 2);
    let mut tmp = vec![0u8; len];
    for i in 0..len {
        let b = (input[i] as u32) + 1;
        tmp[i] = ((b & 0x1F) | ((b & 0x40) >> 1)) as u8;
    }

    // 3. Pack the bytes so that four ASCII characters fit in three bytes.
    let mut o = 0usize;
    for i in compressed_len..len {
        tmp[o] |= (tmp[i] & 0x30) << 2; // bits 4-5
        o += 1;
    }
    for i in compressed_len..len {
        tmp[o] |= (tmp[i] & 0x0C) << 4; // bits 2-3
        o += 1;
    }
    for i in compressed_len..len {
        tmp[o] |= (tmp[i] & 0x03) << 6; // bits 0-1
        o += 1;
    }

    out.write_bytes(&tmp[..compressed_len])?;

    // 4. Record the exceptions.
    out.write_vint(num_exceptions as i32)?;
    if num_exceptions > 0 {
        let mut previous_exception_index = 0usize;
        let mut num_exceptions2 = 0usize;
        for i in 0..len {
            let b = input[i];
            if !is_compressible(b) {
                while i - previous_exception_index > 0xFF {
                    // Deltas are bytes, so artificial exceptions bridge gaps
                    // wider than the maximum unsigned byte value.
                    out.write_byte(0xFF)?;
                    previous_exception_index += 0xFF;
                    out.write_byte(input[previous_exception_index])?;
                    num_exceptions2 += 1;
                }
                out.write_byte((i - previous_exception_index) as u8)?;
                previous_exception_index = i;
                out.write_byte(b)?;
                num_exceptions2 += 1;
            }
        }
        if num_exceptions != num_exceptions2 {
            return Err(Error::corrupt(format!(
                "lowercase ascii: {num_exceptions} exceptions <> {num_exceptions2} written"
            )));
        }
    }

    Ok(true)
}

/// Decompresses data produced by [`compress`] into `out`.
///
/// `out.len()` must be the original (uncompressed) length, not the compressed
/// one.
pub fn decompress(input: &mut dyn DataInput, out: &mut [u8]) -> Result<()> {
    let len = out.len();
    let saved = len >> 2;
    let compressed_len = len - saved;

    // 1. Copy the packed bytes.
    input.read_bytes(&mut out[..compressed_len])?;

    // 2. Restore the leading 2 bits of each packed byte into whole bytes.
    for i in 0..saved {
        out[compressed_len + i] = ((out[i] & 0xC0) >> 2)
            | ((out[saved + i] & 0xC0) >> 4)
            | ((out[(saved << 1) + i] & 0xC0) >> 6);
    }

    // 3. Move back to the original range.
    for b in out.iter_mut() {
        *b = ((*b & 0x1F) | 0x20 | ((*b & 0x20) << 1)) - 1;
    }

    // 4. Restore the exceptions.
    let num_exceptions = input.read_vint()? as usize;
    let mut i = 0usize;
    for _ in 0..num_exceptions {
        i += input.read_byte()? as usize;
        out[i] = input.read_byte()?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    fn round_trip(bytes: &[u8]) -> Option<Vec<u8>> {
        let mut out = ByteArrayDataOutput::new();
        if !compress(bytes, &mut out).unwrap() {
            return None;
        }
        let compressed = out.into_bytes();
        assert!(compressed.len() < bytes.len(), "did not shrink");
        let mut dest = vec![0u8; bytes.len()];
        let mut input = ByteArrayDataInput::new(compressed);
        decompress(&mut input, &mut dest).unwrap();
        Some(dest)
    }

    #[test]
    fn roundtrips_lowercase_and_digits() {
        let bytes: Vec<u8> = (0..256)
            .map(|i| b"abcxyz0123456789_."[(i % 18) as usize])
            .collect();
        assert_eq!(round_trip(&bytes).unwrap(), bytes);
    }

    #[test]
    fn roundtrips_with_exceptions() {
        // Mostly lowercase with a few out-of-range bytes mixed in.
        let mut bytes: Vec<u8> = (0..400).map(|i| b'a' + (i % 26) as u8).collect();
        bytes[3] = 0x00;
        bytes[100] = 0xFF;
        bytes[399] = b'!';
        assert_eq!(round_trip(&bytes).unwrap(), bytes);
    }

    #[test]
    fn refuses_short_and_uncompressible_input() {
        let mut out = ByteArrayDataOutput::new();
        assert!(!compress(b"short", &mut out).unwrap());
        let upper: Vec<u8> = vec![0x10; 256];
        let mut out = ByteArrayDataOutput::new();
        assert!(!compress(&upper, &mut out).unwrap());
    }
}
