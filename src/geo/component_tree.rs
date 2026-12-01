//! A balanced interval tree of [`Component2D`]s, Lucene's `ComponentTree`.
//!
//! Several shapes are combined into one component by sorting them into a tree
//! that alternately splits on X and Y, so a query can discard whole subtrees
//! instead of testing every shape. Construction takes `O(n log n)`.

#![allow(clippy::too_many_arguments)]

use std::cmp::Ordering;

use crate::index::Relation;

use super::component_2d::{Component2D, WithinRelation};

/// Alternating splits start on X, Lucene's `ComponentTree.ROOT_SPLITX`.
const ROOT_SPLIT_X: bool = false;

/// The size below which the selector picks a single median rather than a
/// median of medians, Lucene's `IntroSorter.SINGLE_MEDIAN_THRESHOLD`.
const SINGLE_MEDIAN_THRESHOLD: usize = 40;

/// A set of shapes presented as one component, Lucene's `ComponentTree`.
pub struct ComponentTree {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    // Internal nodes may not have a consistent bounding box; they are only ever
    // reached from inside this module.
    left: Option<Box<ComponentTree>>,
    right: Option<Box<ComponentTree>>,
    component: Box<dyn Component2D>,
}

impl ComponentTree {
    fn new(component: Box<dyn Component2D>) -> ComponentTree {
        let (min_x, max_x) = (component.min_x(), component.max_x());
        let (min_y, max_y) = (component.min_y(), component.max_y());
        ComponentTree {
            min_x,
            max_x,
            min_y,
            max_y,
            left: None,
            right: None,
            component,
        }
    }

    fn contains_from(&self, x: f64, y: f64, split_x: bool) -> bool {
        if y <= self.max_y && x <= self.max_x {
            if self.component.contains(x, y) {
                return true;
            }
            if let Some(left) = &self.left
                && left.contains_from(x, y, !split_x)
            {
                return true;
            }
            if let Some(right) = &self.right
                && (!split_x && y >= self.component.min_y()
                    || split_x && x >= self.component.min_x())
            {
                return right.contains_from(x, y, !split_x);
            }
        }
        false
    }

    fn intersects_line_from(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        split_x: bool,
    ) -> bool {
        if min_y <= self.max_y && min_x <= self.max_x {
            if self
                .component
                .intersects_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y)
            {
                return true;
            }
            if let Some(left) = &self.left
                && left
                    .intersects_line_from(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, !split_x)
            {
                return true;
            }
            if let Some(right) = &self.right
                && (!split_x && max_y >= self.component.min_y()
                    || split_x && max_x >= self.component.min_x())
            {
                return right.intersects_line_from(
                    min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, !split_x,
                );
            }
        }
        false
    }

    fn intersects_triangle_from(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
        split_x: bool,
    ) -> bool {
        if min_y <= self.max_y && min_x <= self.max_x {
            if self
                .component
                .intersects_triangle(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y)
            {
                return true;
            }
            if let Some(left) = &self.left
                && left.intersects_triangle_from(
                    min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y, !split_x,
                )
            {
                return true;
            }
            if let Some(right) = &self.right
                && (!split_x && max_y >= self.component.min_y()
                    || split_x && max_x >= self.component.min_x())
            {
                return right.intersects_triangle_from(
                    min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y, !split_x,
                );
            }
        }
        false
    }

    fn contains_line_from(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        split_x: bool,
    ) -> bool {
        if min_y <= self.max_y && min_x <= self.max_x {
            if self
                .component
                .contains_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y)
            {
                return true;
            }
            if let Some(left) = &self.left
                && left.contains_line_from(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, !split_x)
            {
                return true;
            }
            if let Some(right) = &self.right
                && (!split_x && max_y >= self.component.min_y()
                    || split_x && max_x >= self.component.min_x())
            {
                return right
                    .contains_line_from(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, !split_x);
            }
        }
        false
    }

    fn contains_triangle_from(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
        split_x: bool,
    ) -> bool {
        if min_y <= self.max_y && min_x <= self.max_x {
            if self
                .component
                .contains_triangle(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y)
            {
                return true;
            }
            if let Some(left) = &self.left
                && left.contains_triangle_from(
                    min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y, !split_x,
                )
            {
                return true;
            }
            if let Some(right) = &self.right
                && (!split_x && max_y >= self.component.min_y()
                    || split_x && max_x >= self.component.min_x())
            {
                return right.contains_triangle_from(
                    min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y, !split_x,
                );
            }
        }
        false
    }

    fn relate_from(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        split_x: bool,
    ) -> Relation {
        if min_y <= self.max_y && min_x <= self.max_x {
            let relation = self.component.relate(min_x, max_x, min_y, max_y);
            if relation != Relation::CellOutsideQuery {
                return relation;
            }
            if let Some(left) = &self.left {
                let relation = left.relate_from(min_x, max_x, min_y, max_y, !split_x);
                if relation != Relation::CellOutsideQuery {
                    return relation;
                }
            }
            if let Some(right) = &self.right
                && (!split_x && max_y >= self.component.min_y()
                    || split_x && max_x >= self.component.min_x())
            {
                return right.relate_from(min_x, max_x, min_y, max_y, !split_x);
            }
        }
        Relation::CellOutsideQuery
    }

    /// Whether `left`/`right` are absent, which the `within_*` methods require.
    fn has_children(&self) -> bool {
        self.left.is_some() || self.right.is_some()
    }
}

