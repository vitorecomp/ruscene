//! Bit-packed integer arrays, a subset of Lucene's `PackedInts`.
//!
//! [`PackedIntsWriter`] is a single, simple encoder rather than Lucene's family of
//! `BulkOperationPacked` variants: values are laid out back to back, most
//! significant bit first, into a dense byte buffer. That is the same bit order
//! Lucene's bulk codecs use, so it is a sound starting point for the codec work.
//! Faster width-specialised encoders can be added behind this API later without
//! changing callers.
//!
//! [`DirectWriter`]/[`DirectReader`] mirror Lucene's `util.packed` pair of the
//! same names. They trade a little space for cheap random access: values are
//! packed in small blocks so that any single value can be read with one or two
//! little-endian loads, and up to three padding bytes are appended so the last
//! value is never a partial load.

use crate::error::{Error, Result};
use crate::store::DataOutput;

/// Returns the number of bits required to store values in `[0, max_value]`.
pub const fn bits_required(max_value: u64) -> u32 {
    if max_value == 0 {
        0
    } else {
        64 - max_value.leading_zeros()
    }
}

/// Returns how many bytes are needed to pack `count` values of `bits_per_value`
/// bits each.
pub fn packed_size(count: usize, bits_per_value: u32) -> usize {
    let bits = count as u128 * bits_per_value as u128;
    bits.div_ceil(8) as usize
}

/// Writes fixed width unsigned integers into a densely packed byte buffer.
#[derive(Clone, Debug)]
pub struct PackedIntsWriter {
    bits_per_value: u32,
    bytes: Vec<u8>,
    bit_offset: usize,
}

impl PackedIntsWriter {
    /// Creates a writer that emits `bits_per_value` bit values (`0..=64`).
    ///
    /// # Panics
    ///
    /// Panics if `bits_per_value` is greater than 64.
    pub fn new(bits_per_value: u32) -> Self {
        assert!(bits_per_value <= 64, "bits_per_value must be <= 64");
        PackedIntsWriter {
            bits_per_value,
            bytes: Vec::new(),
            bit_offset: 0,
        }
    }

    /// The width configured for this writer.
    pub fn bits_per_value(&self) -> u32 {
        self.bits_per_value
    }

    /// Appends `value`, keeping only its low `bits_per_value` bits.
    pub fn add(&mut self, value: u64) {
        let width = self.bits_per_value;
        if width == 0 {
            return;
        }
        let mask = if width == 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        let value = value & mask;

        let mut remaining = width as usize;
        while remaining > 0 {
            let byte_index = self.bit_offset / 8;
            if byte_index >= self.bytes.len() {
                self.bytes.push(0);
            }
            let bit_in_byte = self.bit_offset % 8;
            let available = 8 - bit_in_byte;
            let take = available.min(remaining);
            // The top `take` bits still to write.
            let shift = remaining - take;
            let chunk = ((value >> shift) & ((1u64 << take) - 1)) as u8;
            let shift_into_byte = available - take;
            self.bytes[byte_index] |= chunk << shift_into_byte;

            self.bit_offset += take;
            remaining -= take;
        }
    }

    /// Number of bytes written so far once the final byte is padded out.
    pub fn byte_len(&self) -> usize {
        self.bit_offset.div_ceil(8)
    }

    /// Consumes the writer, returning the packed bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Reads fixed width unsigned integers produced by [`PackedIntsWriter`].
#[derive(Clone, Copy, Debug)]
pub struct PackedIntsReader<'a> {
    data: &'a [u8],
    bits_per_value: u32,
    count: usize,
}

impl<'a> PackedIntsReader<'a> {
    /// Creates a reader over `data` holding `count` values of `bits_per_value` bits.
    pub fn new(data: &'a [u8], bits_per_value: u32, count: usize) -> Self {
        PackedIntsReader {
            data,
            bits_per_value,
            count,
        }
    }

    /// The configured value width.
    pub fn bits_per_value(&self) -> u32 {
        self.bits_per_value
    }

