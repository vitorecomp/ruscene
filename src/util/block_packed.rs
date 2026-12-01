//! Block-packed integer sequences, Lucene's `BlockPackedWriter`/`BlockPackedReader`
//! and their monotonic counterparts.
//!
//! Lucene keeps these in `org.apache.lucene.util.packed`; the port splits them
//! into their own module because they sit on top of [`PackedIntsWriter`] and
//! [`PackedIntsReader`] rather than beside them.
//!
//! A sequence is cut into fixed-size blocks. [`BlockPackedWriter`] stores each
//! block as:
//!
//! * a one-byte token — the low bit says whether the block's minimum is `0`,
//!   the remaining seven bits are the bits-per-value of the residuals;
//! * the minimum as a variable-length long, present only when it is non-zero;
//! * the residuals `value - min`, packed most significant bit first with
//!   [`PackedIntsWriter`] at exactly the token's width.
//!
//! [`MonotonicBlockPackedWriter`] instead fits a line `f(x) = A * x + B` under
//! the block and stores only each value's distance from that line, which is
//! near-free for evenly spaced sequences.
//!
//! Because a block is independent, the reader can skip or seek by block.

use crate::error::{Error, Result};

use super::math_util::{zig_zag_decode_i64, zig_zag_encode_i64};
use super::packed::{PackedIntsReader, PackedIntsWriter, bits_required};

/// The smallest block size Lucene accepts.
pub const MIN_BLOCK_SIZE: usize = 64;
/// The largest block size Lucene accepts, `2^27`.
pub const MAX_BLOCK_SIZE: usize = 1 << 27;

/// The token bit saying the block's minimum is zero.
const MIN_VALUE_EQUALS_0: u32 = 1;
/// The token shift holding the bits-per-value.
const BPV_SHIFT: u32 = 1;

/// Validates a block size, returning its base-2 logarithm.
fn check_block_size(block_size: usize) -> Result<u32> {
    if !(MIN_BLOCK_SIZE..=MAX_BLOCK_SIZE).contains(&block_size) {
        return Err(Error::illegal_argument(format!(
            "blockSize must be >= {MIN_BLOCK_SIZE} and <= {MAX_BLOCK_SIZE}, got {block_size}"
        )));
    }
    if !block_size.is_power_of_two() {
        return Err(Error::illegal_argument(format!(
            "blockSize must be a power of 2, got {block_size}"
        )));
    }
    Ok(block_size.trailing_zeros())
}

/// Writes an `i64` the way Lucene's block-packed format does.
///
/// This is Lucene's `AbstractBlockPackedWriter.writeVLong`: unlike the generic
/// vLong it caps the continuation bytes at eight and lets the final byte carry a
/// full eight bits, so a value with the top bit set costs nine bytes rather
/// than ten. Matching it exactly is what keeps the stream byte-compatible.
fn write_block_vlong(out: &mut Vec<u8>, mut value: i64) {
    let mut k = 0;
    while (value & !0x7F) != 0 && k < 8 {
        out.push(((value & 0x7F) | 0x80) as u8);
        value = ((value as u64) >> 7) as i64;
        k += 1;
    }
    out.push(value as u8);
}

/// Reads an `i64` written by [`write_block_vlong`].
fn read_block_vlong(data: &[u8], position: &mut usize) -> Result<i64> {
    let mut value = 0i64;
    let mut shift = 0u32;
    while shift < 56 {
        let byte = read_byte(data, position)?;
        value |= i64::from(byte & 0x7F) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
        shift += 7;
    }
    // The ninth byte carries the remaining eight bits.
    let byte = read_byte(data, position)?;
    Ok(value | (i64::from(byte) << 56))
}

/// Reads one byte from `data`, advancing `position`.
fn read_byte(data: &[u8], position: &mut usize) -> Result<u8> {
    let byte = data
        .get(*position)
        .copied()
        .ok_or_else(|| Error::corrupt("truncated block-packed stream"))?;
    *position += 1;
    Ok(byte)
}

/// The largest value representable in `bits` bits (`bits < 64`).
const fn max_value(bits: u32) -> i64 {
    (1i64 << bits) - 1
}

