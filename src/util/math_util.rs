//! Small numeric helpers, Lucene's `MathUtil`.

/// Zig-zag encodes a signed 32 bit integer into an unsigned one.
pub const fn zig_zag_encode_i32(value: i32) -> u32 {
    ((value << 1) ^ (value >> 31)) as u32
}

/// Reverses [`zig_zag_encode_i32`].
pub const fn zig_zag_decode_i32(value: u32) -> i32 {
    ((value >> 1) as i32) ^ -((value & 1) as i32)
}

/// Zig-zag encodes a signed 64 bit integer into an unsigned one.
pub const fn zig_zag_encode_i64(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

/// Reverses [`zig_zag_encode_i64`].
pub const fn zig_zag_decode_i64(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zig_zag_i32_roundtrip() {
        for value in [0, 1, -1, i32::MAX, i32::MIN, 12345, -12345] {
            assert_eq!(zig_zag_decode_i32(zig_zag_encode_i32(value)), value);
        }
    }

    #[test]
    fn zig_zag_i64_roundtrip() {
        for value in [0, 1, -1, i64::MAX, i64::MIN, 1 << 40, -(1 << 40)] {
            assert_eq!(zig_zag_decode_i64(zig_zag_encode_i64(value)), value);
        }
    }

    #[test]
    fn zig_zag_known_values() {
        assert_eq!(zig_zag_encode_i32(0), 0);
        assert_eq!(zig_zag_encode_i32(-1), 1);
        assert_eq!(zig_zag_encode_i32(1), 2);
        assert_eq!(zig_zag_encode_i32(-2), 3);
    }
}
