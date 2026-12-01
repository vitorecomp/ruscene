//! Group-varint integer compression, Lucene's `GroupVIntUtil`.
//!
//! Group-varint packs four non-negative `i32`s into one group: a single flag
//! byte records how many bytes each value needs (`1..=4`, stored as `size - 1`
//! in two bits per value), then each value follows as its low `size`
//! little-endian bytes. A tail of fewer than four values is written as ordinary
//! [vints](crate::store::DataOutput::write_vint).
//!
//! It is the counterpart of Lucene's `GroupVIntUtil`, used by the modern
//! postings format to store four doc-id deltas or term frequencies at a time.

use crate::error::Result;
use crate::store::{DataInput, DataOutput};

/// The largest encoding of a single group: one flag byte plus four 4-byte values.
pub const MAX_LENGTH_PER_GROUP: usize = 1 + 4 * 4;

/// The number of little-endian bytes `value` occupies, between `1` and `4`.
///
/// Lucene's `numBytes`; the `| 1` guarantees a value of `0` still reports a
/// length of one rather than zero.
fn num_bytes(value: i32) -> usize {
    4 - (((value | 1) as u32).leading_zeros() >> 3) as usize
}

/// Writes the first `limit` values of `values` as group-varints.
///
/// Mirrors Lucene's `GroupVIntUtil.writeGroupVInts`; `limit` is clamped to
/// `values.len()`, and every value must be non-negative.
pub fn write_group_vints<O: DataOutput + ?Sized>(
    out: &mut O,
    values: &[i32],
    limit: usize,
) -> Result<()> {
    let limit = limit.min(values.len());
    let mut read = 0;
    while limit - read >= 4 {
        let group = &values[read..read + 4];
        let sizes = [
            num_bytes(group[0]) - 1,
            num_bytes(group[1]) - 1,
            num_bytes(group[2]) - 1,
            num_bytes(group[3]) - 1,
        ];
        let flag = ((sizes[0] << 6) | (sizes[1] << 4) | (sizes[2] << 2) | sizes[3]) as u8;
        out.write_byte(flag)?;
        for (value, size) in group.iter().zip(sizes) {
            out.write_bytes(&value.to_le_bytes()[..=size])?;
        }
        read += 4;
    }
    for value in &values[read..limit] {
        out.write_vint(*value)?;
    }
    Ok(())
}

/// Reads one group of four group-varints into `dst`.
pub fn read_group_vint<I: DataInput + ?Sized>(input: &mut I, dst: &mut [i32; 4]) -> Result<()> {
    let flag = input.read_byte()?;
    let sizes = [
        (flag >> 6) as usize,
        ((flag >> 4) & 0x03) as usize,
        ((flag >> 2) & 0x03) as usize,
        (flag & 0x03) as usize,
    ];
    for (slot, size) in dst.iter_mut().zip(sizes) {
        *slot = read_in_group(input, size)?;
    }
    Ok(())
}

/// Reads `limit` group-varints into `dst[..limit]`.
///
/// Mirrors Lucene's `GroupVIntUtil.readGroupVInts`; `limit` is clamped to
/// `dst.len()`.
pub fn read_group_vints<I: DataInput + ?Sized>(
    input: &mut I,
    dst: &mut [i32],
    limit: usize,
) -> Result<()> {
    let limit = limit.min(dst.len());
    let (groups, remainder) = dst[..limit].as_chunks_mut::<4>();
    for group in groups {
        read_group_vint(input, group)?;
    }
    for slot in remainder {
        *slot = input.read_vint()?;
    }
    Ok(())
}

/// Reads one value stored in `size` little-endian bytes.
///
/// This is Lucene's `readIntInGroup`: a one-byte value is unsigned, a two-byte
/// value a little-endian `u16`, and so on, so a group-varint never carries a
/// sign bit.
fn read_in_group<I: DataInput + ?Sized>(input: &mut I, size: usize) -> Result<i32> {
    match size {
        0 => Ok(i32::from(input.read_byte()?)),
        1 => Ok(i32::from(input.read_short()? as u16)),
        2 => {
            let low = i32::from(input.read_short()? as u16);
            Ok(low | (i32::from(input.read_byte()?) << 16))
        }
        _ => input.read_int(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    fn encode(values: &[i32]) -> Vec<u8> {
        let mut out = ByteArrayDataOutput::new();
        write_group_vints(&mut out, values, values.len()).unwrap();
        out.into_bytes()
    }

    fn decode(bytes: Vec<u8>, limit: usize) -> Vec<i32> {
        let mut input = ByteArrayDataInput::new(bytes);
        let mut dst = vec![0i32; limit];
        read_group_vints(&mut input, &mut dst, limit).unwrap();
        dst
    }

    #[test]
    fn four_small_values_share_a_single_flag_byte() {
        // Each value fits in one byte, so every two-bit size is 0.
        assert_eq!(encode(&[0, 1, 2, 3]), vec![0x00, 0x00, 0x01, 0x02, 0x03]);
    }

    #[test]
    fn sizes_are_packed_two_bits_per_value() {
        // 255 -> 1 byte, 256 -> 2, 65535 -> 2, 65536 -> 3: sizes 0, 1, 1, 2,
        // so the flag is 0b00_01_01_10 = 0x16.
        assert_eq!(
            encode(&[255, 256, 65535, 65536]),
            vec![
                0x16, // flag: sizes 0, 1, 1, 2
                0xFF, // 255
                0x00, 0x01, // 256 little-endian
                0xFF, 0xFF, // 65535 little-endian
                0x00, 0x00, 0x01, // 65536 little-endian
            ]
        );
    }

    #[test]
    fn four_byte_values_set_both_flag_bits() {
        // 0x0100_0000 needs the full four bytes (size 3, two high bits set);
        // the other three values need one byte each (size 0).
        assert_eq!(
            encode(&[0x0100_0000, 0, 0, 0]),
            vec![0xC0, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn a_tail_shorter_than_four_is_written_as_vints() {
        // Six values: one group of four, then two plain vints (300 = 0xAC 0x02,
        // 400 = 0x90 0x03).
        assert_eq!(
            encode(&[1, 2, 3, 4, 300, 400]),
            vec![0x00, 0x01, 0x02, 0x03, 0x04, 0xAC, 0x02, 0x90, 0x03]
        );
    }

    #[test]
    fn round_trips_every_group_boundary() {
        let values: Vec<i32> = vec![
            0,
            1,
            127,
            128,
            255,
            256,
            65_535,
            65_536,
            0x00FF_FFFF,
            0x0100_0000,
            42,
            7,
            1_000_000,
            16_777_215,
            16_777_216,
            3,
            2,
        ];
        for limit in 0..=values.len() {
            assert_eq!(decode(encode(&values[..limit]), limit), values[..limit]);
        }
    }

    #[test]
    fn limit_clamps_to_the_slice() {
        let mut out = ByteArrayDataOutput::new();
        // Asking to write ten values when only three exist writes three.
        write_group_vints(&mut out, &[5, 6, 7], 10).unwrap();
        assert_eq!(out.as_slice(), &[0x05, 0x06, 0x07]);

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let mut dst = [0i32; 2];
        // Reading ten values into a two-slot array reads two.
        read_group_vints(&mut input, &mut dst, 10).unwrap();
        assert_eq!(dst, [5, 6]);
    }

    #[test]
    fn max_length_per_group_matches_the_widest_encoding() {
        // A flag byte plus four four-byte values is the worst case.
        assert_eq!(encode(&[0x0100_0000; 4]).len(), MAX_LENGTH_PER_GROUP);
    }
}