/// Writes large sequences of `i64` in independently decodable blocks.
#[derive(Clone, Debug)]
pub struct BlockPackedWriter {
    out: Vec<u8>,
    values: Vec<i64>,
    block_size: usize,
    off: usize,
    ord: u64,
}

impl BlockPackedWriter {
    /// Creates a writer storing blocks of `block_size` values.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] unless `block_size` is a power of two
    /// in `MIN_BLOCK_SIZE..=MAX_BLOCK_SIZE`.
    pub fn new(block_size: usize) -> Result<Self> {
        check_block_size(block_size)?;
        Ok(BlockPackedWriter {
            out: Vec::new(),
            values: vec![0i64; block_size],
            block_size,
            off: 0,
            ord: 0,
        })
    }

    /// The block size in values.
    pub fn block_size(&self) -> usize {
        self.block_size
    }

    /// How many values have been added so far.
    pub fn ord(&self) -> u64 {
        self.ord
    }

    /// Appends `value`.
    pub fn add(&mut self, value: i64) -> Result<()> {
        if self.off == self.values.len() {
            self.flush();
        }
        self.values[self.off] = value;
        self.off += 1;
        self.ord += 1;
        Ok(())
    }

    /// Encodes and appends the buffered block.
    fn flush(&mut self) {
        let off = self.off;
        let mut min = i64::MAX;
        let mut max = i64::MIN;
        for &value in &self.values[..off] {
            min = min.min(value);
            max = max.max(value);
        }

        // Lucene computes `max - min` as a long, so extreme ranges overflow to a
        // negative delta and land on the "no delta encoding" path below.
        let delta = max.wrapping_sub(min);
        let bits_per_value = if delta == 0 {
            0
        } else {
            bits_required(delta as u64)
        };
        if bits_per_value == 64 {
            // The range spans the whole width: store the values verbatim.
            min = 0;
        } else if min > 0 {
            // Shrink the minimum so its vLong needs fewer bytes.
            min = max.wrapping_sub(max_value(bits_per_value)).max(0);
        }

        let token = (bits_per_value << BPV_SHIFT) | if min == 0 { MIN_VALUE_EQUALS_0 } else { 0 };
        self.out.push(token as u8);

        if min != 0 {
            let encoded = (zig_zag_encode_i64(min) as i64).wrapping_sub(1);
            write_block_vlong(&mut self.out, encoded);
        }

        if bits_per_value > 0 {
            if min != 0 {
                for value in &mut self.values[..off] {
                    *value = value.wrapping_sub(min);
                }
            }
            write_packed_values(&mut self.out, &self.values[..off], bits_per_value);
        }
        self.off = 0;
    }

    /// Flushes the final block and returns the encoding.
    pub fn finish(mut self) -> Result<Vec<u8>> {
        if self.off > 0 {
            self.flush();
        }
        Ok(self.out)
    }
}

/// Reads the blocks of a [`BlockPackedWriter`] stream sequentially.
///
/// A block is decoded lazily the first time one of its values is needed, so the
/// consumer only pays for the values it reads.
#[derive(Clone, Debug)]
pub struct BlockPackedReaderIterator<'a> {
    data: &'a [u8],
    position: usize,
    block_size: usize,
    value_count: u64,
    values: Vec<i64>,
    off: usize,
    ord: u64,
}

impl<'a> BlockPackedReaderIterator<'a> {
    /// Creates an iterator over `value_count` values written with `block_size`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an invalid `block_size`.
    pub fn new(data: &'a [u8], block_size: usize, value_count: u64) -> Result<Self> {
        check_block_size(block_size)?;
        Ok(BlockPackedReaderIterator {
            data,
            position: 0,
            block_size,
            value_count,
            values: vec![0i64; block_size],
            off: block_size,
            ord: 0,
        })
    }

    /// The block size in values.
    pub fn block_size(&self) -> usize {
        self.block_size
    }

    /// How many values are in the stream.
    pub fn value_count(&self) -> u64 {
        self.value_count
    }

    /// How many values have been consumed so far.
    pub fn ord(&self) -> u64 {
        self.ord
    }

