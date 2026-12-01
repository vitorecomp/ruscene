//! Sorting and selection over slot indices, Lucene's `util.Sorter` family.
//!
//! Lucene's `Sorter` is an abstract class whose subclasses implement
//! [`compare`](Sorter::compare) and [`swap`](Sorter::swap) over integer slot
//! indices; it then lends them insertion sort, heap sort, in-place merge and
//! introspection sort. The port keeps that shape as a trait so a type earns the
//! algorithms by describing how to compare and swap its slots.

use std::cmp::Ordering;

use crate::util::array_util::bits_required;

/// Below this size a range is sorted by binary insertion sort, Lucene's
/// `Sorter.BINARY_SORT_THRESHOLD`.
pub const BINARY_SORT_THRESHOLD: i32 = 20;

/// Below this size [`Sorter::intro_sort`] falls back to insertion sort,
/// Lucene's `Sorter.INSERTION_SORT_THRESHOLD`.
pub const INSERTION_SORT_THRESHOLD: i32 = 16;

/// Below this size [`Sorter::intro_sort`] picks a single median, Lucene's
/// `IntroSorter.SINGLE_MEDIAN_THRESHOLD`.
pub const SINGLE_MEDIAN_THRESHOLD: i32 = 40;

/// Sorts a range of slots, Lucene's `Sorter`.
///
/// Implementors describe the slots; the trait supplies the algorithms.
pub trait Sorter {
    /// Compares the values at slots `i` and `j`.
    fn compare(&mut self, i: i32, j: i32) -> Ordering;

    /// Swaps the values at slots `i` and `j`.
    fn swap(&mut self, i: i32, j: i32);

    /// Captures the pivot value from slot `i`, Lucene's `Sorter.setPivot`.
    ///
    /// The value must be copied, not the slot index: the algorithms swap slots
    /// while the pivot is in use.
    fn set_pivot(&mut self, i: i32);

    /// Compares the captured pivot with the value at slot `j`, Lucene's
    /// `Sorter.comparePivot`.
    fn compare_pivot(&mut self, j: i32) -> Ordering;

    /// Sorts `[from, to)`.
    fn sort(&mut self, from: i32, to: i32);

    /// Panics when `to < from`, Lucene's `Sorter.checkRange`.
    fn check_range(&self, from: i32, to: i32) {
        assert!(
            to >= from,
            "'to' must be >= 'from', got from={from} and to={to}"
        );
    }

    /// Merges the two sorted runs `[from, mid)` and `[mid, to)` in place.
    fn merge_in_place(&mut self, mut from: i32, mid: i32, mut to: i32) {
        if from == mid || mid == to || self.compare(mid - 1, mid) != Ordering::Greater {
            return;
        }
        if to - from == 2 {
            self.swap(mid - 1, mid);
            return;
        }
        while self.compare(from, mid) != Ordering::Greater {
            from += 1;
        }
        while self.compare(mid - 1, to - 1) != Ordering::Greater {
            to -= 1;
        }
        let (first_cut, second_cut, len22);
        if mid - from > to - mid {
            let len11 = (mid - from) >> 1;
            first_cut = from + len11;
            second_cut = self.lower(mid, to, first_cut);
            len22 = second_cut - mid;
        } else {
            len22 = (to - mid) >> 1;
            second_cut = mid + len22;
            first_cut = self.upper(from, mid, second_cut);
        }
        self.rotate(first_cut, mid, second_cut);
        let new_mid = first_cut + len22;
        self.merge_in_place(from, first_cut, new_mid);
        self.merge_in_place(new_mid, second_cut, to);
    }

    /// The first slot in `[from, to)` whose value is not less than slot `val`.
    fn lower(&mut self, mut from: i32, to: i32, val: i32) -> i32 {
        let mut len = to - from;
        while len > 0 {
            let half = len >> 1;
            let mid = from + half;
            if self.compare(mid, val) == Ordering::Less {
                from = mid + 1;
                len = len - half - 1;
            } else {
                len = half;
            }
        }
        from
    }

