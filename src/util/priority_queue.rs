//! A bounded priority queue, Lucene's `org.apache.lucene.util.PriorityQueue`.
//!
//! Lucene's `PriorityQueue` keeps at most `max_size` elements and defines an
//! ordering through a `lessThan` comparison. It underpins top-N collection:
//! [`insert_with_overflow`](BoundedPriorityQueue::insert_with_overflow) adds an
//! element and, when the queue is full, hands back the *least* element instead.
//!
//! This port stores the comparison as a closure, which keeps the queue usable
//! with any `T` without a trait bound.

/// The comparison closure stored by a [`BoundedPriorityQueue`].
type LessThan<T> = Box<dyn Fn(&T, &T) -> bool + Send + Sync>;

/// A binary heap that keeps at most `max_size` elements.
///
/// The comparator defines "less than": the queue's top is its least element, so
/// the collection keeps the *greatest* `max_size` elements seen.
pub struct BoundedPriorityQueue<T> {
    heap: Vec<T>,
    max_size: usize,
    less_than: LessThan<T>,
}

impl<T> BoundedPriorityQueue<T> {
    /// Creates a queue holding at most `max_size` elements.
    ///
    /// `less_than` must be a strict total order.
    pub fn new(
        max_size: usize,
        less_than: impl Fn(&T, &T) -> bool + Send + Sync + 'static,
    ) -> Self {
        BoundedPriorityQueue {
            heap: Vec::new(),
            max_size,
            less_than: Box::new(less_than),
        }
    }

    /// The number of elements currently held.
    pub fn size(&self) -> usize {
        self.heap.len()
    }

    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// The configured capacity.
    pub fn max_size(&self) -> usize {
        self.max_size
    }

    /// The least element, if any.
    pub fn top(&self) -> Option<&T> {
        self.heap.first()
    }

    /// Adds `element`, returning the least element if the queue overflowed.
    pub fn insert_with_overflow(&mut self, element: T) -> Option<T> {
        if self.max_size == 0 {
            return Some(element);
        }
        if self.heap.len() < self.max_size {
            self.heap.push(element);
            self.sift_up(self.heap.len() - 1);
            return None;
        }
        // The queue is full: keep `element` only if it beats the current least.
        if (self.less_than)(&element, &self.heap[0]) {
            return Some(element);
        }
        let overflow = std::mem::replace(&mut self.heap[0], element);
        self.sift_down(0);
        Some(overflow)
    }

    /// Removes and returns the least element.
    pub fn pop(&mut self) -> Option<T> {
        let last = self.heap.pop()?;
        if self.heap.is_empty() {
            return Some(last);
        }
        let top = std::mem::replace(&mut self.heap[0], last);
        self.sift_down(0);
        Some(top)
    }

    /// Drains the queue into a vector ordered from least to greatest.
    pub fn into_sorted_vec(mut self) -> Vec<T> {
        let mut sorted = Vec::with_capacity(self.heap.len());
        while let Some(element) = self.pop() {
            sorted.push(element);
        }
        sorted
    }

    /// The heap at rest; the order is not sorted.
    pub fn as_slice(&self) -> &[T] {
        &self.heap
    }

    fn sift_up(&mut self, mut index: usize) {
        while index > 0 {
            let parent = (index - 1) / 2;
            if (self.less_than)(&self.heap[index], &self.heap[parent]) {
                self.heap.swap(index, parent);
                index = parent;
            } else {
                break;
            }
        }
    }

    fn sift_down(&mut self, mut index: usize) {
        let len = self.heap.len();
        loop {
            let left = index * 2 + 1;
            let right = left + 1;
            let mut smallest = index;
            if left < len && (self.less_than)(&self.heap[left], &self.heap[smallest]) {
                smallest = left;
            }
            if right < len && (self.less_than)(&self.heap[right], &self.heap[smallest]) {
                smallest = right;
            }
            if smallest == index {
                break;
            }
            self.heap.swap(index, smallest);
            index = smallest;
        }
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for BoundedPriorityQueue<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BoundedPriorityQueue")
            .field("size", &self.heap.len())
            .field("max_size", &self.max_size)
            .field("heap", &self.heap)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_largest_elements() {
        let mut queue = BoundedPriorityQueue::new(3, |a: &i32, b: &i32| a < b);
        for value in [5, 1, 9, 3, 7, 2] {
            queue.insert_with_overflow(value);
        }
        assert_eq!(queue.size(), 3);
        // The three largest, ordered ascending.
        assert_eq!(queue.into_sorted_vec(), vec![5, 7, 9]);
    }

    #[test]
    fn overflow_returns_the_least_element() {
        let mut queue = BoundedPriorityQueue::new(2, |a: &i32, b: &i32| a < b);
        assert_eq!(queue.insert_with_overflow(3), None);
        assert_eq!(queue.insert_with_overflow(1), None);
        // 2 beats 1, so 1 overflows.
        assert_eq!(queue.insert_with_overflow(2), Some(1));
        assert_eq!(queue.top(), Some(&2));
    }

    #[test]
    fn zero_capacity_overflows_everything() {
        let mut queue = BoundedPriorityQueue::new(0, |a: &i32, b: &i32| a < b);
        assert_eq!(queue.insert_with_overflow(1), Some(1));
        assert!(queue.is_empty());
    }

    #[test]
    fn pop_drains_in_ascending_order() {
        let mut queue = BoundedPriorityQueue::new(10, |a: &i32, b: &i32| a < b);
        for value in [4, 2, 8, 6] {
            queue.insert_with_overflow(value);
        }
        assert_eq!(queue.pop(), Some(2));
        assert_eq!(queue.pop(), Some(4));
        assert_eq!(queue.pop(), Some(6));
        assert_eq!(queue.pop(), Some(8));
        assert_eq!(queue.pop(), None);
    }
}