    /// The byte position just past the last block this iterator decoded.
    ///
    /// After every value has been consumed this is the length of the encoded
    /// stream, which lets a caller advance a cursor past one stream and on to
    /// the next.
    pub fn position(&self) -> usize {
        self.position
    }

    /// Reads the next value, or `None` at the end of the stream.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Corrupt`] on a malformed stream.
    pub fn next_value(&mut self) -> Result<Option<i64>> {
        if self.ord == self.value_count {
            return Ok(None);
        }
        if self.off == self.block_size {
            self.refill()?;
        }
        let value = self.values[self.off];
        self.off += 1;
        self.ord += 1;
        Ok(Some(value))
    }

    /// Skips exactly `count` values.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if `count` runs past the stream.
    pub fn skip(&mut self, count: u64) -> Result<()> {
        if self.ord + count > self.value_count {
            return Err(Error::illegal_argument(format!(
                "cannot skip {count} values past the end of the stream"
            )));
        }

        // Consume whatever is already buffered first.
        let buffered = (self.block_size - self.off) as u64;
        let skip_buffered = count.min(buffered);
        self.off += skip_buffered as usize;
        self.ord += skip_buffered;
        let mut remaining = count - skip_buffered;
        if remaining == 0 {
            return Ok(());
        }

        // Then whole blocks, without decoding them.
        while remaining >= self.block_size as u64 {
            self.skip_block()?;
            remaining -= self.block_size as u64;
        }

        if remaining == 0 {
            return Ok(());
        }
        self.refill()?;
        self.ord += remaining;
        self.off += remaining as usize;
        Ok(())
    }

    /// Advances over one block without decoding its values.
    fn skip_block(&mut self) -> Result<()> {
        let token = u32::from(read_byte(self.data, &mut self.position)?);
        let bits_per_value = token >> BPV_SHIFT;
        if bits_per_value > 64 {
            return Err(Error::corrupt("corrupted block-packed token"));
        }
        if (token & MIN_VALUE_EQUALS_0) == 0 {
            read_block_vlong(self.data, &mut self.position)?;
        }
        let block_values = (self.value_count - self.ord).min(self.block_size as u64);
        self.position += packed_size(block_values as usize, bits_per_value);
        self.ord += self.block_size as u64;
        self.off = self.block_size;
        Ok(())
    }

    /// Decodes the block that starts at the current position.
    fn refill(&mut self) -> Result<()> {
        let token = u32::from(read_byte(self.data, &mut self.position)?);
        let min_equals_zero = (token & MIN_VALUE_EQUALS_0) != 0;
        let bits_per_value = token >> BPV_SHIFT;
        if bits_per_value > 64 {
            return Err(Error::corrupt("corrupted block-packed token"));
        }
        let min = if min_equals_zero {
            0
        } else {
            let encoded = read_block_vlong(self.data, &mut self.position)?;
            zig_zag_decode_i64(encoded.wrapping_add(1) as u64)
        };

        let block_values = (self.value_count - self.ord).min(self.block_size as u64) as usize;
        if bits_per_value == 0 {
            for value in &mut self.values[..block_values] {
                *value = min;
            }
        } else {
            let byte_count = packed_size(block_values, bits_per_value);
            let end = self.position + byte_count;
            let block = self
                .data
                .get(self.position..end)
                .ok_or_else(|| Error::corrupt("truncated block-packed stream"))?;
            self.position = end;
            let reader = PackedIntsReader::new(block, bits_per_value, block_values);
            for (i, slot) in self.values[..block_values].iter_mut().enumerate() {
                *slot = reader.get(i) as i64 + min;
            }
        }
        self.off = 0;
        Ok(())
    }
}

/// Random access to a [`BlockPackedWriter`] stream.
///
/// The block starts are found by scanning the stream once, so `get` jumps
/// straight to the block holding the requested index instead of decoding
/// everything before it — Lucene's `BlockPackedReader`.
#[derive(Clone, Debug)]
pub struct BlockPackedReader<'a> {
    data: &'a [u8],
    block_size: usize,
    value_count: u64,
    block_offsets: Vec<usize>,
}