    /// The first slot in `[from, to)` whose value is greater than slot `val`.
    fn upper(&mut self, mut from: i32, to: i32, val: i32) -> i32 {
        let mut len = to - from;
        while len > 0 {
            let half = len >> 1;
            let mid = from + half;
            if self.compare(val, mid) == Ordering::Less {
                len = half;
            } else {
                from = mid + 1;
                len = len - half - 1;
            }
        }
        from
    }

    /// Like [`lower`](Sorter::lower), but galloping when `val` ends the range.
    fn lower2(&mut self, from: i32, to: i32, val: i32) -> i32 {
        let mut f = to - 1;
        let mut t = to;
        while f > from {
            if self.compare(f, val) == Ordering::Less {
                return self.lower(f, t, val);
            }
            let delta = t - f;
            t = f;
            f -= delta << 1;
        }
        self.lower(from, t, val)
    }

    /// Like [`upper`](Sorter::upper), but galloping when `val` begins the range.
    fn upper2(&mut self, from: i32, to: i32, val: i32) -> i32 {
        let mut f = from;
        let mut t = f + 1;
        while t < to {
            if self.compare(t, val) == Ordering::Greater {
                return self.upper(f, t, val);
            }
            let delta = t - f;
            f = t;
            t += delta << 1;
        }
        self.upper(f, to, val)
    }

    /// Reverses `[from, to)`.
    fn reverse(&mut self, mut from: i32, mut to: i32) {
        to -= 1;
        while from < to {
            self.swap(from, to);
            from += 1;
            to -= 1;
        }
    }

    /// Rotates `[lo, hi)` so `[lo, mid)` follows `[mid, hi)`.
    fn rotate(&mut self, lo: i32, mid: i32, hi: i32) {
        if lo == mid || mid == hi {
            return;
        }
        self.do_rotate(lo, mid, hi);
    }

    /// The body of [`rotate`](Sorter::rotate).
    fn do_rotate(&mut self, lo: i32, mid: i32, hi: i32) {
        if mid - lo == hi - mid {
            // Equal halves: a straight swap of the two blocks.
            let mut lo = lo;
            let mut mid = mid;
            while mid < hi {
                self.swap(lo, mid);
                lo += 1;
                mid += 1;
            }
        } else {
            self.reverse(lo, mid);
            self.reverse(mid, hi);
            self.reverse(lo, hi);
        }
    }

    /// Sorts `[from, to)` with binary insertion sort, Lucene's `Sorter.binarySort`.
    fn binary_sort(&mut self, from: i32, to: i32) {
        self.binary_sort_from(from, to, from + 1);
    }

    /// Sorts `[from, to)` knowing `[from, i)` is already sorted.
    fn binary_sort_from(&mut self, from: i32, to: i32, i: i32) {
        let mut i = i;
        while i < to {
            self.set_pivot(i);
            let mut l = from;
            let mut h = i - 1;
            while l <= h {
                let mid = (l + h) >> 1;
                if self.compare_pivot(mid) == Ordering::Less {
                    h = mid - 1;
                } else {
                    l = mid + 1;
                }
            }
            let mut j = i;
            while j > l {
                self.swap(j - 1, j);
                j -= 1;
            }
            i += 1;
        }
    }

    /// Sorts `[from, to)` with insertion sort, Lucene's `Sorter.insertionSort`.
    fn insertion_sort(&mut self, from: i32, to: i32) {
        let mut i = from + 1;
        while i < to {
            let mut current = i;
            i += 1;
            loop {
                let previous = current - 1;
                if self.compare(previous, current) != Ordering::Greater {
                    break;
                }
                self.swap(previous, current);
                if previous == from {
                    break;
                }
                current = previous;
            }
        }
    }

