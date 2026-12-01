//! Monotonic integer sequences, Lucene's `DirectMonotonicWriter`/`Reader`.
//!
//! Lucene keeps these in `org.apache.lucene.util.packed`; the port splits them
//! into their own module because they sit on top of [`DirectWriter`] and
//! [`DirectReader`] rather than beside them.
//!
//! A monotonically non-decreasing sequence is split into blocks of
//! `2^block_shift` values. Each block records its first offset (`min`), the
//! average step between its values (`avg_inc` as a `float`) and the residuals
//! from the straight line `min + avg_inc * i`, bit-packed with
//! [`DirectWriter`]. Sorted numeric doc values, term ordinals and points
//! ordinates are all monotonic, so this makes them cheap to read at random.

use crate::error::{Error, Result};

use super::packed::{DirectReader, DirectWriter};

/// Little-endian encoders for the metadata stream.
fn write_long(out: &mut Vec<u8>, value: i64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_int(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// A cursor over the metadata stream, decoding little-endian values.
struct MetaInput<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> MetaInput<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        MetaInput { bytes, position: 0 }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self.position + count;
        let slice = self
            .bytes
            .get(self.position..end)
            .ok_or_else(|| Error::corrupt("truncated direct-monotonic metadata"))?;
        self.position = end;
        Ok(slice)
    }

    fn read_long(&mut self) -> Result<i64> {
        let bytes: [u8; 8] = self.take(8)?.try_into().unwrap();
        Ok(i64::from_le_bytes(bytes))
    }

    fn read_int(&mut self) -> Result<i32> {
        let bytes: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(i32::from_le_bytes(bytes))
    }

    fn read_byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
}

/// Writes monotonically non-decreasing sequences of `i64`.
///
/// Metadata (one fixed-size record per block) goes to one buffer and the packed
/// residuals to another, exactly as Lucene writes to its `metaOut`/`dataOut`.
/// Build with [`DirectMonotonicWriter::new`], [`add`](DirectMonotonicWriter::add)
/// each value in order, then [`finish`](DirectMonotonicWriter::finish).
#[derive(Clone, Debug)]
pub struct DirectMonotonicWriter {
    meta: Vec<u8>,
    data: Vec<u8>,
    num_values: u64,
    block_shift: u32,
    buffer: Vec<i64>,
    buffer_size: usize,
    count: u64,
    previous: i64,
}

impl DirectMonotonicWriter {
    /// The smallest accepted `block_shift`.
    pub const MIN_BLOCK_SHIFT: u32 = 2;
    /// The largest accepted `block_shift`.
    pub const MAX_BLOCK_SHIFT: u32 = 22;

    /// Creates a writer for exactly `num_values` values in blocks of
    /// `2^block_shift`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if `block_shift` is outside
    /// [`MIN_BLOCK_SHIFT`](Self::MIN_BLOCK_SHIFT)..=[`MAX_BLOCK_SHIFT`](Self::MAX_BLOCK_SHIFT).
    pub fn new(num_values: u64, block_shift: u32) -> Result<Self> {
        if !(Self::MIN_BLOCK_SHIFT..=Self::MAX_BLOCK_SHIFT).contains(&block_shift) {
            return Err(Error::illegal_argument(format!(
                "blockShift must be in [{}-{}], got {block_shift}",
                Self::MIN_BLOCK_SHIFT,
                Self::MAX_BLOCK_SHIFT
            )));
        }
        let block_size = 1usize << block_shift;
        let capacity = num_values.min(block_size as u64) as usize;
        Ok(DirectMonotonicWriter {
            meta: Vec::new(),
            data: Vec::new(),
            num_values,
            block_shift,
            buffer: vec![0i64; capacity],
            buffer_size: 0,
            count: 0,
            previous: i64::MIN,
        })
    }

    /// The block size in values.
    pub fn block_size(&self) -> usize {
        1usize << self.block_shift
    }

    /// Appends the next value, which must not be smaller than the previous one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if `value` is smaller than the value
    /// added before it.
    pub fn add(&mut self, value: i64) -> Result<()> {
        if value < self.previous {
            return Err(Error::illegal_argument(format!(
                "monotonic values out of order: {} then {value}",
                self.previous
            )));
        }
        if self.buffer_size == self.buffer.len() {
            self.flush();
        }
        self.buffer[self.buffer_size] = value;
        self.buffer_size += 1;
        self.previous = value;
        self.count += 1;
        Ok(())
    }