impl<'a> BlockPackedReader<'a> {
    /// Creates a reader over `value_count` values written with `block_size`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an invalid `block_size` and
    /// [`Error::Corrupt`] if the stream ends before its blocks do.
    pub fn new(data: &'a [u8], block_size: usize, value_count: u64) -> Result<Self> {
        check_block_size(block_size)?;
        let num_blocks = value_count.div_ceil(block_size as u64) as usize;
        let mut block_offsets = Vec::with_capacity(num_blocks);

        let mut position = 0usize;
        let mut values_seen = 0u64;
        for _ in 0..num_blocks {
            block_offsets.push(position);
            let token = u32::from(read_byte(data, &mut position)?);
            let bits_per_value = token >> BPV_SHIFT;
            if bits_per_value > 64 {
                return Err(Error::corrupt("corrupted block-packed token"));
            }
            if (token & MIN_VALUE_EQUALS_0) == 0 {
                read_block_vlong(data, &mut position)?;
            }
            let block_values = (value_count - values_seen).min(block_size as u64) as usize;
            position += packed_size(block_values, bits_per_value);
            values_seen += block_values as u64;
        }

        Ok(BlockPackedReader {
            data,
            block_size,
            value_count,
            block_offsets,
        })
    }

    /// How many values are in the stream.
    pub fn len(&self) -> u64 {
        self.value_count
    }

    /// Whether the stream holds no values.
    pub fn is_empty(&self) -> bool {
        self.value_count == 0
    }

    /// Decodes the value at `index`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if `index` is out of range and
    /// [`Error::Corrupt`] on a malformed stream.
    pub fn get(&self, index: u64) -> Result<i64> {
        if index >= self.value_count {
            return Err(Error::illegal_argument(format!(
                "index {index} out of range for {} values",
                self.value_count
            )));
        }
        let block = (index / self.block_size as u64) as usize;
        let block_index = (index % self.block_size as u64) as usize;
        let mut position = self.block_offsets[block];

        let token = u32::from(read_byte(self.data, &mut position)?);
        let min_equals_zero = (token & MIN_VALUE_EQUALS_0) != 0;
        let bits_per_value = token >> BPV_SHIFT;
        if bits_per_value > 64 {
            return Err(Error::corrupt("corrupted block-packed token"));
        }
        let min = if min_equals_zero {
            0
        } else {
            let encoded = read_block_vlong(self.data, &mut position)?;
            zig_zag_decode_i64(encoded.wrapping_add(1) as u64)
        };
        if bits_per_value == 0 {
            return Ok(min);
        }

        let block_values = (self.value_count - block as u64 * self.block_size as u64)
            .min(self.block_size as u64) as usize;
        let byte_count = packed_size(block_values, bits_per_value);
        let end = position + byte_count;
        let block_bytes = self
            .data
            .get(position..end)
            .ok_or_else(|| Error::corrupt("truncated block-packed stream"))?;
        let reader = PackedIntsReader::new(block_bytes, bits_per_value, block_values);
        Ok(reader.get(block_index) as i64 + min)
    }
}

/// Bytes needed to pack `count` values of `bits_per_value` bits.
fn packed_size(count: usize, bits_per_value: u32) -> usize {
    (count as u128 * bits_per_value as u128).div_ceil(8) as usize
}

/// Packs `values` most significant bit first, the way Lucene's `PACKED` format does.
fn write_packed_values(out: &mut Vec<u8>, values: &[i64], bits_per_value: u32) {
    let mut writer = PackedIntsWriter::new(bits_per_value);
    for &value in values {
        writer.add(value as u64);
    }
    out.extend_from_slice(&writer.into_bytes());
}

/// Writes a variable-length non-negative `i32`, Lucene's `writeVInt`.
fn write_vint(out: &mut Vec<u8>, mut value: i32) {
    while (value & !0x7F) != 0 {
        out.push(((value & 0x7F) | 0x80) as u8);
        value = ((value as u32) >> 7) as i32;
    }
    out.push(value as u8);
}

/// Reads a variable-length `i32` written by [`write_vint`].
fn read_vint(data: &[u8], position: &mut usize) -> Result<i32> {
    let mut value = 0i32;
    let mut shift = 0u32;
    loop {
        let byte = read_byte(data, position)?;
        value |= i32::from(byte & 0x7F) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
        shift += 7;
        if shift >= 32 {
            return Err(Error::corrupt("invalid vInt encoding"));
        }
    }
}