    /// The number of values the reader was told to expose.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether the reader exposes no values.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Decodes the value at `index`, or `0` if `index` is out of range.
    pub fn get(&self, index: usize) -> u64 {
        let width = self.bits_per_value;
        if width == 0 || index >= self.count {
            return 0;
        }
        let mut bit_offset = index * width as usize;
        let mut remaining = width as usize;
        let mut result = 0u64;
        while remaining > 0 {
            let byte_index = bit_offset / 8;
            if byte_index >= self.data.len() {
                break;
            }
            let bit_in_byte = bit_offset % 8;
            let available = 8 - bit_in_byte;
            let take = available.min(remaining);
            let byte = self.data[byte_index] as u64;
            let chunk = (byte >> (available - take)) & ((1u64 << take) - 1);
            result = (result << take) | chunk;
            bit_offset += take;
            remaining -= take;
        }
        result
    }
}

/// The value widths Lucene's `DirectWriter`/`DirectReader` support.
pub const SUPPORTED_BITS_PER_VALUE: [u32; 14] =
    [1, 2, 4, 8, 12, 16, 20, 24, 28, 32, 40, 48, 56, 64];

/// Rounds `bits` up to the next width supported by [`DirectWriter`].
fn round_bits(bits: u32) -> u32 {
    for supported in SUPPORTED_BITS_PER_VALUE {
        if supported >= bits {
            return supported;
        }
    }
    64
}

/// The trailing padding a width needs so its last value is a whole load.
fn padding_bytes_needed(bits_per_value: u32) -> usize {
    let padding_bits = if bits_per_value > 32 {
        64 - bits_per_value
    } else if bits_per_value > 16 {
        32 - bits_per_value
    } else if bits_per_value > 8 {
        16 - bits_per_value
    } else {
        0
    };
    padding_bits.div_ceil(8) as usize
}

/// Writes the low `width` bytes of `value`, little-endian, into `target`.
fn write_le(target: &mut [u8], width: usize, value: u64) {
    let bytes = value.to_le_bytes();
    target[..width].copy_from_slice(&bytes[..width]);
}

/// Values buffered before [`DirectWriter`] flushes one block.
///
/// A multiple of 64 so that every width's grouping (64 values for widths
/// below 8, pairs for 12/20/28, one value for multiples of 8) tiles each block
/// exactly.
const DIRECT_BLOCK_VALUES: usize = 64;

/// Encodes a block of values the way Lucene's `DirectWriter` lays them out.
///
/// Values are grouped — 64 per little-endian `u64` for widths below 8, in pairs
/// for 12/20/28, one per little-endian value for multiples of 8 — and packed
/// least-significant-bit first. `values` is the block buffer; entries past
/// `up_to` must already be zero so partial final blocks encode the same bytes
/// Lucene does.
fn encode_block(values: &[u64], up_to: usize, bits_per_value: u32) -> Vec<u8> {
    let len = packed_size(up_to, bits_per_value);
    // Slack for over-wide stores (a 12-bit pair is written as a whole `i32`).
    let mut blocks = vec![0u8; len + 8];

    if bits_per_value.is_multiple_of(8) {
        let bytes_per_value = (bits_per_value / 8) as usize;
        let mut offset = 0;
        for &value in &values[..up_to] {
            write_le(&mut blocks[offset..], bytes_per_value.min(8), value);
            offset += bytes_per_value;
        }
    } else if bits_per_value < 8 {
        let values_per_long = (64 / bits_per_value) as usize;
        let mut offset = 0;
        let mut i = 0;
        while i < up_to {
            let mut acc = 0u64;
            for (j, &value) in values[i..i + values_per_long].iter().enumerate() {
                acc |= value << (bits_per_value * j as u32);
            }
            write_le(&mut blocks[offset..], 8, acc);
            offset += 8;
            i += values_per_long;
        }
    } else {
        // 12, 20 or 28 bits: two values share one little-endian store.
        let bytes_for_two = (bits_per_value * 2 / 8) as usize;
        let mut offset = 0;
        let mut i = 0;
        while i < up_to {
            let merged = values[i] | (values[i + 1] << bits_per_value);
            if bits_per_value <= 16 {
                write_le(&mut blocks[offset..], 4, merged);
            } else {
                write_le(&mut blocks[offset..], 8, merged);
            }
            offset += bytes_for_two;
            i += 2;
        }
    }

    blocks.truncate(len);
    blocks
}