    /// Encodes the buffered block into `meta` and `data`.
    fn flush(&mut self) {
        let size = self.buffer_size;
        let denominator = (size - 1).max(1) as f64;
        let avg_inc = ((self.buffer[size - 1] - self.buffer[0]) as f64 / denominator) as f32;

        let mut min = i64::MAX;
        for i in 0..size {
            let expected = (avg_inc * i as f32) as i64;
            let residual = self.buffer[i].wrapping_sub(expected);
            self.buffer[i] = residual;
            min = min.min(residual);
        }

        let mut max_delta = 0i64;
        for residual in &mut self.buffer[..size] {
            *residual = residual.wrapping_sub(min);
            // `|` rather than `max` so an overflowed residual still lights the
            // high bits, as Lucene notes.
            max_delta |= *residual;
        }

        write_long(&mut self.meta, min);
        write_int(&mut self.meta, avg_inc.to_bits() as i32);
        write_long(&mut self.meta, self.data.len() as i64);
        if max_delta == 0 {
            self.meta.push(0);
        } else {
            let bits_required = DirectWriter::bits_required(max_delta as u64);
            let mut writer = DirectWriter::new(size as u64, bits_required)
                .expect("bits_required returns a supported width");
            for &residual in &self.buffer[..size] {
                writer
                    .add(residual as u64)
                    .expect("buffer length matches the promised count");
            }
            let bytes = writer
                .finish()
                .expect("buffer length matches the promised count");
            self.data.extend_from_slice(&bytes);
            self.meta.push(bits_required as u8);
        }
        self.buffer_size = 0;
    }

    /// Flushes the final block and returns `(meta, data)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if a different number of values was
    /// added than promised to [`new`](DirectMonotonicWriter::new).
    pub fn finish(mut self) -> Result<(Vec<u8>, Vec<u8>)> {
        if self.count != self.num_values {
            return Err(Error::illegal_argument(format!(
                "expected {} values, got {}",
                self.num_values, self.count
            )));
        }
        if self.buffer_size > 0 {
            self.flush();
        }
        Ok((self.meta, self.data))
    }
}

/// In-memory metadata needed to read a monotonic sequence, Lucene's
/// `DirectMonotonicReader.Meta`.
#[derive(Clone, Debug)]
pub struct DirectMonotonicMeta {
    block_shift: u32,
    num_blocks: usize,
    mins: Vec<i64>,
    avgs: Vec<f32>,
    bpvs: Vec<u8>,
    offsets: Vec<u64>,
}

impl DirectMonotonicMeta {
    /// Loads the metadata for `num_values` values written with `block_shift`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an out-of-range `block_shift` and
    /// [`Error::Corrupt`] if `meta` ends early.
    pub fn load(meta: &[u8], num_values: u64, block_shift: u32) -> Result<Self> {
        if !(DirectMonotonicWriter::MIN_BLOCK_SHIFT..=DirectMonotonicWriter::MAX_BLOCK_SHIFT)
            .contains(&block_shift)
        {
            return Err(Error::illegal_argument(format!(
                "blockShift must be in [{}-{}], got {block_shift}",
                DirectMonotonicWriter::MIN_BLOCK_SHIFT,
                DirectMonotonicWriter::MAX_BLOCK_SHIFT
            )));
        }
        let num_blocks = if num_values == 0 {
            0
        } else {
            ((num_values - 1) >> block_shift) + 1
        } as usize;

        let mut input = MetaInput::new(meta);
        let mut mins = Vec::with_capacity(num_blocks);
        let mut avgs = Vec::with_capacity(num_blocks);
        let mut bpvs = Vec::with_capacity(num_blocks);
        let mut offsets = Vec::with_capacity(num_blocks);
        let mut all_zero = true;
        for _ in 0..num_blocks {
            let min = input.read_long()?;
            let avg = input.read_int()?;
            let offset = input.read_long()?;
            let bpv = input.read_byte()?;
            mins.push(min);
            avgs.push(f32::from_bits(avg as u32));
            offsets.push(offset as u64);
            bpvs.push(bpv);
            all_zero = all_zero && min == 0 && avg == 0 && bpv == 0;
        }

        if all_zero {
            // One block reading zeros for any index, as Lucene does to save heap.
            return Ok(DirectMonotonicMeta {
                block_shift: 63,
                num_blocks: 1,
                mins: vec![0],
                avgs: vec![0.0],
                bpvs: vec![0],
                offsets: vec![0],
            });
        }
        Ok(DirectMonotonicMeta {
            block_shift,
            num_blocks,
            mins,
            avgs,
            bpvs,
            offsets,
        })
    }