    /// Sorts `[from, to)` with heap sort, Lucene's `Sorter.heapSort`.
    fn heap_sort(&mut self, from: i32, to: i32) {
        if to - from <= 1 {
            return;
        }
        self.heapify(from, to);
        let mut end = to - 1;
        while end > from {
            self.swap(from, end);
            self.sift_down(from, from, end);
            end -= 1;
        }
    }

    /// Turns `[from, to)` into a max-heap.
    fn heapify(&mut self, from: i32, to: i32) {
        let mut i = heap_parent(from, to - 1);
        while i >= from {
            self.sift_down(i, from, to);
            i -= 1;
        }
    }

    /// Restores the heap property with a sift-down from `i`.
    fn sift_down(&mut self, mut i: i32, from: i32, to: i32) {
        let mut left_child = heap_child(from, i);
        while left_child < to {
            let right_child = left_child + 1;
            if self.compare(i, left_child) == Ordering::Less {
                if right_child < to && self.compare(left_child, right_child) == Ordering::Less {
                    self.swap(i, right_child);
                    i = right_child;
                } else {
                    self.swap(i, left_child);
                    i = left_child;
                }
            } else if right_child < to && self.compare(i, right_child) == Ordering::Less {
                self.swap(i, right_child);
                i = right_child;
            } else {
                break;
            }
            left_child = heap_child(from, i);
        }
    }

    /// Introspective sort, Lucene's `IntroSorter.sort`.
    ///
    /// A three-way quicksort that falls back to heap sort when the recursion
    /// gets too deep, so a hostile input cannot make it quadratic. `compare`,
    /// `set_pivot` and `compare_pivot` must agree on the slot contents.
    fn intro_sort(&mut self, from: i32, to: i32) {
        self.check_range(from, to);
        let size = to - from;
        let max_depth = 2 * (31 - (size as u32).leading_zeros() as i32);
        self.intro_sort_range(from, to, max_depth);
    }

    /// Sorts `[from, to)` with at most `max_depth` levels of recursion left.
    fn intro_sort_range(&mut self, mut from: i32, mut to: i32, mut max_depth: i32) {
        let mut size = to - from;
        while size > INSERTION_SORT_THRESHOLD {
            max_depth -= 1;
            if max_depth < 0 {
                self.heap_sort(from, to);
                return;
            }
            let last = to - 1;
            let mid = (from + last) >> 1;
            let pivot = if size <= SINGLE_MEDIAN_THRESHOLD {
                // Do not use the median of `[from, mid, last]`: it hurts
                // performance on descending input with 3-way partitioning.
                let range = size >> 2;
                self.median(mid - range, mid, mid + range)
            } else {
                // Tukey's ninther.
                let range = size >> 3;
                let double_range = range << 1;
                let median_first = self.median(from, from + range, from + double_range);
                let median_middle = self.median(mid - range, mid, mid + range);
                let median_last = self.median(last - double_range, last - range, last);
                self.median(median_first, median_middle, median_last)
            };

            // Bentley-McIlroy 3-way partitioning.
            self.set_pivot(pivot);
            self.swap(from, pivot);
            let mut i = from;
            let mut j = to;
            let mut p = from + 1;
            let mut q = last;
            let mut left_cmp;
            let mut right_cmp;
            loop {
                loop {
                    i += 1;
                    left_cmp = self.compare_pivot(i);
                    if left_cmp != Ordering::Greater {
                        break;
                    }
                }
                loop {
                    j -= 1;
                    right_cmp = self.compare_pivot(j);
                    if right_cmp != Ordering::Less {
                        break;
                    }
                }
                if i >= j {
                    if i == j && right_cmp == Ordering::Equal {
                        self.swap(i, p);
                    }
                    break;
                }
                self.swap(i, j);
                if right_cmp == Ordering::Equal {
                    self.swap(i, p);
                    p += 1;
                }
                if left_cmp == Ordering::Equal {
                    self.swap(j, q);
                    q -= 1;
                }
            }
            i = j + 1;
            let mut k = from;
            while k < p {
                self.swap(k, j);
                k += 1;
                j -= 1;
            }
            let mut k = last;
            while k > q {
                self.swap(k, i);
                k -= 1;
                i += 1;
            }

            // Recurse into the smaller side, then loop on the larger one.
            if j - from < last - i {
                self.intro_sort_range(from, j + 1, max_depth);
                from = i;
            } else {
                self.intro_sort_range(i, to, max_depth);
                to = j + 1;
            }
            size = to - from;
        }
        self.insertion_sort(from, to);
    }

