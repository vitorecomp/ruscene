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
