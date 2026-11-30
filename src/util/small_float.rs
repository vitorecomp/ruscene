//! Floating point numbers smaller than 32 bits.
//!
//! A faithful port of Lucene's `org.apache.lucene.util.SmallFloat`. Values are
//! quantized so that ordered inputs stay ordered after encoding, which is what
//! norms and byte-boost encodings rely on.
//!
//! Lucene returns a Java `byte` (signed); here the encodings are returned as
//! [`u8`], which carries the **same bit pattern** — Lucene's `-1` overflow
//! sentinel is `255` here, and `byte_to_float` accepts the same bit pattern.

/// `long_to_int4(i32::MAX)`, the largest value [`long_to_int4`] returns.
const MAX_INT4: i32 = 231;

/// Values below this encode as themselves in a byte.
const NUM_FREE_VALUES: i32 = 255 - MAX_INT4;

/// Converts a 32 bit float to an 8 bit float.
///
/// Values less than zero map to zero; values are truncated to the nearest 8 bit
/// value; values between zero and the smallest representable value round up.
///
/// `num_mantissa_bits` is the number of mantissa bits kept in the byte (the
/// rest go to the exponent); `zero_exp` is the zero-point of the exponent range.
/// The `255` result is Lucene's overflow sentinel (its signed `-1`).
///
/// # Panics
///
/// Panics if `num_mantissa_bits` is not in `1..=24`.
pub fn float_to_byte(f: f32, num_mantissa_bits: i32, zero_exp: i32) -> u8 {
    assert!(
        (1..=24).contains(&num_mantissa_bits),
        "num_mantissa_bits must be in 1..=24, got {num_mantissa_bits}"
    );
    // Adjustment from a float zero exponent to our zero exponent, shifted over
    // to our exponent position.
    let fzero = (63 - zero_exp) << num_mantissa_bits;
    let bits = f.to_bits() as i32;
    let smallfloat = bits >> (24 - num_mantissa_bits);
    if smallfloat <= fzero {
        // Negative numbers and zero both map to the 0 byte; an underflow maps
        // to the smallest non-zero value.
        u8::from(bits > 0)
    } else if smallfloat >= fzero + 0x100 {
        // Overflow maps to the largest number.
        255
    } else {
        (smallfloat - fzero) as u8
    }
}

/// Converts an 8 bit float back to a 32 bit float.
///
/// The overflow sentinel (`255`) does not round-trip: decoding it yields an
/// arbitrary finite value, exactly as in Lucene.
///
/// # Panics
///
/// Panics if `num_mantissa_bits` is not in `1..=24`.
pub fn byte_to_float(b: u8, num_mantissa_bits: i32, zero_exp: i32) -> f32 {
    assert!(
        (1..=24).contains(&num_mantissa_bits),
        "num_mantissa_bits must be in 1..=24, got {num_mantissa_bits}"
    );
    if b == 0 {
        return 0.0;
    }
    let bits = (i32::from(b) << (24 - num_mantissa_bits)) + ((63 - zero_exp) << 24);
    f32::from_bits(bits as u32)
}

/// [`float_to_byte`] with `num_mantissa_bits = 3`, `zero_exp = 15`.
///
/// Smallest non-zero value `5.820766e-10`; largest value `7.5161928e9`;
/// epsilon `0.125`.
pub fn float_to_byte315(f: f32) -> u8 {
    float_to_byte(f, 3, 15)
}

/// [`byte_to_float`] with `num_mantissa_bits = 3`, `zero_exp = 15`.
pub fn byte315_to_float(b: u8) -> f32 {
    byte_to_float(b, 3, 15)
}

/// Float-like encoding for positive longs that preserves ordering with four
/// significant bits.
///
/// # Panics
///
/// Panics if `i` is negative, matching Lucene's `IllegalArgumentException`.
pub fn long_to_int4(i: i64) -> i32 {
    assert!(i >= 0, "only supports positive values, got {i}");
    let num_bits = 64 - i.leading_zeros() as i32;
    if num_bits < 4 {
        // Subnormal value.
        i as i32
    } else {
        // Normal value.
        let shift = num_bits - 4;
        // Keep the four most significant bits, clearing the implicit leading one.
        let mut encoded = (i >> shift) as i32;
        encoded &= 0x07;
        // Encode the shift, adding one because zero is reserved for subnormals.
        encoded |= (shift + 1) << 3;
        encoded
    }
}