    /// The block size, expressed as a shift.
    pub fn block_shift(&self) -> u32 {
        self.block_shift
    }

    /// How many blocks the sequence spans.
    pub fn num_blocks(&self) -> usize {
        self.num_blocks
    }
}

/// Reads values written by [`DirectMonotonicWriter`].
#[derive(Clone, Debug)]
pub struct DirectMonotonicReader<'a> {
    meta: DirectMonotonicMeta,
    // `None` where the block's bit width is zero, i.e. a straight line.
    readers: Vec<Option<DirectReader<'a>>>,
}

impl<'a> DirectMonotonicReader<'a> {
    /// Creates a reader over a decoded [`DirectMonotonicMeta`] and its data.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if the metadata names a bit width
    /// [`DirectReader`] does not support.
    pub fn new(meta: DirectMonotonicMeta, data: &'a [u8]) -> Result<Self> {
        let mut readers = Vec::with_capacity(meta.num_blocks);
        for block in 0..meta.num_blocks {
            let bpv = meta.bpvs[block];
            if bpv == 0 {
                readers.push(None);
            } else {
                let offset = meta.offsets[block] as usize;
                readers.push(Some(DirectReader::with_offset(
                    data,
                    u32::from(bpv),
                    offset,
                )?));
            }
        }
        Ok(DirectMonotonicReader { meta, readers })
    }

    /// The block size, expressed as a shift.
    pub fn block_shift(&self) -> u32 {
        self.meta.block_shift
    }

    /// Decodes the value at `index`.
    pub fn get(&self, index: u64) -> i64 {
        let block = (index >> self.meta.block_shift) as usize;
        let block_index = index & ((1u64 << self.meta.block_shift) - 1);
        let delta = match &self.readers[block] {
            Some(reader) => reader.get(block_index),
            None => 0,
        };
        self.meta.mins[block] + (self.meta.avgs[block] * block_index as f32) as i64 + delta as i64
    }

    /// The inclusive lower and upper bounds of the value at `index`, without
    /// touching the packed residuals.
    ///
    /// Lucene's `getBounds`: a quick estimate used to skip `get` during a binary
    /// search. `None` means the bounds overflow and cannot be trusted.
    fn bounds(&self, index: u64) -> Option<(i64, i64)> {
        let block = (index >> self.meta.block_shift) as usize;
        let block_index = index & ((1u64 << self.meta.block_shift) - 1);
        let lower = self.meta.mins[block] + (self.meta.avgs[block] * block_index as f32) as i64;
        let bpv = self.meta.bpvs[block];
        if bpv == 64 {
            return None;
        }
        let upper = lower + (1i64 << bpv) - 1;
        if upper < lower {
            None
        } else {
            Some((lower, upper))
        }
    }

