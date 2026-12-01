//! Sortable numeric encodings, a port of the ordering-relevant subset of
//! Lucene's `org.apache.lucene.util.NumericUtils`.
//!
//! Each integer/float value maps to a fixed-width encoding whose byte-wise
//! (for integers) or signed-integer-wise (for floats) order matches the value's
//! numeric order, so ranges and sorts can be driven by encoded keys.
//!
//! These encodings reproduce Lucene's: the integer forms match
//! `intToSortableBytes`/`longToSortableBytes` (sign-bit XOR + big-endian), and
//! the float transforms match `sortableFloatBits`/`sortableDoubleBits`. The one
//! deliberate divergence is NaN: Lucene canonicalises every NaN through
//! `Float/Double.floatToIntBits` so all NaNs share one key, whereas here each
//! NaN keeps its own sign and payload.

/// Encodes `value` as 4 order-preserving big-endian bytes.
pub fn int_to_sortable_bytes(value: i32) -> [u8; 4] {
    ((value ^ i32::MIN) as u32).to_be_bytes()
}

/// Adds two fixed-width big-endian unsigned numbers, Lucene's
/// `NumericUtils.add`.
///
/// `a` and `b` must be the same length; the sum wraps modulo that width, exactly
/// as Lucene's byte arithmetic does. Used to step an address encoding by one.
pub fn add_be_bytes(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut result = vec![0u8; a.len()];
    let mut carry = 0u16;
    for index in (0..a.len()).rev() {
        let sum = u16::from(a[index]) + u16::from(b[index]) + carry;
        result[index] = sum as u8;
        carry = sum >> 8;
    }
    result
}

/// Subtracts two fixed-width big-endian unsigned numbers, Lucene's
/// `NumericUtils.subtract`.
///
/// `a` and `b` must be the same length; the difference wraps modulo that width.
pub fn subtract_be_bytes(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut result = vec![0u8; a.len()];
    let mut borrow = 0i16;
    for index in (0..a.len()).rev() {
        let difference = i16::from(a[index]) - i16::from(b[index]) - borrow;
        if difference < 0 {
            result[index] = (difference + 256) as u8;
            borrow = 1;
        } else {
            result[index] = difference as u8;
            borrow = 0;
        }
    }
    result
}

/// Reverses [`int_to_sortable_bytes`] over the first four bytes of `bytes`.
///
/// # Panics
///
/// Panics when `bytes` is shorter than four bytes.
pub fn sortable_bytes_to_int(bytes: &[u8]) -> i32 {
    let mut buffer = [0u8; 4];
    buffer.copy_from_slice(&bytes[..4]);
    (u32::from_be_bytes(buffer) as i32) ^ i32::MIN
}

/// Encodes `value` as 8 order-preserving big-endian bytes.
pub fn long_to_sortable_bytes(value: i64) -> [u8; 8] {
    ((value ^ i64::MIN) as u64).to_be_bytes()
}

/// Reverses [`long_to_sortable_bytes`] over the first eight bytes of `bytes`.
///
/// # Panics
///
/// Panics when `bytes` is shorter than eight bytes.
pub fn sortable_bytes_to_long(bytes: &[u8]) -> i64 {
    let mut buffer = [0u8; 8];
    buffer.copy_from_slice(&bytes[..8]);
    (u64::from_be_bytes(buffer) as i64) ^ i64::MIN
}

/// Maps `value` to an `i32` whose signed order matches the `f32` order.
///
/// `-0.0` sorts just below `+0.0`. Unlike Lucene (which canonicalises every NaN
/// through `floatToIntBits`), each NaN here keeps its own sign and payload.
pub fn float_to_sortable_int(value: f32) -> i32 {
    let bits = value.to_bits();
    let mask = if bits & 0x8000_0000 != 0 {
        u32::MAX
    } else {
        0x8000_0000
    };
    ((bits ^ mask) ^ 0x8000_0000) as i32
}

/// Reverses [`float_to_sortable_int`].
pub fn sortable_int_to_float(value: i32) -> f32 {
    let sortable = (value as u32) ^ 0x8000_0000;
    let bits = if sortable & 0x8000_0000 != 0 {
        sortable ^ 0x8000_0000
    } else {
        !sortable
    };
    f32::from_bits(bits)
}

/// Maps `value` to an `i64` whose signed order matches the `f64` order.
pub fn double_to_sortable_long(value: f64) -> i64 {
    let bits = value.to_bits();
    let mask = if bits & 0x8000_0000_0000_0000 != 0 {
        u64::MAX
    } else {
        0x8000_0000_0000_0000
    };
    ((bits ^ mask) ^ 0x8000_0000_0000_0000) as i64
}

/// Reverses [`double_to_sortable_long`].
pub fn sortable_long_to_double(value: i64) -> f64 {
    let sortable = (value as u64) ^ 0x8000_0000_0000_0000;
    let bits = if sortable & 0x8000_0000_0000_0000 != 0 {
        sortable ^ 0x8000_0000_0000_0000
    } else {
        !sortable
    };
    f64::from_bits(bits)
}

/// Encodes `value` as 4 order-preserving big-endian bytes, the width of an
/// [`int_to_sortable_bytes`] field.
pub fn float_to_sortable_bytes(value: f32) -> [u8; 4] {
    int_to_sortable_bytes(float_to_sortable_int(value))
}

/// Reverses [`float_to_sortable_bytes`] over the first four bytes of `bytes`.
///
/// # Panics
///
/// Panics when `bytes` is shorter than four bytes.
pub fn sortable_bytes_to_float(bytes: &[u8]) -> f32 {
    sortable_int_to_float(sortable_bytes_to_int(bytes))
}

