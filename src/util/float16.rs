//! IEEE-754 binary16 (half precision) conversion.
//!
//! Mirrors Java's `Float.floatToFloat16` / `Float.float16ToFloat`, which Lucene
//! uses for [`VectorEncoding::Float16`](crate::index::VectorEncoding::Float16)
//! vectors. Half values travel as their 16-bit pattern; conversion rounds to
//! nearest, ties to even, exactly as the hardware instruction does.
//!
//! A half has 1 sign bit, 5 exponent bits (bias 15) and 10 mantissa bits.
//! Subnormals span `2^-24` up to just below `2^-14`; the exponent range of what
//! a half can hold without overflowing to infinity is roughly `2^-24` to
//! `65504`.

/// Converts an `f32` to its half-precision bit pattern.
///
/// Rounding is to nearest with ties to even. Values outside the half range
/// overflow to infinity (or underflow to zero); a `NaN` stays a `NaN` with a
/// non-zero mantissa and its sign preserved.
pub fn f32_to_f16_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x007f_ffff;

    if exponent == 0xff {
        if mantissa == 0 {
            return sign | 0x7c00;
        }
        // Narrow the payload, forcing a non-zero mantissa so the result stays a
        // NaN rather than collapsing into infinity.
        let payload = ((mantissa >> 13) as u16) | 1;
        return sign | 0x7c00 | (payload & 0x03ff);
    }

    if exponent == 0 {
        // A normal or subnormal `f32` below `2^-126` is far below the smallest
        // half subnormal, so it rounds to zero.
        return sign;
    }

    let unbiased = exponent - 127;
    if unbiased > 15 {
        return sign | 0x7c00;
    }

    // `1.mantissa` as a 24-bit integer; the value is `implicit * 2^(unbiased-23)`.
    let implicit = mantissa | 0x0080_0000;

    if unbiased >= -14 {
        // Normal half: 1 exponent bit of headroom plus 10 mantissa bits means the
        // fraction is `implicit >> 13`, keeping an implicit leading one.
        let fraction = round_shift(implicit, 13) as u16; // 1024..=2048
        let raw = (((unbiased + 15) as u16) << 10)
            .wrapping_add(fraction)
            .wrapping_sub(1024);
        if raw >= 0x7c00 {
            return sign | 0x7c00;
        }
        sign | raw
    } else {
        // Subnormal half: the value is `implicit * 2^(unbiased-23)` and a half
        // subnormal is `m * 2^-24`, so `m = implicit >> (-unbiased - 1)`.
        let shift = (-unbiased - 1) as u32;
        if shift > 24 {
            return sign;
        }
        // Rounding can push the subnormal up into the smallest normal, whose
        // pattern is exactly `0x0400`.
        let fraction = round_shift(implicit, shift) as u16;
        sign | fraction.min(0x0400)
    }
}

/// Converts a half-precision bit pattern back to `f32`.
pub fn f16_bits_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits >> 15) << 31;
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = u32::from(bits & 0x03ff);

    let f32_bits = if exponent == 0 {
        if mantissa == 0 {
            sign
        } else {
            // Subnormal half: normalize by shifting the leading one into the
            // implicit-bit position, then bias the exponent for `f32`.
            let mut value = mantissa;
            let mut shift = 0i32;
            while value & 0x0400 == 0 {
                value <<= 1;
                shift += 1;
            }
            value &= 0x03ff;
            let exponent32 = (113 - shift) as u32;
            sign | (exponent32 << 23) | (value << 13)
        }
    } else if exponent == 0x1f {
        if mantissa == 0 {
            sign | 0x7f80_0000
        } else {
            sign | 0x7f80_0000 | (mantissa << 13)
        }
    } else {
        sign | (((exponent - 15 + 127) as u32) << 23) | (mantissa << 13)
    };
    f32::from_bits(f32_bits)
}