/// Reads a little-endian `u32`.
fn read_u32(data: &[u8], position: &mut usize) -> Result<u32> {
    let bytes: [u8; 4] = read_slice(data, position, 4)?.try_into().unwrap();
    Ok(u32::from_le_bytes(bytes))
}

/// Borrows `count` bytes from `data`, advancing `position`.
fn read_slice<'a>(data: &'a [u8], position: &mut usize, count: usize) -> Result<&'a [u8]> {
    let end = *position + count;
    let slice = data
        .get(*position..end)
        .ok_or_else(|| Error::corrupt("truncated block-packed stream"))?;
    *position = end;
    Ok(slice)
}

/// The linear model a monotonic block is centered on: `origin + average * index`.
fn expected(origin: i64, average: f32, index: usize) -> i64 {
    origin + (average * index as f32) as i64
}

/// Writes large monotonically non-decreasing sequences of non-negative `i64`.
///
/// Each block is modeled by a line `f(x) = A * x + B` chosen so every value sits
/// at or above it; only the deltas from that line are packed. Sequences such as
/// sorted ordinals or cumulative counts, whose spacing is nearly constant, end
/// up storing almost nothing.
#[derive(Clone, Debug)]
pub struct MonotonicBlockPackedWriter {
    out: Vec<u8>,
    values: Vec<i64>,
    block_size: usize,
    off: usize,
    ord: u64,
}

impl MonotonicBlockPackedWriter {
    /// Creates a writer storing blocks of `block_size` values.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] unless `block_size` is a power of two
    /// in `MIN_BLOCK_SIZE..=MAX_BLOCK_SIZE`.
    pub fn new(block_size: usize) -> Result<Self> {
        check_block_size(block_size)?;
        Ok(MonotonicBlockPackedWriter {
            out: Vec::new(),
            values: vec![0i64; block_size],
            block_size,
            off: 0,
            ord: 0,
        })
    }

    /// The block size in values.
    pub fn block_size(&self) -> usize {
        self.block_size
    }

    /// How many values have been added so far.
    pub fn ord(&self) -> u64 {
        self.ord
    }

    /// Appends `value`.
    pub fn add(&mut self, value: i64) -> Result<()> {
        if self.off == self.values.len() {
            self.flush();
        }
        self.values[self.off] = value;
        self.off += 1;
        self.ord += 1;
        Ok(())
    }

    /// Encodes and appends the buffered block.
    fn flush(&mut self) {
        let off = self.off;
        let average = if off == 1 {
            0.0
        } else {
            self.values[off - 1].wrapping_sub(self.values[0]) as f32 / (off - 1) as f32
        };

        // Lower the origin until the line sits at or below every value.
        let mut min = self.values[0];
        for i in 1..off {
            let actual = self.values[i];
            let line = expected(min, average, i);
            if line > actual {
                min = min.wrapping_sub(line - actual);
            }
        }

        let mut max_delta = 0i64;
        for i in 0..off {
            self.values[i] = self.values[i].wrapping_sub(expected(min, average, i));
            max_delta = max_delta.max(self.values[i]);
        }

        write_block_vlong(&mut self.out, zig_zag_encode_i64(min) as i64);
        self.out.extend_from_slice(&average.to_bits().to_le_bytes());
        if max_delta == 0 {
            write_vint(&mut self.out, 0);
        } else {
            let bits_per_value = bits_required(max_delta as u64);
            write_vint(&mut self.out, bits_per_value as i32);
            write_packed_values(&mut self.out, &self.values[..off], bits_per_value);
        }
        self.off = 0;
    }

    /// Flushes the final block and returns the encoding.
    pub fn finish(mut self) -> Result<Vec<u8>> {
        if self.off > 0 {
            self.flush();
        }
        Ok(self.out)
    }
}