impl Component2D for ComponentTree {
    fn min_x(&self) -> f64 {
        self.min_x
    }

    fn max_x(&self) -> f64 {
        self.max_x
    }

    fn min_y(&self) -> f64 {
        self.min_y
    }

    fn max_y(&self) -> f64 {
        self.max_y
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        self.contains_from(x, y, ROOT_SPLIT_X)
    }

    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation {
        self.relate_from(min_x, max_x, min_y, max_y, ROOT_SPLIT_X)
    }

    fn intersects_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
    ) -> bool {
        self.intersects_line_from(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, ROOT_SPLIT_X)
    }

    fn intersects_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
    ) -> bool {
        self.intersects_triangle_from(
            min_x,
            max_x,
            min_y,
            max_y,
            a_x,
            a_y,
            b_x,
            b_y,
            c_x,
            c_y,
            ROOT_SPLIT_X,
        )
    }

    fn contains_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
    ) -> bool {
        self.contains_line_from(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, ROOT_SPLIT_X)
    }

    fn contains_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
    ) -> bool {
        self.contains_triangle_from(
            min_x,
            max_x,
            min_y,
            max_y,
            a_x,
            a_y,
            b_x,
            b_y,
            c_x,
            c_y,
            ROOT_SPLIT_X,
        )
    }

    fn within_point(&self, x: f64, y: f64) -> WithinRelation {
        if self.has_children() {
            panic!("within_point is not supported for shapes with more than one component");
        }
        self.component.within_point(x, y)
    }

    fn within_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        ab: bool,
        b_x: f64,
        b_y: f64,
    ) -> WithinRelation {
        if self.has_children() {
            panic!("within_line is not supported for shapes with more than one component");
        }
        self.component
            .within_line(min_x, max_x, min_y, max_y, a_x, a_y, ab, b_x, b_y)
    }

    fn within_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        ab: bool,
        b_x: f64,
        b_y: f64,
        bc: bool,
        c_x: f64,
        c_y: f64,
        ca: bool,
    ) -> WithinRelation {
        if self.has_children() {
            panic!("within_triangle is not supported for shapes with more than one component");
        }
        self.component.within_triangle(
            min_x, max_x, min_y, max_y, a_x, a_y, ab, b_x, b_y, bc, c_x, c_y, ca,
        )
    }
}

/// Combines `components` into a single component, Lucene's
/// `ComponentTree.create`.
///
/// # Panics
///
/// Panics when `components` is empty; the geometry builders reject an empty set
/// before ever calling this.
pub fn create(components: Vec<Box<dyn Component2D>>) -> Box<dyn Component2D> {
    assert!(!components.is_empty(), "at least one component is required");
    // The root needs a bounding box covering every component, even though the
    // individual nodes do not.
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    for component in &components {
        min_x = min_x.min(component.min_x());
        min_y = min_y.min(component.min_y());
    }

    let mut slots: Vec<Option<Box<dyn Component2D>>> = components.into_iter().map(Some).collect();
    if slots.len() == 1 {
        return slots.pop().expect("checked length").expect("just built");
    }
    let high = slots.len() as isize - 1;
    let mut root = create_tree(&mut slots, 0, high, ROOT_SPLIT_X)
        .expect("a non-empty component set builds a tree");
    root.min_y = root.min_y.min(min_y);
    root.min_x = root.min_x.min(min_x);
    root
}

/// Builds a tree from `slots` over the inclusive range `low..=high`, Lucene's
/// `ComponentTree.createTree`.
fn create_tree(
    slots: &mut [Option<Box<dyn Component2D>>],
    low: isize,
    high: isize,
    split_x: bool,
) -> Option<Box<ComponentTree>> {
    if low > high {
        return None;
    }
    let mid = ((low + high) >> 1) as usize;
    if low < high {
        let compare: &CompareFn = if split_x { &x_compare } else { &y_compare };
        select(slots, low as usize, high as usize + 1, mid, compare);
    }
    let component = slots[mid]
        .take()
        .expect("selecting keeps every slot filled");
    let mut node = Box::new(ComponentTree::new(component));
    node.left = create_tree(slots, low, mid as isize - 1, !split_x);
    node.right = create_tree(slots, mid as isize + 1, high, !split_x);
    if let Some(left) = &node.left {
        node.max_x = node.max_x.max(left.max_x);
        node.max_y = node.max_y.max(left.max_y);
    }
    if let Some(right) = &node.right {
        node.max_x = node.max_x.max(right.max_x);
        node.max_y = node.max_y.max(right.max_y);
    }
    Some(node)
}