    /// The slot holding the median of the values at `i`, `j` and `k`.
    fn median(&mut self, i: i32, j: i32, k: i32) -> i32 {
        if self.compare(i, j) == Ordering::Less {
            if self.compare(j, k) != Ordering::Greater {
                return j;
            }
            return if self.compare(i, k) == Ordering::Less {
                k
            } else {
                i
            };
        }
        if self.compare(j, k) == Ordering::Less {
            return j;
        }
        if self.compare(i, k) == Ordering::Less {
            i
        } else {
            k
        }
    }
}

/// The parent of `i` in a heap rooted at `from`, Lucene's `Sorter.heapParent`.
pub const fn heap_parent(from: i32, i: i32) -> i32 {
    ((i - 1 - from) >> 1) + from
}

/// The left child of `i` in a heap rooted at `from`, Lucene's `Sorter.heapChild`.
pub const fn heap_child(from: i32, i: i32) -> i32 {
    ((i - from) << 1) + 1 + from
}

/// The number of buckets in [`LSBRadixSorter`]'s byte histogram.
const HISTOGRAM_SIZE: usize = 256;

/// Ranges shorter than this are insertion sorted by [`LSBRadixSorter`].
const LSB_INSERTION_SORT_THRESHOLD: usize = 30;

/// Sorts `i32`s with a least-significant-byte radix sort, Lucene's
/// `LSBRadixSorter`.
///
/// The values are treated as unsigned `num_bits`-bit integers, so they must be
/// non-negative and less than `2^num_bits`. When the values are clustered in a
/// small part of their range the sorter first subtracts the minimum and sorts
/// the (smaller) differences, which needs fewer passes.
#[derive(Clone, Debug)]
pub struct LSBRadixSorter {
    histogram: [i32; HISTOGRAM_SIZE],
    buffer: Vec<i32>,
}

impl Default for LSBRadixSorter {
    fn default() -> Self {
        LSBRadixSorter {
            histogram: [0; HISTOGRAM_SIZE],
            buffer: Vec::new(),
        }
    }
}

impl LSBRadixSorter {
    /// Creates an empty sorter.
    pub fn new() -> Self {
        LSBRadixSorter::default()
    }

    /// Sorts `values`, treating each as an unsigned `num_bits`-bit integer.
    pub fn sort(&mut self, num_bits: u32, values: &mut [i32]) {
        let len = values.len();
        if len < LSB_INSERTION_SORT_THRESHOLD {
            insertion_sort(values, 0, len);
            return;
        }

        // Values often sit in a small part of their range, so sorting the
        // differences with the minimum can save passes. This only applies
        // while `num_bits < 32`: 32-bit values are unsigned, so the minimum
        // is always zero.
        if num_bits < 32 {
            let passes = num_passes(num_bits);
            let mut min = values[0];
            let mut max = values[0];
            let mut from = 1;
            // The range can only grow, so stop as soon as sorting differences
            // would not save a pass.
            while from < len && num_passes(bits_required((max - min) as u64)) < passes {
                let to = (from + 64).min(len);
                while from < to {
                    let value = values[from];
                    min = min.min(value);
                    max = max.max(value);
                    from += 1;
                }
            }
            let delta_bits = bits_required((max - min) as u64);
            if num_passes(delta_bits) < passes {
                for value in values.iter_mut() {
                    *value -= min;
                }
                self.radix_sort(delta_bits, values);
                for value in values.iter_mut() {
                    *value += min;
                }
                return;
            }
        }

        self.radix_sort(num_bits, values);
    }