/// Divides `value` by `2^shift`, rounding to nearest with ties to even.
///
/// # Panics
///
/// Panics if `shift` is `0` or `32` or more.
fn round_shift(value: u32, shift: u32) -> u32 {
    assert!(
        (1..32).contains(&shift),
        "shift must be in 1..32, got {shift}"
    );
    let half = 1u32 << (shift - 1);
    let remainder = value & ((1u32 << shift) - 1);
    let mut quotient = value >> shift;
    if remainder > half || (remainder == half && (quotient & 1) == 1) {
        quotient += 1;
    }
    quotient
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(value: f32) -> f32 {
        f16_bits_to_f32(f32_to_f16_bits(value))
    }

    #[test]
    fn exact_values_round_trip() {
        for value in [0.0f32, 1.0, -1.0, 0.5, 2.0, 4.0, 0.25, 1024.0, 2048.0] {
            let bits = f32_to_f16_bits(value);
            assert_eq!(f16_bits_to_f32(bits), value, "round trip of {value}");
        }
    }

    #[test]
    fn zero_keeps_its_sign() {
        assert_eq!(f32_to_f16_bits(0.0), 0x0000);
        assert_eq!(f32_to_f16_bits(-0.0), 0x8000);
        assert_eq!(f16_bits_to_f32(0x0000), 0.0);
        assert!(f16_bits_to_f32(0x8000).is_sign_negative());
    }

    #[test]
    fn infinities_and_nans_are_encoded() {
        assert_eq!(f32_to_f16_bits(f32::INFINITY), 0x7c00);
        assert_eq!(f32_to_f16_bits(f32::NEG_INFINITY), 0xfc00);
        assert!(f16_bits_to_f32(0x7c00).is_infinite());
        assert!(f16_bits_to_f32(0xfc00).is_sign_negative());

        let nan = f16_bits_to_f32(f32_to_f16_bits(f32::NAN));
        assert!(nan.is_nan());
        // A NaN with a payload keeps at least one mantissa bit set.
        assert_ne!(f32_to_f16_bits(f32::from_bits(0x7f80_0001)) & 0x03ff, 0);
    }

    #[test]
    fn overflow_becomes_infinity() {
        assert_eq!(f32_to_f16_bits(65520.0), 0x7c00);
        assert_eq!(f32_to_f16_bits(f32::MAX), 0x7c00);
        assert_eq!(f32_to_f16_bits(-1.0e30), 0xfc00);
    }

    #[test]
    fn rounding_is_to_nearest_even() {
        // At 2048 the half spacing is 2, so 2049 is exactly halfway between the
        // two neighbours (2048 and 2050); the even mantissa — 2048 — wins.
        assert_eq!(round_trip(2049.0), 2048.0);
        // 2051 is halfway between 2050 and 2052; 2052 has the even mantissa.
        assert_eq!(round_trip(2051.0), 2052.0);
        // 2050 is itself representable, so it is not a tie.
        assert_eq!(round_trip(2050.0), 2050.0);
    }

    #[test]
    fn subnormals_are_representable() {
        // The smallest positive half subnormal is 2^-24.
        assert_eq!(f16_bits_to_f32(0x0001), 2f32.powi(-24));
        assert_eq!(f32_to_f16_bits(2f32.powi(-24)), 0x0001);
        // The largest subnormal, just below the smallest normal.
        assert_eq!(f16_bits_to_f32(0x03ff), 1023.0 * 2f32.powi(-24));
        assert_eq!(f32_to_f16_bits(1023.0 * 2f32.powi(-24)), 0x03ff);
        // Two steps above zero doubles the value.
        assert_eq!(f16_bits_to_f32(0x0002), 2f32.powi(-23));
    }

    #[test]
    fn tiny_values_underflow_to_zero() {
        assert_eq!(f32_to_f16_bits(1.0e-20), 0x0000);
        assert_eq!(f32_to_f16_bits(f32::MIN_POSITIVE), 0x0000);
    }

    #[test]
    fn round_shift_rejects_bad_shifts() {
        let result = std::panic::catch_unwind(|| round_shift(1, 0));
        assert!(result.is_err());
    }
}