/// A comparator over components, Lucene's `Comparator<Component2D>`.
type CompareFn = dyn Fn(&dyn Component2D, &dyn Component2D) -> Ordering;

/// Orders components by their X extent, Lucene's `X_COMPARATOR`.
fn x_compare(a: &dyn Component2D, b: &dyn Component2D) -> Ordering {
    a.min_x()
        .total_cmp(&b.min_x())
        .then_with(|| a.max_x().total_cmp(&b.max_x()))
}

/// Orders components by their Y extent, Lucene's `Y_COMPARATOR`.
fn y_compare(a: &dyn Component2D, b: &dyn Component2D) -> Ordering {
    a.min_y()
        .total_cmp(&b.min_y())
        .then_with(|| a.max_y().total_cmp(&b.max_y()))
}

/// The component at `index`, which the selector always keeps filled.
fn at(arr: &[Option<Box<dyn Component2D>>], index: usize) -> &dyn Component2D {
    arr[index]
        .as_deref()
        .expect("selecting over a filled range")
}

/// Compares the components at two slots.
fn compare_at(
    arr: &[Option<Box<dyn Component2D>>],
    compare: &CompareFn,
    i: usize,
    j: usize,
) -> Ordering {
    compare(at(arr, i), at(arr, j))
}

/// Reorganizes `arr[from..to]` so that the element at `k` lands where it would
/// if the range were sorted, everything before it is less than or equal and
/// everything after it is greater than or equal, Lucene's `ArrayUtil.select`.
///
/// This is the introspective quick select from Lucene's `IntroSelector`, ported
/// faithfully so that the tree it builds is the one Lucene builds. One detail
/// cannot be: Lucene shuffles with a `SplittableRandom` when the recursion
/// depth is exceeded, and this uses a fixed seed so the tree stays reproducible.
fn select(
    arr: &mut [Option<Box<dyn Component2D>>],
    from: usize,
    to: usize,
    k: usize,
    compare: &CompareFn,
) {
    debug_assert!(from <= k && k < to, "select arguments must be ordered");
    let max_depth = (2.0 * ((to - from) as f64).log2()) as i32;
    select_to_depth(arr, from, to, k, max_depth, compare);
}

/// [`select`] with an explicit recursion budget.
fn select_to_depth(
    arr: &mut [Option<Box<dyn Component2D>>],
    from: usize,
    to: usize,
    k: usize,
    mut max_depth: i32,
    compare: &CompareFn,
) {
    // The loop needs at least four entries to be able to skip some boundary
    // tests during the three-way partitioning.
    let (mut from, mut to) = (from, to);
    while to - from > 3 {
        max_depth -= 1;
        if max_depth == -1 {
            // The recursion depth was exceeded: shuffle once and carry on.
            shuffle(arr, from, to);
        }

        // The pivot is a median, or a median of medians for larger ranges.
        let last = to - 1;
        let mid = (from + last) >> 1;
        let size = to - from;
        let pivot = if size <= SINGLE_MEDIAN_THRESHOLD {
            let range = size >> 2;
            median(arr, compare, mid - range, mid, mid + range)
        } else {
            let range = size >> 3;
            let double_range = range << 1;
            let median_first = median(arr, compare, from, from + range, from + double_range);
            let median_middle = median(arr, compare, mid - range, mid, mid + range);
            let median_last = median(arr, compare, last - double_range, last - range, last);
            if k - from < range {
                // `k` is close to `from`: take the lowest median.
                min3(arr, compare, median_first, median_middle, median_last)
            } else if to - k <= range {
                // `k` is close to `to`: take the highest median.
                max3(arr, compare, median_first, median_middle, median_last)
            } else {
                median(arr, compare, median_first, median_middle, median_last)
            }
        };

        // Bentley-McIlroy three-way partitioning. The pivot is parked at `from`
        // and stays there for the whole partition, which is what `pivot_at`
        // tracks.
        swap(arr, from, pivot);
        let pivot_at = from as isize;
        let mut i = from as isize;
        let mut j = to as isize;
        let mut p = from as isize + 1;
        let mut q = last as isize;
        let mut left_cmp;
        let mut right_cmp;
        loop {
            loop {
                i += 1;
                left_cmp = compare_at(arr, compare, pivot_at as usize, i as usize);
                if left_cmp != Ordering::Greater {
                    break;
                }
            }
            loop {
                j -= 1;
                right_cmp = compare_at(arr, compare, pivot_at as usize, j as usize);
                if right_cmp != Ordering::Less {
                    break;
                }
            }
            if i >= j {
                if i == j && right_cmp == Ordering::Equal {
                    swap(arr, i as usize, p as usize);
                }
                break;
            }
            swap(arr, i as usize, j as usize);
            if right_cmp == Ordering::Equal {
                swap(arr, i as usize, p as usize);
                p += 1;
            }
            if left_cmp == Ordering::Equal {
                swap(arr, j as usize, q as usize);
                q -= 1;
            }
        }
        let mut i = j + 1;
        let mut l = from as isize;
        while l < p {
            swap(arr, l as usize, j as usize);
            l += 1;
            j -= 1;
        }
        let mut l = last as isize;
        while l > q {
            swap(arr, l as usize, i as usize);
            l -= 1;
            i += 1;
        }

        // Keep the partition that contains the `k`th element.
        if k as isize <= j {
            to = (j + 1) as usize;
        } else if k as isize >= i {
            from = i as usize;
        } else {
            return;
        }
    }

    // Finish the last tiny range with a specialized sort.
    match to - from {
        2 => {
            if compare_at(arr, compare, from, from + 1) == Ordering::Greater {
                swap(arr, from, from + 1);
            }
        }
        3 => sort3(arr, compare, from),
        _ => {}
    }
}