    /// Sorts with one radix pass per byte of `num_bits`.
    fn radix_sort(&mut self, num_bits: u32, values: &mut [i32]) {
        let len = values.len();
        self.buffer.resize(len, 0);
        let mut shift = 0;
        while shift < num_bits {
            let dest = &mut self.buffer[..len];
            // The result of the pass lands in `buffer`; swapping brings it into
            // `values`, so `values` always holds the latest pass's output.
            if radix_pass(values, dest, &mut self.histogram, shift) {
                values.swap_with_slice(dest);
            }
            shift += 8;
        }
    }
}

/// The number of byte passes needed for `num_bits`, Lucene's `numPasses`.
fn num_passes(num_bits: u32) -> u32 {
    (num_bits + 7) >> 3
}

/// Sorts `values[from..to]` with insertion sort, Lucene's `insertionSort`.
fn insertion_sort(values: &mut [i32], from: usize, to: usize) {
    for i in (from + 1)..to {
        let value = values[i];
        let mut j = i;
        while j > from && values[j - 1] > value {
            values[j] = values[j - 1];
            j -= 1;
        }
        values[j] = value;
    }
}

/// One least-significant-byte pass. Returns `false` when every value has the
/// same byte at `shift`, in which case nothing moved.
fn radix_pass(
    array: &[i32],
    dest: &mut [i32],
    histogram: &mut [i32; HISTOGRAM_SIZE],
    shift: u32,
) -> bool {
    histogram.fill(0);
    for &value in array.iter() {
        histogram[((value as u32 >> shift) & 0xFF) as usize] += 1;
    }
    if histogram[0] as usize == array.len() {
        return false;
    }
    let mut accum = 0i32;
    for count in histogram.iter_mut() {
        let current = *count;
        *count = accum;
        accum += current;
    }
    for &value in array.iter() {
        let bucket = ((value as u32 >> shift) & 0xFF) as usize;
        dest[histogram[bucket] as usize] = value;
        histogram[bucket] += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A [`Sorter`] over an owned `Vec<i32>`, using the pivot to compare.
    struct VecSorter {
        values: Vec<i32>,
        pivot: i32,
    }

    impl VecSorter {
        fn new(values: Vec<i32>) -> Self {
            VecSorter { values, pivot: 0 }
        }
    }

    impl Sorter for VecSorter {
        fn compare(&mut self, i: i32, j: i32) -> Ordering {
            self.values[i as usize].cmp(&self.values[j as usize])
        }

        fn swap(&mut self, i: i32, j: i32) {
            self.values.swap(i as usize, j as usize);
        }

        fn set_pivot(&mut self, i: i32) {
            // Lucene's contract: copy the value, since slots move under swaps.
            self.pivot = self.values[i as usize];
        }

        fn compare_pivot(&mut self, j: i32) -> Ordering {
            self.pivot.cmp(&self.values[j as usize])
        }

        fn sort(&mut self, from: i32, to: i32) {
            self.intro_sort(from, to);
        }
    }

    /// A small deterministic generator, so the tests do not need a dependency.
    fn pseudo_random(count: usize, modulus: i32, seed: u64) -> Vec<i32> {
        let mut state = seed;
        (0..count)
            .map(|_| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((state >> 33) as i32).rem_euclid(modulus)
            })
            .collect()
    }

    fn sorted(values: &[i32]) -> Vec<i32> {
        let mut expected = values.to_vec();
        expected.sort_unstable();
        expected
    }

    #[test]
    fn intro_sort_matches_the_standard_sort() {
        for size in [2, 5, 16, 17, 39, 40, 41, 100, 257, 1000] {
            let input = pseudo_random(size, 1_000_000, size as u64);
            let mut sorter = VecSorter::new(input.clone());
            sorter.sort(0, size as i32);
            let expected = sorted(&input);
            assert_eq!(sorter.values, expected, "size {size}");
        }
    }

    #[test]
    fn intro_sort_handles_many_duplicates_and_sorted_input() {
        let mut input: Vec<i32> = (0..500).map(|i| i % 3).collect();
        input.extend(0..500);
        input.sort_unstable_by(|a, b| b.cmp(a));

        let mut sorter = VecSorter::new(input.clone());
        sorter.sort(0, input.len() as i32);
        assert_eq!(sorter.values, sorted(&input));
    }

    #[test]
    fn heap_and_insertion_sorts_match() {
        let input = pseudo_random(200, 10_000, 7);
        let mut sorter = VecSorter::new(input.clone());
        sorter.heap_sort(0, 200);
        assert_eq!(sorter.values, sorted(&input));

        let mut sorter = VecSorter::new(input.clone());
        sorter.insertion_sort(0, 200);
        assert_eq!(sorter.values, sorted(&input));

        let mut sorter = VecSorter::new(input.clone());
        sorter.binary_sort(0, 200);
        assert_eq!(sorter.values, sorted(&input));
    }

    #[test]
    fn merge_in_place_joins_two_sorted_runs() {
        let mut values = vec![1, 4, 9, 12, 2, 3, 10, 11];
        let mut sorter = VecSorter::new(values.clone());
        sorter.merge_in_place(0, 4, values.len() as i32);
        values.sort_unstable();
        assert_eq!(sorter.values, values);
    }

    #[test]
    fn lower_and_upper_find_the_boundaries() {
        let mut sorter = VecSorter::new(vec![1, 2, 2, 2, 4, 6]);
        assert_eq!(sorter.lower(0, 6, 0), 0);
        assert_eq!(sorter.lower(0, 6, 1), 1);
        assert_eq!(sorter.upper(0, 6, 1), 4);
        assert_eq!(sorter.upper(0, 6, 5), 6);
        assert_eq!(sorter.lower2(0, 6, 4), 4);
        assert_eq!(sorter.upper2(0, 6, 0), 1);
    }

    #[test]
    fn heap_indices_match_the_array_layout() {
        assert_eq!(heap_child(0, 0), 1);
        assert_eq!(heap_child(0, 1), 3);
        assert_eq!(heap_parent(0, 1), 0);
        assert_eq!(heap_parent(0, 2), 0);
        assert_eq!(heap_parent(0, 3), 1);
    }

    #[test]
    fn lsb_radix_sorter_orders_small_and_large_ranges() {
        let mut sorter = LSBRadixSorter::new();

        // Short ranges take the insertion-sort path.
        let mut small = vec![5, 3, 1, 4, 2];
        sorter.sort(32, &mut small);
        assert_eq!(small, vec![1, 2, 3, 4, 5]);

        // A wide, unstructured range.
        let input = pseudo_random(1000, i32::MAX, 11);
        let mut values = input.clone();
        sorter.sort(31, &mut values);
        assert_eq!(values, sorted(&input));

        // Clustered values take the min-difference shortcut.
        let clustered: Vec<i32> = (0..1000).map(|i| 1_000_000 + (i * 7) % 100).collect();
        let mut values = clustered.clone();
        sorter.sort(31, &mut values);
        assert_eq!(values, sorted(&clustered));

        // Values sharing a byte still sort, exercising the no-op pass.
        let flat: Vec<i32> = (0..64).map(|i| (i % 4) << 8).collect();
        let mut values = flat.clone();
        sorter.sort(31, &mut values);
        assert_eq!(values, sorted(&flat));
    }

    #[test]
    fn bits_required_agrees_with_array_util() {
        assert_eq!(bits_required(0), 0);
        assert_eq!(bits_required(255), 8);
        assert_eq!(num_passes(0), 0);
        assert_eq!(num_passes(8), 1);
        assert_eq!(num_passes(9), 2);
        assert_eq!(num_passes(32), 4);
    }
}
