//! Bit-packed integer arrays, a subset of Lucene's `PackedInts`.
//!
//! This is a single, simple encoder rather than Lucene's family of `BulkOperationPacked`
//! variants: values are laid out back to back, most significant bit first, into a
//! dense byte buffer. That is the same bit order Lucene's bulk codecs use, so it
//! is a sound starting point for the codec work. Faster width-specialised
//! encoders can be added behind this API later without changing callers.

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
}