/// The index of the median of the elements at three slots, Lucene's
/// `IntroSelector.median`.
fn median(
    arr: &[Option<Box<dyn Component2D>>],
    compare: &CompareFn,
    i: usize,
    j: usize,
    k: usize,
) -> usize {
    if compare_at(arr, compare, i, j) == Ordering::Less {
        if compare_at(arr, compare, j, k) != Ordering::Greater {
            return j;
        }
        return if compare_at(arr, compare, i, k) == Ordering::Less {
            k
        } else {
            i
        };
    }
    if compare_at(arr, compare, j, k) != Ordering::Less {
        return j;
    }
    if compare_at(arr, compare, i, k) == Ordering::Less {
        i
    } else {
        k
    }
}

/// The index of the least of the elements at three slots, Lucene's
/// `IntroSelector.min`.
fn min3(
    arr: &[Option<Box<dyn Component2D>>],
    compare: &CompareFn,
    i: usize,
    j: usize,
    k: usize,
) -> usize {
    if compare_at(arr, compare, i, j) != Ordering::Greater {
        return if compare_at(arr, compare, i, k) != Ordering::Greater {
            i
        } else {
            k
        };
    }
    if compare_at(arr, compare, j, k) != Ordering::Greater {
        j
    } else {
        k
    }
}

/// The index of the greatest of the elements at three slots, Lucene's
/// `IntroSelector.max`.
fn max3(
    arr: &[Option<Box<dyn Component2D>>],
    compare: &CompareFn,
    i: usize,
    j: usize,
    k: usize,
) -> usize {
    if compare_at(arr, compare, i, j) != Ordering::Greater {
        return if compare_at(arr, compare, j, k) == Ordering::Less {
            k
        } else {
            j
        };
    }
    if compare_at(arr, compare, i, k) == Ordering::Less {
        k
    } else {
        i
    }
}

/// Sorts the three elements starting at `from`, Lucene's
/// `IntroSelector.sort3`.
fn sort3(arr: &mut [Option<Box<dyn Component2D>>], compare: &CompareFn, from: usize) {
    let mid = from + 1;
    let last = from + 2;
    if compare_at(arr, compare, from, mid) != Ordering::Greater {
        if compare_at(arr, compare, mid, last) == Ordering::Greater {
            swap(arr, mid, last);
            if compare_at(arr, compare, from, mid) == Ordering::Greater {
                swap(arr, from, mid);
            }
        }
    } else if compare_at(arr, compare, mid, last) != Ordering::Less {
        swap(arr, from, last);
    } else {
        swap(arr, from, mid);
        if compare_at(arr, compare, mid, last) == Ordering::Greater {
            swap(arr, mid, last);
        }
    }
}

/// Shuffles `arr[from..to]` with Durstenfeld's algorithm, Lucene's
/// `IntroSelector.shuffle`.
///
/// Lucene seeds this from a `SplittableRandom`, so the order is not
/// reproducible; this uses a fixed seed to keep the port reproducible.
fn shuffle(arr: &mut [Option<Box<dyn Component2D>>], from: usize, to: usize) {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move |bound: usize| {
        // An xorshift step, mapped onto `0..bound`.
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % bound as u64) as usize
    };
    for i in (from + 1..to).rev() {
        let j = from + next(i - from + 1);
        swap(arr, i, j);
    }
}

/// Swaps the components at two slots.
fn swap(arr: &mut [Option<Box<dyn Component2D>>], i: usize, j: usize) {
    arr.swap(i, j);
}
