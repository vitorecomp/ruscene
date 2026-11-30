//! Array growth helpers, Lucene's `ArrayUtil`.

/// Chooses a new length at least `min_target_size` elements long, growing
/// geometrically to amortise reallocation.
///
/// Mirrors Lucene's `ArrayUtil.oversize`, including rounding the result up to a
/// multiple of `bytes_per_element` so that callers can rely on alignment.
pub fn oversize(min_target_size: usize, bytes_per_element: usize) -> usize {
    if min_target_size == 0 {
        return 0;
    }
    let bytes_per_element = bytes_per_element.max(1);
    // Grow by ~1/8, plus a small constant to cover rounding.
    let extra = min_target_size >> 3;
    let new_size = min_target_size.saturating_add(extra);
    // Add 7 so the byte-alignment rounding below never underestimates.
    let bytes = new_size.saturating_add(7);
    let over_size = bytes.div_ceil(bytes_per_element);
    over_size.saturating_mul(bytes_per_element)
}

/// Returns `array` grown to at least `min_size`, padding new slots with clones
/// of `default_value`.
pub fn grow<T: Clone>(array: &[T], min_size: usize, default_value: T) -> Vec<T> {
    if array.len() >= min_size {
        return array.to_vec();
    }
    let new_len = oversize(min_size, std::mem::size_of::<T>());
    let mut result = Vec::with_capacity(new_len);
    result.extend_from_slice(array);
    result.resize(new_len, default_value);
    result
}

/// Returns the number of bits needed to represent `value` as an unsigned int
/// (Lucene's `MathUtil` companion in practice: `PackedInts.bitsRequired`).
pub const fn bits_required(value: u64) -> u32 {
    if value == 0 {
        0
    } else {
        64 - value.leading_zeros()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversize_grows_and_aligns() {
        assert_eq!(oversize(0, 4), 0);
        let grown = oversize(100, 4);
        assert!(grown >= 100);
        assert_eq!(grown % 4, 0);
    }

    #[test]
    fn grow_pads_with_default() {
        let grown = grow(&[1u32, 2, 3], 8, 0);
        assert!(grown.len() >= 8);
        assert_eq!(&grown[..3], &[1, 2, 3]);
        assert!(grown[3..].iter().all(|&v| v == 0));
    }

    #[test]
    fn grow_returns_copy_when_large_enough() {
        assert_eq!(grow(&[1u32, 2], 2, 0), vec![1, 2]);
    }

    #[test]
    fn bits_required_cases() {
        assert_eq!(bits_required(0), 0);
        assert_eq!(bits_required(1), 1);
        assert_eq!(bits_required(255), 8);
        assert_eq!(bits_required(256), 9);
        assert_eq!(bits_required(u64::MAX), 64);
    }
}