/// Writes packed integers that support fast random access.
///
/// Unlike [`PackedIntsWriter`], which packs one contiguous bit stream, this
/// encodes each block with little-endian stores so that [`DirectReader::get`]
/// resolves a value with one or two loads instead of a bit walk. That is
/// Lucene's `DirectWriter`/`DirectReader` format, used by packing-sensitive
/// codecs. Only Lucene's supported widths are accepted: use
/// [`DirectWriter::bits_required`] to round a maximum value up to one.
#[derive(Clone, Debug)]
pub struct DirectWriter {
    bits_per_value: u32,
    num_values: u64,
    count: u64,
    values: Vec<u64>,
    off: usize,
    bytes: Vec<u8>,
}

impl DirectWriter {
    /// Creates a writer for exactly `num_values` values of `bits_per_value` bits.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if `bits_per_value` is not one of
    /// [`SUPPORTED_BITS_PER_VALUE`].
    pub fn new(num_values: u64, bits_per_value: u32) -> Result<Self> {
        check_bits_per_value(bits_per_value)?;
        Ok(DirectWriter {
            bits_per_value,
            num_values,
            count: 0,
            values: vec![0u64; DIRECT_BLOCK_VALUES],
            off: 0,
            bytes: Vec::new(),
        })
    }

    /// The width configured for this writer.
    pub fn bits_per_value(&self) -> u32 {
        self.bits_per_value
    }

    /// How many values [`new`](DirectWriter::new) expects.
    pub fn num_values(&self) -> u64 {
        self.num_values
    }

    /// Appends `value`, keeping only its low `bits_per_value` bits.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] once `num_values` values have already
    /// been added.
    pub fn add(&mut self, value: u64) -> Result<()> {
        if self.count >= self.num_values {
            return Err(Error::illegal_argument(
                "writing past the end of the value stream",
            ));
        }
        self.values[self.off] = value;
        self.off += 1;
        if self.off == self.values.len() {
            self.flush();
        }
        self.count += 1;
        Ok(())
    }

    /// Encodes and buffers the pending block.
    fn flush(&mut self) {
        if self.off == 0 {
            return;
        }
        // Zero the tail so a partial block encodes to the same bytes Lucene's
        // zero-filled buffer would.
        for value in &mut self.values[self.off..] {
            *value = 0;
        }
        let block = encode_block(&self.values, self.off, self.bits_per_value);
        self.bytes.extend_from_slice(&block);
        self.off = 0;
    }

    /// Flushes the final block, adds the trailing padding and returns the bytes.
    ///
    /// The result is exactly [`DirectWriter::bytes_required`] long.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if a different number of values was
    /// added than promised to [`new`](DirectWriter::new).
    pub fn finish(mut self) -> Result<Vec<u8>> {
        if self.count != self.num_values {
            return Err(Error::illegal_argument(format!(
                "expected {} values, got {}",
                self.num_values, self.count
            )));
        }
        self.flush();
        let padding = padding_bytes_needed(self.bits_per_value);
        self.bytes.resize(self.bytes.len() + padding, 0);
        Ok(self.bytes)
    }

    /// Flushes the final block and writes the encoding to `out`.
    ///
    /// # Errors
    ///
    /// Propagates [`finish`](DirectWriter::finish) errors and any IO failure
    /// from `out`.
    pub fn finish_into(self, out: &mut dyn DataOutput) -> Result<()> {
        let bytes = self.finish()?;
        out.write_bytes(&bytes)
    }

    /// Returns the width needed for values up to and including `max_value`,
    /// rounded up to a supported one.
    pub fn bits_required(max_value: u64) -> u32 {
        round_bits(if max_value == 0 {
            0
        } else {
            64 - max_value.leading_zeros()
        })
    }