/// Encodes `value` as 8 order-preserving big-endian bytes, the width of a
/// [`long_to_sortable_bytes`] field.
pub fn double_to_sortable_bytes(value: f64) -> [u8; 8] {
    long_to_sortable_bytes(double_to_sortable_long(value))
}

/// Reverses [`double_to_sortable_bytes`] over the first eight bytes of `bytes`.
///
/// # Panics
///
/// Panics when `bytes` is shorter than eight bytes.
pub fn sortable_bytes_to_double(bytes: &[u8]) -> f64 {
    sortable_long_to_double(sortable_bytes_to_long(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int_sortable_round_trips() {
        for value in [0i32, 1, -1, 42, -42, i32::MIN, i32::MAX] {
            assert_eq!(sortable_bytes_to_int(&int_to_sortable_bytes(value)), value);
        }
    }

    #[test]
    fn int_sortable_order_matches_value_order() {
        let values = [i32::MIN, -1000, -1, 0, 1, 1000, i32::MAX];
        for pair in values.windows(2) {
            let left = int_to_sortable_bytes(pair[0]);
            let right = int_to_sortable_bytes(pair[1]);
            assert!(left < right, "{pair:?} not ordered");
        }
    }

    #[test]
    fn long_sortable_round_trips_and_orders() {
        for value in [0i64, -1, 7, i64::MIN, i64::MAX] {
            assert_eq!(
                sortable_bytes_to_long(&long_to_sortable_bytes(value)),
                value
            );
        }
        let values = [i64::MIN, -5, 0, 5, i64::MAX];
        for pair in values.windows(2) {
            assert!(long_to_sortable_bytes(pair[0]) < long_to_sortable_bytes(pair[1]));
        }
    }

    #[test]
    fn float_sortable_round_trips_and_orders() {
        for value in [
            0.0f32,
            -0.0,
            1.5,
            -1.5,
            f32::MIN,
            f32::MAX,
            f32::MIN_POSITIVE,
            f32::from_bits(1),
            1e30,
            -1e30,
        ] {
            let encoded = float_to_sortable_int(value);
            let decoded = sortable_int_to_float(encoded);
            assert_eq!(decoded.to_bits(), value.to_bits());
        }
        let values = [f32::NEG_INFINITY, -1.0, -0.0, 0.0, 1.0, f32::INFINITY];
        for pair in values.windows(2) {
            assert!(
                float_to_sortable_int(pair[0]) < float_to_sortable_int(pair[1]),
                "{pair:?} not ordered"
            );
        }
    }

    #[test]
    fn double_sortable_round_trips_and_orders() {
        for value in [
            0.0f64,
            -0.0,
            3.25,
            -3.25,
            f64::MIN,
            f64::MAX,
            f64::from_bits(1),
        ] {
            let encoded = double_to_sortable_long(value);
            assert_eq!(sortable_long_to_double(encoded).to_bits(), value.to_bits());
        }
        let values = [f64::NEG_INFINITY, -2.0, -0.0, 0.0, 2.0, f64::INFINITY];
        for pair in values.windows(2) {
            assert!(double_to_sortable_long(pair[0]) < double_to_sortable_long(pair[1]));
        }
    }

    #[test]
    fn nan_round_trips_keeps_its_payload() {
        for bits in [
            0x7FC0_0000u32,
            0xFFC0_0000,
            0x7F80_0001,
            0xFF80_0001,
            0x7FFF_FFFF,
        ] {
            let value = f32::from_bits(bits);
            let round_tripped = sortable_int_to_float(float_to_sortable_int(value));
            assert_eq!(round_tripped.to_bits(), bits);
        }
        let value = f64::from_bits(0x7FF8_0000_0000_0000);
        let round_tripped = sortable_long_to_double(double_to_sortable_long(value));
        assert_eq!(round_tripped.to_bits(), value.to_bits());
    }

    #[test]
    fn float_sortable_bytes_round_trip_and_order() {
        for value in [0.0f32, -0.0, 1.5, -1.5, f32::MIN, f32::MAX] {
            assert_eq!(
                sortable_bytes_to_float(&float_to_sortable_bytes(value)).to_bits(),
                value.to_bits()
            );
        }
        let values = [f32::NEG_INFINITY, -3.0, 0.0, 3.0, f32::INFINITY];
        for pair in values.windows(2) {
            assert!(float_to_sortable_bytes(pair[0]) < float_to_sortable_bytes(pair[1]));
        }
    }

    #[test]
    fn double_sortable_bytes_round_trip_and_order() {
        for value in [0.0f64, -0.0, 3.25, -3.25, f64::MIN, f64::MAX] {
            assert_eq!(
                sortable_bytes_to_double(&double_to_sortable_bytes(value)).to_bits(),
                value.to_bits()
            );
        }
        let values = [f64::NEG_INFINITY, -3.0, 0.0, 3.0, f64::INFINITY];
        for pair in values.windows(2) {
            assert!(double_to_sortable_bytes(pair[0]) < double_to_sortable_bytes(pair[1]));
        }
    }

    #[test]
    fn byte_arithmetic_carries_and_borrows_across_the_width() {
        let one = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
        // 0x00ff + 1 carries into the next byte.
        assert_eq!(add_be_bytes(&[0, 0xff], &[0, 1]), vec![0x01, 0x00]);
        // The maximum wraps to zero, Lucene's modular semantics.
        let max = [0xffu8; 16];
        assert_eq!(add_be_bytes(&max, &one), vec![0u8; 16]);
        assert_eq!(subtract_be_bytes(&[0, 0], &[0, 1]), vec![0xff, 0xff]);
        // Subtracting one from a value round-trips with adding one.
        let address = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
        let up = add_be_bytes(&address, &one);
        assert_eq!(subtract_be_bytes(&up, &one), address.to_vec());
    }
}