/// Decodes a value produced by [`long_to_int4`].
pub fn int4_to_long(i: i32) -> i64 {
    let bits = i64::from(i & 0x07);
    let shift = (i >> 3) - 1;
    if shift == -1 {
        // Subnormal value.
        bits
    } else {
        // Normal value.
        (bits | 0x08) << shift
    }
}

/// Encodes a non-negative integer into a byte, preserving order with four
/// significant bits while encoding low values exactly.
///
/// # Panics
///
/// Panics if `i` is negative, matching Lucene's `IllegalArgumentException`.
pub fn int_to_byte4(i: i32) -> u8 {
    assert!(i >= 0, "only supports positive values, got {i}");
    if i < NUM_FREE_VALUES {
        i as u8
    } else {
        (NUM_FREE_VALUES + long_to_int4(i64::from(i) - i64::from(NUM_FREE_VALUES))) as u8
    }
}

/// Decodes a value produced by [`int_to_byte4`].
pub fn byte4_to_int(b: u8) -> i32 {
    let i = i32::from(b);
    if i < NUM_FREE_VALUES {
        i
    } else {
        NUM_FREE_VALUES + int4_to_long(i - NUM_FREE_VALUES) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte315_known_values() {
        assert_eq!(byte315_to_float(0), 0.0);
        assert_eq!(float_to_byte315(0.0), 0);
        // Negative values and zero both map to the 0 byte.
        assert_eq!(float_to_byte315(-3.5), 0);
        // 1.0 is a fixed point of the 3-bit encoding.
        assert_eq!(float_to_byte315(1.0), 124);
        assert_eq!(byte315_to_float(124), 1.0);
        // Overflow maps to the sentinel (Lucene's `(byte) -1`).
        assert_eq!(float_to_byte315(f32::MAX), 255);
        // Any positive value below the smallest representable maps to 1.
        assert_eq!(float_to_byte315(f32::MIN_POSITIVE), 1);
    }

    #[test]
    fn byte315_round_trips_within_epsilon() {
        for &f in &[
            0.5f32, 1.0, 2.0, 3.0, 10.0, 100.0, 1000.0, 1.0e6, 1.0e9, 5.82e-10,
        ] {
            let back = byte315_to_float(float_to_byte315(f));
            let tolerance = f * 0.125 + f32::MIN_POSITIVE;
            assert!(
                (back - f).abs() <= tolerance,
                "f={f} encoded={} back={back}",
                float_to_byte315(f)
            );
        }
    }

    #[test]
    fn byte4_bit_pattern_matches_lucene() {
        // Lucene's `floatToByte(1.0, 4, 15)` is the signed byte `-8`, i.e. the
        // bit pattern `248`.
        assert_eq!(float_to_byte(1.0, 4, 15), 248);
        assert_eq!(byte_to_float(248, 4, 15), 1.0);
        // The generic form agrees with the specialized one.
        assert_eq!(float_to_byte(1.0, 4, 15) as i8, -8);
    }

    #[test]
    fn float_to_byte_is_monotonic() {
        let mut previous = 0u8;
        let mut f = 1.0e-2f32;
        while f < 1.0e8 {
            let encoded = float_to_byte315(f);
            assert!(encoded >= previous, "f={f} encoded={encoded}");
            previous = encoded;
            f *= 1.1;
        }
    }

    #[test]
    fn int4_round_trips_small_values_exactly() {
        for i in 0..=15i64 {
            assert_eq!(int4_to_long(long_to_int4(i)), i, "i={i}");
        }
        assert_eq!(long_to_int4(0), 0);
        assert_eq!(int4_to_long(0), 0);
    }

    #[test]
    fn int4_is_monotonic_and_bounded() {
        assert_eq!(long_to_int4(i64::from(i32::MAX)), MAX_INT4);
        let mut previous = -1i32;
        for shift in 0..=31u32 {
            let encoded = long_to_int4(1i64 << shift);
            assert!(encoded > previous, "shift={shift} encoded={encoded}");
            previous = encoded;
        }
    }

    #[test]
    fn byte4_round_trips_low_values_exactly() {
        for i in 0..NUM_FREE_VALUES {
            assert_eq!(byte4_to_int(int_to_byte4(i)), i, "i={i}");
        }
        // The whole byte range is used at the top end.
        assert_eq!(int_to_byte4(i32::MAX), 255);
    }

    #[test]
    fn byte4_is_monotonic() {
        let mut previous = 0u8;
        let mut i = 0i32;
        while i < i32::MAX / 2 {
            let encoded = int_to_byte4(i);
            assert!(encoded >= previous, "i={i} encoded={encoded}");
            previous = encoded;
            i = i.saturating_mul(2).saturating_add(1);
        }
    }
}
