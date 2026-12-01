//! Reusable cartesian geometry encoding methods, Lucene's `XYEncodingUtils`.
//!
//! A cartesian coordinate is a finite `f32` that is stored as its sortable
//! `i32` form, so that the lexicographic order of the bytes matches the numeric
//! order of the coordinates.

use crate::error::{Error, Result};
use crate::util::numeric::{float_to_sortable_int, sortable_bytes_to_int, sortable_int_to_float};

/// The smallest coordinate value, `-f32::MAX`.
pub const MIN_VAL_INCL: f64 = -(f32::MAX as f64);
/// The largest coordinate value, `f32::MAX`.
pub const MAX_VAL_INCL: f64 = f32::MAX as f64;

/// Validates that `x` is finite, Lucene's `XYEncodingUtils.checkVal`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] for `NaN` and infinities.
pub fn check_val(x: f32) -> Result<f32> {
    if !x.is_finite() {
        return Err(Error::illegal_argument(format!(
            "invalid value {x}; must be between {MIN_VAL_INCL} and {MAX_VAL_INCL}"
        )));
    }
    Ok(x)
}

/// Quantizes a cartesian value into 32 bits, Lucene's `XYEncodingUtils.encode`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `x` is not finite.
pub fn encode(x: f32) -> Result<i32> {
    Ok(float_to_sortable_int(check_val(x)?))
}

/// Turns a value from [`encode`] back into a float, Lucene's
/// `XYEncodingUtils.decode(int)`.
pub fn decode(encoded: i32) -> f32 {
    sortable_int_to_float(encoded)
}

/// Turns a value from a byte array back into a float, Lucene's
/// `XYEncodingUtils.decode(byte[], int)`.
pub fn decode_bytes(src: &[u8], offset: usize) -> f32 {
    decode(sortable_bytes_to_int(&src[offset..]))
}

/// Widens an array of floats to doubles, Lucene's
/// `XYEncodingUtils.floatArrayToDoubleArray`.
pub fn float_array_to_double_array(f: &[f32]) -> Vec<f64> {
    f.iter().map(|value| f64::from(*value)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_round_trips() {
        for value in [-1.5_f32, -0.0, 0.0, 1.5, 1e30] {
            assert_eq!(decode(encode(value).unwrap()), value);
        }
    }

    #[test]
    fn non_finite_values_are_rejected() {
        assert!(encode(f32::NAN).is_err());
        assert!(encode(f32::INFINITY).is_err());
    }

    #[test]
    fn encoded_order_follows_numeric_order() {
        let values = [-10.0, -1.0, 0.0, 1.0, 10.0];
        let encoded: Vec<i32> = values.iter().map(|v| encode(*v).unwrap()).collect();
        assert!(encoded.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn decoding_from_bytes_uses_the_sortable_form() {
        let bytes = crate::util::numeric::float_to_sortable_bytes(2.5);
        assert_eq!(decode_bytes(&bytes, 0), 2.5);
    }

    #[test]
    fn widening_preserves_values() {
        assert_eq!(float_array_to_double_array(&[1.5, -2.25]), vec![1.5, -2.25]);
    }
}