    /// Returns the index of `key` in `from..to`, or `-1 - insertion_point` if
    /// it is absent, like `slice::binary_search`.
    ///
    /// Uses [`bounds`](Self::bounds) to skip block reads while the estimate is
    /// conclusive, mirroring Lucene's `binarySearch`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] if `from > to`.
    pub fn binary_search(&self, from: u64, to: u64, key: i64) -> Result<i64> {
        if from > to {
            return Err(Error::illegal_argument(format!(
                "fromIndex={from} is greater than toIndex={to}"
            )));
        }
        // `to` is exclusive; an empty range cannot match.
        if to <= from {
            return Ok(-1 - from as i64);
        }
        let (mut lo, mut hi) = (from as i64, to as i64 - 1);
        while lo <= hi {
            let mid = (lo + hi) as u64 >> 1;
            match self.bounds(mid) {
                Some((_, upper)) if upper < key => lo = mid as i64 + 1,
                Some((lower, _)) if lower > key => hi = mid as i64 - 1,
                _ => {
                    let mid_val = self.get(mid);
                    if mid_val < key {
                        lo = mid as i64 + 1;
                    } else if mid_val > key {
                        hi = mid as i64 - 1;
                    } else {
                        return Ok(mid as i64);
                    }
                }
            }
        }
        Ok(-1 - lo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encodes `values` and returns their decode.
    fn roundtrip(values: &[i64], block_shift: u32) -> Vec<i64> {
        let mut writer = DirectMonotonicWriter::new(values.len() as u64, block_shift).unwrap();
        for &value in values {
            writer.add(value).unwrap();
        }
        let (meta, data) = writer.finish().unwrap();
        let meta = DirectMonotonicMeta::load(&meta, values.len() as u64, block_shift).unwrap();
        let reader = DirectMonotonicReader::new(meta, &data).unwrap();
        (0..values.len() as u64).map(|i| reader.get(i)).collect()
    }

    #[test]
    fn roundtrips_dense_sequences_across_block_sizes() {
        for block_shift in [
            DirectMonotonicWriter::MIN_BLOCK_SHIFT,
            3,
            6,
            DirectMonotonicWriter::MAX_BLOCK_SHIFT,
        ] {
            let block = 1usize << block_shift;
            // A dense run that folds exactly onto one block, and one that spills
            // into a second block plus a partial third.
            for count in [0usize, 1, 2, block - 1, block, block + 1, 3 * block + 7] {
                let values: Vec<i64> = (0..count).map(|i| (i as i64) * 3 - 5).collect();
                assert_eq!(
                    roundtrip(&values, block_shift),
                    values,
                    "block_shift {block_shift}, count {count}"
                );
            }
        }
    }

    #[test]
    fn roundtrips_flat_and_jumpy_sequences() {
        // All equal: every residual is zero, so the blocks carry no data.
        let flat = vec![7i64; 200];
        assert_eq!(roundtrip(&flat, 4), flat);

        // Steep, then flat, then a step: the average slope never fits exactly,
        // so residuals exercise the packed path.
        let mut jumpy = Vec::new();
        let mut value = 0i64;
        for i in 0..500 {
            value += if i < 200 { 1000 } else { i % 3 } as i64;
            jumpy.push(value);
        }
        assert_eq!(roundtrip(&jumpy, 5), jumpy);

        // Big magnitudes near the i64 extremes stay exact.
        let wide = vec![i64::MIN / 2, 0, i64::MAX / 2];
        assert_eq!(roundtrip(&wide, 2), wide);
    }

    #[test]
    fn all_zero_sequence_uses_one_empty_block() {
        let values = vec![0i64; 1000];
        let mut writer = DirectMonotonicWriter::new(values.len() as u64, 6).unwrap();
        for &value in &values {
            writer.add(value).unwrap();
        }
        let (meta, data) = writer.finish().unwrap();
        assert!(data.is_empty());
        let meta = DirectMonotonicMeta::load(&meta, values.len() as u64, 6).unwrap();
        // The reader collapses an all-zero sequence to a single zero block.
        assert_eq!(meta.block_shift(), 63);
        assert_eq!(meta.num_blocks(), 1);
        let reader = DirectMonotonicReader::new(meta, &data).unwrap();
        assert_eq!(reader.get(0), 0);
        assert_eq!(reader.get(999), 0);
    }

    #[test]
    fn binary_search_finds_and_places_values() {
        let values: Vec<i64> = (0..300).map(|i| i as i64 * 2).collect();
        let mut writer = DirectMonotonicWriter::new(values.len() as u64, 4).unwrap();
        for &value in &values {
            writer.add(value).unwrap();
        }
        let (meta, data) = writer.finish().unwrap();
        let meta = DirectMonotonicMeta::load(&meta, values.len() as u64, 4).unwrap();
        let reader = DirectMonotonicReader::new(meta, &data).unwrap();

        // An exact hit reports its index.
        assert_eq!(reader.binary_search(0, 300, 100).unwrap(), 50);
        // A miss reports `-1 - insertion_point`.
        assert_eq!(reader.binary_search(0, 300, 101).unwrap(), -52);
        assert_eq!(reader.binary_search(0, 300, -1).unwrap(), -1);
        assert_eq!(reader.binary_search(0, 300, 1000).unwrap(), -301);
        // The range is honoured: a value outside it is placed against that range.
        assert_eq!(reader.binary_search(60, 300, 130).unwrap(), 65);
        assert!(reader.binary_search(10, 5, 1).is_err());
    }

    #[test]
    fn writer_rejects_bad_usage() {
        assert!(DirectMonotonicWriter::new(10, 1).is_err());
        assert!(DirectMonotonicWriter::new(10, 23).is_err());

        let mut writer = DirectMonotonicWriter::new(3, 2).unwrap();
        writer.add(5).unwrap();
        assert!(writer.add(4).is_err());

        let writer = DirectMonotonicWriter::new(3, 2).unwrap();
        assert!(writer.finish().is_err());

        assert!(DirectMonotonicMeta::load(&[], 1, 6).is_err());
        assert!(DirectMonotonicMeta::load(&[0u8; 20], 1, 6).is_err());
    }
}
