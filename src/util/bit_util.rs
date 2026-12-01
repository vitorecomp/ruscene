//! Bit manipulation helpers, Lucene's `org.apache.lucene.util.BitUtil`.

/// Population count: the number of set bits in `value`.
pub const fn popcount(value: u64) -> u32 {
    value.count_ones()
}

/// The number of set bits across `words[start..start + len]`.
///
/// # Panics
///
/// Panics when the range exceeds the slice.
pub fn pop_array(words: &[u64], start: usize, len: usize) -> usize {
    words[start..start + len]
        .iter()
        .map(|word| word.count_ones() as usize)
        .sum()
}

/// The smallest power of two greater than or equal to `value` (64-bit).
///
/// Returns `0` when `value` is `0`, matching Lucene's `nextHighestPowerOfTwo`.
pub const fn next_highest_power_of_two(value: u64) -> u64 {
    let mut v = value.wrapping_sub(1);
    v |= v >> 1;
    v |= v >> 2;
    v |= v >> 4;
    v |= v >> 8;
    v |= v >> 16;
    v |= v >> 32;
    v.wrapping_add(1)
}

/// The smallest power of two greater than or equal to `value` (32-bit).
pub const fn next_highest_power_of_two_u32(value: u32) -> u32 {
    let mut v = value.wrapping_sub(1);
    v |= v >> 1;
    v |= v >> 2;
    v |= v >> 4;
    v |= v >> 8;
    v |= v >> 16;
    v.wrapping_add(1)
}

/// Whether `value` is zero or a power of two.
pub const fn is_zero_or_power_of_two(value: u64) -> bool {
    value & value.wrapping_sub(1) == 0
}

/// Magic masks for [`interleave`], Lucene's `BitUtil.MAGIC0`..`MAGIC5`.
const MAGIC0: u64 = 0x5555_5555_5555_5555;
const MAGIC1: u64 = 0x3333_3333_3333_3333;
const MAGIC2: u64 = 0x0F0F_0F0F_0F0F_0F0F;
const MAGIC3: u64 = 0x00FF_00FF_00FF_00FF;
const MAGIC4: u64 = 0x0000_FFFF_0000_FFFF;
const MAGIC5: u64 = 0x0000_0000_FFFF_FFFF;
/// The odd-bit mask, Lucene's `BitUtil.MAGIC6`.
const MAGIC6: u64 = 0xAAAA_AAAA_AAAA_AAAA;

/// Interleaves the bits of two 32-bit values into one 64-bit value, Lucene's
/// `BitUtil.interleave`.
///
/// The bits of `even` go into the even positions and those of `odd` into the
/// odd positions, so that the result is a Morton code.
pub const fn interleave(even: i32, odd: i32) -> u64 {
    let mut v1 = (even as u32) as u64;
    let mut v2 = (odd as u32) as u64;
    v1 = (v1 | (v1 << 16)) & MAGIC4;
    v1 = (v1 | (v1 << 8)) & MAGIC3;
    v1 = (v1 | (v1 << 4)) & MAGIC2;
    v1 = (v1 | (v1 << 2)) & MAGIC1;
    v1 = (v1 | (v1 << 1)) & MAGIC0;
    v2 = (v2 | (v2 << 16)) & MAGIC4;
    v2 = (v2 | (v2 << 8)) & MAGIC3;
    v2 = (v2 | (v2 << 4)) & MAGIC2;
    v2 = (v2 | (v2 << 2)) & MAGIC1;
    v2 = (v2 | (v2 << 1)) & MAGIC0;
    (v2 << 1) | v1
}

/// Extracts the even bits of an interleaved value as a `long`, Lucene's
/// `BitUtil.deinterleave`.
pub const fn deinterleave(bits: u64) -> u64 {
    let mut b = bits & MAGIC0;
    b = (b ^ (b >> 1)) & MAGIC1;
    b = (b ^ (b >> 2)) & MAGIC2;
    b = (b ^ (b >> 4)) & MAGIC3;
    b = (b ^ (b >> 8)) & MAGIC4;
    b = (b ^ (b >> 16)) & MAGIC5;
    b
}

/// Swaps the odd and even bits of `bits`, Lucene's `BitUtil.flipFlop`.
pub const fn flip_flop(bits: u64) -> u64 {
    ((bits & MAGIC6) >> 1) | ((bits & MAGIC0) << 1)
}

/// Zig-zag encodes a signed 32-bit value so small magnitudes stay small.
pub const fn zigzag_encode_i32(value: i32) -> u32 {
    ((value << 1) ^ (value >> 31)) as u32
}

/// Reverses [`zigzag_encode_i32`].
pub const fn zigzag_decode_i32(value: u32) -> i32 {
    ((value >> 1) as i32) ^ -((value & 1) as i32)
}

/// Zig-zag encodes a signed 64-bit value so small magnitudes stay small.
pub const fn zigzag_encode_i64(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

/// Reverses [`zigzag_encode_i64`].
pub const fn zigzag_decode_i64(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popcount_and_pop_array() {
        assert_eq!(popcount(0), 0);
        assert_eq!(popcount(0b1011), 3);
        assert_eq!(pop_array(&[0b1, 0b11, 0b111], 1, 2), 5);
    }

    #[test]
    fn next_highest_power_of_two_rounds_up() {
        assert_eq!(next_highest_power_of_two(1), 1);
        assert_eq!(next_highest_power_of_two(3), 4);
        assert_eq!(next_highest_power_of_two(4), 4);
        assert_eq!(next_highest_power_of_two(5), 8);
        assert_eq!(next_highest_power_of_two_u32(17), 32);
    }

    #[test]
    fn zero_or_power_of_two() {
        assert!(is_zero_or_power_of_two(0));
        assert!(is_zero_or_power_of_two(1));
        assert!(is_zero_or_power_of_two(64));
        assert!(!is_zero_or_power_of_two(6));
    }

    #[test]
    fn interleave_and_deinterleave() {
        // Known values: interleaving 0b1 and 0b1 gives 0b11.
        assert_eq!(interleave(1, 1), 0b11);
        assert_eq!(interleave(0b10, 0b01), 0b110);
        for (even, odd) in [
            (0i32, 0i32),
            (1, 0),
            (-1, 1),
            (i32::MIN, i32::MAX),
            (12345, -6789),
        ] {
            let bits = interleave(even, odd);
            assert_eq!(deinterleave(bits) as u32, even as u32);
            assert_eq!(deinterleave(flip_flop(bits)) as u32, odd as u32);
        }
    }

    #[test]
    fn zigzag_round_trips() {
        for value in [0i32, -1, 1, -2, 2, i32::MIN, i32::MAX] {
            assert_eq!(zigzag_decode_i32(zigzag_encode_i32(value)), value);
        }
        for value in [0i64, -1, 1, -2, 2, i64::MIN, i64::MAX] {
            assert_eq!(zigzag_decode_i64(zigzag_encode_i64(value)), value);
        }
        // Known encodings.
        assert_eq!(zigzag_encode_i32(0), 0);
        assert_eq!(zigzag_encode_i32(-1), 1);
        assert_eq!(zigzag_encode_i32(1), 2);
    }
}