    /// Returns how many bytes [`finish`](DirectWriter::finish) writes for
    /// `num_values` values of `bits_per_value` bits, padding included.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an unsupported width.
    pub fn bytes_required(num_values: u64, bits_per_value: u32) -> Result<u64> {
        check_bits_per_value(bits_per_value)?;
        let packed = (num_values * u64::from(bits_per_value)).div_ceil(8);
        Ok(packed + padding_bytes_needed(bits_per_value) as u64)
    }
}

fn check_bits_per_value(bits_per_value: u32) -> Result<()> {
    if SUPPORTED_BITS_PER_VALUE.contains(&bits_per_value) {
        Ok(())
    } else {
        Err(Error::illegal_argument(format!(
            "unsupported bitsPerValue {bits_per_value}; use DirectWriter::bits_required"
        )))
    }
}

/// Reads values written by [`DirectWriter`].
///
/// `data` must hold a whole encoding — the blocks followed by the width's
/// padding bytes. `get` for an index whose bytes fall past the end of `data`
/// reads zeros, matching the padding Lucene appends.
///
/// [`with_offset`](DirectReader::with_offset) resolves a slice that begins
/// before the encoding, the way Lucene's `getInstance(slice, bits, offset)`
/// does for a block nested inside a larger file.
#[derive(Clone, Copy, Debug)]
pub struct DirectReader<'a> {
    data: &'a [u8],
    bits_per_value: u32,
    offset: usize,
}

impl<'a> DirectReader<'a> {
    /// Creates a reader over `data` decoding `bits_per_value` per value.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an unsupported width.
    pub fn new(data: &'a [u8], bits_per_value: u32) -> Result<Self> {
        DirectReader::with_offset(data, bits_per_value, 0)
    }

    /// Creates a reader whose first value starts `offset` bytes into `data`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an unsupported width.
    pub fn with_offset(data: &'a [u8], bits_per_value: u32, offset: usize) -> Result<Self> {
        check_bits_per_value(bits_per_value)?;
        Ok(DirectReader {
            data,
            bits_per_value,
            offset,
        })
    }

    /// The width this reader decodes.
    pub fn bits_per_value(&self) -> u32 {
        self.bits_per_value
    }

    /// Decodes the value at `index`, least-significant bits first.
    pub fn get(&self, index: u64) -> u64 {
        match self.bits_per_value {
            1 => (self.byte((index >> 3) as usize) >> (index & 7)) as u64 & 1,
            2 => {
                let shift = ((index & 3) << 1) as u32;
                u64::from(self.byte((index >> 2) as usize)) >> shift & 3
            }
            4 => {
                let shift = ((index & 1) << 2) as u32;
                u64::from(self.byte((index >> 1) as usize)) >> shift & 0xF
            }
            8 => u64::from(self.byte(index as usize)),
            12 => {
                let offset = ((index * 12) >> 3) as usize;
                let shift = ((index & 1) << 2) as u32;
                u64::from(self.u16(offset)) >> shift & 0xFFF
            }
            16 => u64::from(self.u16((index * 2) as usize)),
            20 => {
                let offset = ((index * 20) >> 3) as usize;
                let shift = ((index & 1) << 2) as u32;
                u64::from(self.u32(offset)) >> shift & 0xF_FFFF
            }
            24 => u64::from(self.u32((index * 3) as usize)) & 0xFF_FFFF,
            28 => {
                let offset = ((index * 28) >> 3) as usize;
                let shift = ((index & 1) << 2) as u32;
                u64::from(self.u32(offset)) >> shift & 0xFFF_FFFF
            }
            32 => u64::from(self.u32((index * 4) as usize)),
            40 => self.u64((index * 5) as usize) & 0xFF_FFFF_FFFF,
            48 => self.u64((index * 6) as usize) & 0xFFFF_FFFF_FFFF,
            56 => self.u64((index * 7) as usize) & 0x00FF_FFFF_FFFF_FFFF,
            64 => self.u64((index * 8) as usize),
            _ => 0,
        }
    }