/// Random access to a [`MonotonicBlockPackedWriter`] stream.
///
/// Block starts are found by scanning the headers once. `get` decodes the block
/// holding the requested index and returns that one value.
#[derive(Clone, Debug)]
pub struct MonotonicBlockPackedReader<'a> {
    data: &'a [u8],
    block_size: usize,
    value_count: u64,
    block_offsets: Vec<usize>,
}

impl<'a> MonotonicBlockPackedReader<'a> {
    /// Creates a reader over `value_count` values written with `block_size`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an invalid `block_size` and
    /// [`Error::Corrupt`] if a block header is malformed or truncated.
    pub fn new(data: &'a [u8], block_size: usize, value_count: u64) -> Result<Self> {
        check_block_size(block_size)?;
        let num_blocks = value_count.div_ceil(block_size as u64) as usize;
        let mut block_offsets = Vec::with_capacity(num_blocks);

        let mut position = 0usize;
        let mut values_seen = 0u64;
        for _ in 0..num_blocks {
            block_offsets.push(position);
            read_block_vlong(data, &mut position)?;
            read_slice(data, &mut position, 4)?;
            let bits_per_value = read_vint(data, &mut position)?;
            if !(0..=64).contains(&bits_per_value) {
                return Err(Error::corrupt("corrupted monotonic block-packed width"));
            }
            let block_values = (value_count - values_seen).min(block_size as u64) as usize;
            read_slice(
                data,
                &mut position,
                packed_size(block_values, bits_per_value as u32),
            )?;
            values_seen += block_values as u64;
        }

        Ok(MonotonicBlockPackedReader {
            data,
            block_size,
            value_count,
            block_offsets,
        })
    }

    /// How many values are in the stream.
    pub fn len(&self) -> u64 {
        self.value_count
    }

    /// Whether the stream holds no values.
    pub fn is_empty(&self) -> bool {
        self.value_count == 0
    }