    /// Reads one byte, treating a position past the end as zero.
    fn byte(&self, offset: usize) -> u8 {
        self.data.get(self.offset + offset).copied().unwrap_or(0)
    }

    /// Reads a little-endian `u16`, treating missing bytes as zero.
    fn u16(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.byte(offset), self.byte(offset + 1)])
    }

    /// Reads a little-endian `u32`, treating missing bytes as zero.
    fn u32(&self, offset: usize) -> u32 {
        u32::from_le_bytes([
            self.byte(offset),
            self.byte(offset + 1),
            self.byte(offset + 2),
            self.byte(offset + 3),
        ])
    }

    /// Reads a little-endian `u64`, treating missing bytes as zero.
    fn u64(&self, offset: usize) -> u64 {
        u64::from_le_bytes([
            self.byte(offset),
            self.byte(offset + 1),
            self.byte(offset + 2),
            self.byte(offset + 3),
            self.byte(offset + 4),
            self.byte(offset + 5),
            self.byte(offset + 6),
            self.byte(offset + 7),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_msb_first_layout() {
        let mut writer = PackedIntsWriter::new(3);
        writer.add(0b101);
        writer.add(0b010);
        // 101 010 -> 1010_1000
        assert_eq!(writer.into_bytes(), vec![0b1010_1000]);
    }

    #[test]
    fn roundtrip_all_widths() {
        for width in [1u32, 2, 3, 7, 8, 9, 16, 31, 32, 63, 64] {
            let max = if width == 64 {
                u64::MAX
            } else {
                (1u64 << width) - 1
            };
            let values: Vec<u64> = (0..33).map(|i| (i * 7) & max).collect();
            let mut writer = PackedIntsWriter::new(width);
            for &value in &values {
                writer.add(value);
            }
            let bytes = writer.into_bytes();
            assert_eq!(bytes.len(), packed_size(values.len(), width));
            let reader = PackedIntsReader::new(&bytes, width, values.len());
            for (i, &value) in values.iter().enumerate() {
                assert_eq!(reader.get(i), value & max, "width {width}, index {i}");
            }
        }
    }

    #[test]
    fn zero_width_is_all_zeros() {
        let mut writer = PackedIntsWriter::new(0);
        writer.add(7);
        assert_eq!(writer.into_bytes(), Vec::<u8>::new());
        let reader = PackedIntsReader::new(&[], 0, 5);
        assert_eq!(reader.get(3), 0);
    }

    fn mask(width: u32) -> u64 {
        if width == 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        }
    }

    #[test]
    fn direct_bits_required_rounds_to_supported_widths() {
        // Zero still needs a single bit, as in Lucene.
        assert_eq!(DirectWriter::bits_required(0), 1);
        assert_eq!(DirectWriter::bits_required(1), 1);
        assert_eq!(DirectWriter::bits_required(2), 2);
        // 3 bits rounds up to 4, and so does 8 itself (four bits fit 0..=15).
        assert_eq!(DirectWriter::bits_required(7), 4);
        assert_eq!(DirectWriter::bits_required(8), 4);
        assert_eq!(DirectWriter::bits_required(15), 4);
        assert_eq!(DirectWriter::bits_required(255), 8);
        // 9 bits round to 12.
        assert_eq!(DirectWriter::bits_required(256), 12);
        // 21 bits round to 24.
        assert_eq!(DirectWriter::bits_required(1 << 20), 24);
        // The largest value fits 64 bits exactly.
        assert_eq!(DirectWriter::bits_required(u64::MAX), 64);
    }

    #[test]
    fn direct_encoding_matches_lucene_layout() {
        // Widths below 8 pack 64 values least-significant-bit first per `u64`.
        let mut writer = DirectWriter::new(3, 1).unwrap();
        for value in [1u64, 0, 1] {
            writer.add(value).unwrap();
        }
        assert_eq!(writer.finish().unwrap(), vec![0b0000_0101]);

        let mut writer = DirectWriter::new(2, 4).unwrap();
        for value in [0xAu64, 0xB] {
            writer.add(value).unwrap();
        }
        // 0xB is the high nibble, 0xA the low one.
        assert_eq!(writer.finish().unwrap(), vec![0xBA]);

        // A multiple of 8 is a plain little-endian run.
        let mut writer = DirectWriter::new(2, 16).unwrap();
        for value in [0x0102u64, 0x0304] {
            writer.add(value).unwrap();
        }
        assert_eq!(writer.finish().unwrap(), vec![0x02, 0x01, 0x04, 0x03]);

        // 12-bit values pair up: `l1 | l2 << 12`, three data bytes little-endian,
        // plus one padding byte so the last value is a whole load.
        let mut writer = DirectWriter::new(2, 12).unwrap();
        for value in [1u64, 2] {
            writer.add(value).unwrap();
        }
        assert_eq!(writer.finish().unwrap(), vec![0x01, 0x20, 0x00, 0x00]);
    }

    #[test]
    fn direct_roundtrip_all_widths() {
        for width in SUPPORTED_BITS_PER_VALUE {
            let max = mask(width);
            for count in [0usize, 1, 2, 3, 7, 63, 64, 65, 100, 1000] {
                let values: Vec<u64> = (0..count)
                    .map(|i| (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) & max)
                    .collect();
                let mut writer = DirectWriter::new(count as u64, width).unwrap();
                for &value in &values {
                    writer.add(value).unwrap();
                }
                let bytes = writer.finish().unwrap();
                assert_eq!(
                    bytes.len() as u64,
                    DirectWriter::bytes_required(count as u64, width).unwrap(),
                    "width {width}, count {count}"
                );
                let reader = DirectReader::new(&bytes, width).unwrap();
                assert_eq!(reader.bits_per_value(), width);
                for (i, &value) in values.iter().enumerate() {
                    assert_eq!(
                        reader.get(i as u64),
                        value,
                        "width {width}, count {count}, index {i}"
                    );
                }
                // Padding keeps the last value readable without overrunning the
                // buffer, and reads past the end are zero.
                assert_eq!(reader.get(count as u64), 0, "width {width}, count {count}");
            }
        }
    }

    #[test]
    fn direct_writer_rejects_bad_usage() {
        // Unsupported widths, on both sides.
        assert!(DirectWriter::new(1, 3).is_err());
        assert!(DirectWriter::bytes_required(1, 7).is_err());
        assert!(DirectReader::new(&[], 5).is_err());

        // Writing past the promised count.
        let mut writer = DirectWriter::new(1, 8).unwrap();
        writer.add(1).unwrap();
        assert!(writer.add(2).is_err());

        // Finishing with the wrong number of values.
        let writer = DirectWriter::new(3, 8).unwrap();
        assert!(writer.finish().is_err());
    }

    #[test]
    fn direct_reader_honours_a_base_offset() {
        let mut writer = DirectWriter::new(4, 12).unwrap();
        for value in [5u64, 6, 7, 8] {
            writer.add(value).unwrap();
        }
        let bytes = writer.finish().unwrap();
        // Prefix the encoding so the reader has to skip a few bytes first.
        let mut framed = vec![0xAB, 0xCD, 0xEF];
        framed.extend_from_slice(&bytes);
        let reader = DirectReader::with_offset(&framed, 12, 3).unwrap();
        for (i, expected) in [5u64, 6, 7, 8].into_iter().enumerate() {
            assert_eq!(reader.get(i as u64), expected);
        }
    }

    #[test]
    fn direct_finish_into_writes_the_same_bytes() {
        use crate::store::ByteArrayDataOutput;

        let mut writer = DirectWriter::new(5, 12).unwrap();
        for value in 0..5u64 {
            writer.add(value * 3).unwrap();
        }
        let mut out = ByteArrayDataOutput::new();
        writer.finish_into(&mut out).unwrap();

        let mut expected = DirectWriter::new(5, 12).unwrap();
        for value in 0..5u64 {
            expected.add(value * 3).unwrap();
        }
        assert_eq!(out.as_slice(), expected.finish().unwrap().as_slice());
    }
}