    /// Decodes the value at `index`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if `index` is out of range and
    /// [`Error::Corrupt`] on a malformed stream.
    pub fn get(&self, index: u64) -> Result<i64> {
        if index >= self.value_count {
            return Err(Error::illegal_argument(format!(
                "index {index} out of range for {} values",
                self.value_count
            )));
        }
        let block = (index / self.block_size as u64) as usize;
        let block_index = (index % self.block_size as u64) as usize;

        let mut position = self.block_offsets[block];
        let min = zig_zag_decode_i64(read_block_vlong(self.data, &mut position)? as u64);
        let average = f32::from_bits(read_u32(self.data, &mut position)?);
        let bits_per_value = read_vint(self.data, &mut position)?;
        if !(0..=64).contains(&bits_per_value) {
            return Err(Error::corrupt("corrupted monotonic block-packed width"));
        }
        let line = expected(min, average, block_index);
        if bits_per_value == 0 {
            return Ok(line);
        }

        let bits_per_value = bits_per_value as u32;
        let block_values = (self.value_count - block as u64 * self.block_size as u64)
            .min(self.block_size as u64) as usize;
        let bytes = read_slice(
            self.data,
            &mut position,
            packed_size(block_values, bits_per_value),
        )?;
        let reader = PackedIntsReader::new(bytes, bits_per_value, block_values);
        Ok(line + reader.get(block_index) as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(count: usize) -> Vec<i64> {
        (0..count)
            .map(|i| (i as i64).wrapping_mul(0x9E37_79B9_7F4A_7C15_u64 as i64) >> 3)
            .collect()
    }

    #[test]
    fn iterator_roundtrips_arbitrary_values() {
        for block_size in [MIN_BLOCK_SIZE, 128, 4096] {
            for count in [0usize, 1, 63, 64, 65, 200, 1000] {
                let values = sample(count);
                let mut writer = BlockPackedWriter::new(block_size).unwrap();
                for &value in &values {
                    writer.add(value).unwrap();
                }
                assert_eq!(writer.ord(), count as u64);
                let bytes = writer.finish().unwrap();

                let mut reader =
                    BlockPackedReaderIterator::new(&bytes, block_size, count as u64).unwrap();
                let mut decoded = Vec::with_capacity(count);
                while let Some(value) = reader.next_value().unwrap() {
                    decoded.push(value);
                }
                assert_eq!(decoded, values, "block {block_size}, count {count}");
            }
        }
    }

    #[test]
    fn random_access_matches_the_stream() {
        let values = sample(500);
        let mut writer = BlockPackedWriter::new(128).unwrap();
        for &value in &values {
            writer.add(value).unwrap();
        }
        let bytes = writer.finish().unwrap();

        let reader = BlockPackedReader::new(&bytes, 128, values.len() as u64).unwrap();
        assert_eq!(reader.len(), 500);
        assert!(!reader.is_empty());
        for (i, &expected) in values.iter().enumerate() {
            assert_eq!(reader.get(i as u64).unwrap(), expected, "index {i}");
        }
        assert!(reader.get(500).is_err());

        let empty = BlockPackedReader::new(&[], MIN_BLOCK_SIZE, 0).unwrap();
        assert!(empty.is_empty());
    }

    #[test]
    fn constant_and_wide_blocks_take_short_paths() {
        // All values equal: no minimum, width zero, so only the token is written.
        let mut writer = BlockPackedWriter::new(MIN_BLOCK_SIZE).unwrap();
        for _ in 0..MIN_BLOCK_SIZE {
            writer.add(0).unwrap();
        }
        let bytes = writer.finish().unwrap();
        assert_eq!(bytes, vec![MIN_VALUE_EQUALS_0 as u8]);
        let mut reader =
            BlockPackedReaderIterator::new(&bytes, MIN_BLOCK_SIZE, MIN_BLOCK_SIZE as u64).unwrap();
        for _ in 0..MIN_BLOCK_SIZE {
            assert_eq!(reader.next_value().unwrap(), Some(0));
        }
        assert_eq!(reader.next_value().unwrap(), None);

        // A constant non-zero block writes the token plus the minimum's vLong.
        let mut writer = BlockPackedWriter::new(MIN_BLOCK_SIZE).unwrap();
        for _ in 0..MIN_BLOCK_SIZE {
            writer.add(300).unwrap();
        }
        let bytes = writer.finish().unwrap();
        let reader = BlockPackedReader::new(&bytes, MIN_BLOCK_SIZE, MIN_BLOCK_SIZE as u64).unwrap();
        assert_eq!(reader.get(0).unwrap(), 300);
        assert_eq!(reader.get(63).unwrap(), 300);

        // A full-width range stores the values verbatim.
        let wide = [i64::MIN, i64::MAX, 0, -1];
        let mut writer = BlockPackedWriter::new(MIN_BLOCK_SIZE).unwrap();
        for &value in &wide {
            writer.add(value).unwrap();
        }
        let bytes = writer.finish().unwrap();
        let reader = BlockPackedReader::new(&bytes, MIN_BLOCK_SIZE, wide.len() as u64).unwrap();
        for (i, &value) in wide.iter().enumerate() {
            assert_eq!(reader.get(i as u64).unwrap(), value);
        }
    }

    #[test]
    fn skip_matches_reading() {
        let values = sample(300);
        let mut writer = BlockPackedWriter::new(MIN_BLOCK_SIZE).unwrap();
        for &value in &values {
            writer.add(value).unwrap();
        }
        let bytes = writer.finish().unwrap();

        // Skipping within the buffered block, over whole blocks, then a tail.
        for skip in [0u64, 1, 5, 64, 65, 128, 299] {
            let mut reader =
                BlockPackedReaderIterator::new(&bytes, MIN_BLOCK_SIZE, values.len() as u64)
                    .unwrap();
            reader.skip(skip).unwrap();
            assert_eq!(reader.ord(), skip);
            assert_eq!(
                reader.next_value().unwrap(),
                values.get(skip as usize).copied(),
                "skip {skip}"
            );
        }

        let mut reader =
            BlockPackedReaderIterator::new(&bytes, MIN_BLOCK_SIZE, values.len() as u64).unwrap();
        assert!(reader.skip(301).is_err());
    }

    #[test]
    fn encoding_matches_lucene_byte_layout() {
        // Residuals 0,1,2,3 at two bits each, most significant bit first:
        // 00 01 10 11 -> 0b0001_1011. The token is (2 << 1) | min-is-zero.
        let mut writer = BlockPackedWriter::new(MIN_BLOCK_SIZE).unwrap();
        for value in [0i64, 1, 2, 3] {
            writer.add(value).unwrap();
        }
        assert_eq!(writer.finish().unwrap(), vec![0b0000_0101, 0b0001_1011]);

        // A non-zero minimum is zig-zag encoded and stored one less, so 10
        // becomes 19, a single byte.
        let mut writer = BlockPackedWriter::new(MIN_BLOCK_SIZE).unwrap();
        for value in [10i64, 11, 12, 13] {
            writer.add(value).unwrap();
        }
        assert_eq!(writer.finish().unwrap(), vec![0b0000_0100, 19, 0b0001_1011]);
    }

    #[test]
    fn monotonic_layout_is_a_line_for_linear_data() {
        // 100, 110, 120, 130 lie exactly on f(x) = 100 + 10x, so every delta is
        // zero and only the header is written: zig-zag vLong of 100, the float
        // bits of 10.0, then a zero width.
        let mut writer = MonotonicBlockPackedWriter::new(MIN_BLOCK_SIZE).unwrap();
        for value in [100i64, 110, 120, 130] {
            writer.add(value).unwrap();
        }
        assert_eq!(
            writer.finish().unwrap(),
            vec![0xC8, 0x01, 0x00, 0x00, 0x20, 0x41, 0x00]
        );
    }

    #[test]
    fn monotonic_roundtrips_across_block_sizes() {
        for block_size in [MIN_BLOCK_SIZE, 128, 4096] {
            for count in [0usize, 1, 2, 63, 64, 65, 500] {
                // A plain arithmetic progression.
                let linear: Vec<i64> = (0..count).map(|i| 1000 + 7 * i as i64).collect();
                // A progression whose step grows, so the line never fits.
                let mut curved = Vec::with_capacity(count);
                let mut value = 5i64;
                for i in 0..count {
                    value += i as i64 * i as i64;
                    curved.push(value);
                }
                // A constant run.
                let flat = vec![42i64; count];

                for values in [linear, curved, flat] {
                    let mut writer = MonotonicBlockPackedWriter::new(block_size).unwrap();
                    for &value in &values {
                        writer.add(value).unwrap();
                    }
                    assert_eq!(writer.ord(), count as u64);
                    let bytes = writer.finish().unwrap();
                    let reader =
                        MonotonicBlockPackedReader::new(&bytes, block_size, count as u64).unwrap();
                    for (i, &expected) in values.iter().enumerate() {
                        assert_eq!(
                            reader.get(i as u64).unwrap(),
                            expected,
                            "block {block_size}, count {count}, index {i}"
                        );
                    }
                    assert!(reader.get(count as u64).is_err());
                }
            }
        }
    }

    #[test]
    fn monotonic_reader_rejects_bad_input() {
        assert!(MonotonicBlockPackedWriter::new(63).is_err());
        assert!(MonotonicBlockPackedReader::new(&[], 63, 0).is_err());
        let empty = MonotonicBlockPackedReader::new(&[], MIN_BLOCK_SIZE, 0).unwrap();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);

        // A width above 64 is corrupt.
        let mut bytes = Vec::new();
        write_block_vlong(&mut bytes, 0);
        bytes.extend_from_slice(&0f32.to_le_bytes());
        write_vint(&mut bytes, 65);
        assert!(MonotonicBlockPackedReader::new(&bytes, MIN_BLOCK_SIZE, 1).is_err());
    }

    #[test]
    fn rejects_bad_usage() {
        assert!(BlockPackedWriter::new(63).is_err());
        assert!(BlockPackedWriter::new(96).is_err());
        assert!(BlockPackedWriter::new(MAX_BLOCK_SIZE * 2).is_err());
        assert!(BlockPackedReaderIterator::new(&[], 0, 0).is_err());
        assert!(BlockPackedReader::new(&[], 100, 0).is_err());
        // A token promising more than 64 bits is corrupt.
        let mut corrupt = BlockPackedReaderIterator::new(&[0x82], MIN_BLOCK_SIZE, 1).unwrap();
        assert!(corrupt.next_value().is_err());
    }
}
