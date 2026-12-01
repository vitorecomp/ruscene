//! A circular buffer of reusable instances, Lucene's `org.apache.lucene.util.RollingBuffer`.
//!
//! Client code addresses positions that only ever move forward, one at a time,
//! and may look arbitrarily far ahead. The buffer grows on demand and recycles
//! the instances behind the window once
//! [`free_before`](RollingBuffer::free_before) says they can no longer be
//! reached, so a long token stream keeps reusing the same few instances instead
//! of allocating one per position.
//!
//! Lucene makes `newInstance` abstract; here the factory is
//! [`Default::default`], which is what every instance is anyway — a value that
//! the buffer resets before handing it out again.

use std::fmt;

/// A value the buffer can recycle, Lucene's `RollingBuffer.Resettable`.
pub trait Resettable {
    /// Returns the value to its initial state, ready to be handed out again.
    fn reset(&mut self);
}

/// A forever-growing logical array backed by a circular buffer, Lucene's
/// `RollingBuffer`.
pub struct RollingBuffer<T> {
    buffer: Vec<T>,
    /// The next slot to write to.
    next_write: usize,
    /// The next position to hand out.
    next_pos: usize,
    /// How many valid positions are currently held.
    count: usize,
}

impl<T: Resettable + Default> RollingBuffer<T> {
    /// The initial capacity, Lucene's eight slots.
    pub const DEFAULT_CAPACITY: usize = 8;

    /// Creates an empty buffer with [`DEFAULT_CAPACITY`](Self::DEFAULT_CAPACITY)
    /// slots.
    pub fn new() -> Self {
        RollingBuffer::with_capacity(Self::DEFAULT_CAPACITY)
    }

    /// Creates an empty buffer with at least `capacity` slots.
    pub fn with_capacity(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        RollingBuffer {
            buffer: (0..capacity).map(|_| T::default()).collect(),
            next_write: 0,
            next_pos: 0,
            count: 0,
        }
    }

    /// Resets every live instance and empties the buffer, Lucene's `reset`.
    pub fn reset(&mut self) {
        // Walk back from the last write so every instance that was handed out
        // is reset, wherever the circular buffer has wrapped to.
        let mut next_write = self.next_write as isize - 1;
        let mut count = self.count;
        while count > 0 {
            if next_write < 0 {
                next_write = self.buffer.len() as isize - 1;
            }
            self.buffer[next_write as usize].reset();
            next_write -= 1;
            count -= 1;
        }
        self.next_write = 0;
        self.next_pos = 0;
        self.count = 0;
    }

    /// The instance for absolute position `pos`, Lucene's `get`.
    ///
    /// `pos` may be arbitrarily far ahead of the last lookup; the buffer grows
    /// to cover it. It may not be before the most recent
    /// [`free_before`](Self::free_before).
    ///
    /// # Panics
    ///
    /// Panics when `pos` has already been freed.
    pub fn get(&mut self, pos: usize) -> &mut T {
        while pos >= self.next_pos {
            if self.count == self.buffer.len() {
                self.grow();
            }
            if self.next_write == self.buffer.len() {
                self.next_write = 0;
            }
            self.next_write += 1;
            self.next_pos += 1;
            self.count += 1;
        }
        assert!(
            pos + self.count >= self.next_pos,
            "position {pos} has been freed (next position {}, {}+ live)",
            self.next_pos,
            self.count
        );
        let index = self.index_of(pos);
        &mut self.buffer[index]
    }

    /// The greatest position looked up since the last reset, or `None` when
    /// nothing has been looked up, Lucene's `getMaxPos`.
    pub fn max_pos(&self) -> Option<usize> {
        self.next_pos.checked_sub(1)
    }

    /// How many positions are currently live, Lucene's `getBufferSize`.
    pub fn buffered_size(&self) -> usize {
        self.count
    }

    /// Frees every position before `pos`, Lucene's `freeBefore`.
    ///
    /// The recycled instances are reset, so a later lookup that lands on one
    /// sees a fresh value.
    ///
    /// # Panics
    ///
    /// Panics on the same two conditions Lucene asserts: `pos` ahead of the
    /// next position to be handed out, and `pos` older than the live window
    /// (already freed).
    pub fn free_before(&mut self, pos: usize) {
        assert!(
            pos + self.count >= self.next_pos,
            "cannot free before {pos}: positions before {start} are already freed",
            start = self.next_pos - self.count
        );
        assert!(
            pos <= self.next_pos,
            "cannot free before {pos}: only {next} positions have been used",
            next = self.next_pos
        );
        let to_free = self.count - (self.next_pos - pos);
        let mut index = self.next_write as isize - self.count as isize;
        if index < 0 {
            index += self.buffer.len() as isize;
        }
        for _ in 0..to_free {
            if index as usize == self.buffer.len() {
                index = 0;
            }
            self.buffer[index as usize].reset();
            index += 1;
        }
        self.count -= to_free;
    }

    /// The slot holding `pos`, honouring the circular wrap.
    fn index_of(&self, pos: usize) -> usize {
        let mut index = self.next_write as isize - (self.next_pos - pos) as isize;
        if index < 0 {
            index += self.buffer.len() as isize;
        }
        index as usize
    }

    /// Doubles the buffer, rotating the live entries to the front so the index
    /// arithmetic keeps working, then adds fresh instances at the end.
    fn grow(&mut self) {
        let old_len = self.buffer.len();
        let mut old = std::mem::take(&mut self.buffer);
        // The logical order starts at `next_write`: tail first, then the head.
        let mut rotated: Vec<T> = old.drain(self.next_write..).collect();
        rotated.append(&mut old);
        rotated.resize_with(old_len * 2, T::default);
        self.buffer = rotated;
        // The slot the caller is about to take sits just past the old entries.
        self.next_write = old_len;
    }
}

impl<T: Resettable + Default> Default for RollingBuffer<T> {
    fn default() -> Self {
        RollingBuffer::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for RollingBuffer<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RollingBuffer")
            .field("capacity", &self.buffer.len())
            .field("next_write", &self.next_write)
            .field("next_pos", &self.next_pos)
            .field("count", &self.count)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slot that records the value written to it and whether it was reset.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Slot {
        value: usize,
        resets: usize,
    }

    impl Resettable for Slot {
        fn reset(&mut self) {
            self.value = usize::MAX;
            self.resets += 1;
        }
    }

    #[test]
    fn a_fresh_buffer_has_no_positions() {
        let mut buffer = RollingBuffer::<Slot>::new();
        assert_eq!(buffer.max_pos(), None);
        assert_eq!(buffer.buffered_size(), 0);
        assert_eq!(buffer.get(0).value, 0);
        assert_eq!(buffer.max_pos(), Some(0));
        assert_eq!(buffer.buffered_size(), 1);
    }

    #[test]
    fn looking_ahead_creates_every_position_in_between() {
        let mut buffer = RollingBuffer::<Slot>::new();
        buffer.get(4).value = 4;
        assert_eq!(buffer.max_pos(), Some(4));
        assert_eq!(buffer.buffered_size(), 5);
        // The positions skipped over are live and default-initialised.
        assert_eq!(buffer.get(0).value, 0);
        assert_eq!(buffer.get(4).value, 4);
    }

    #[test]
    fn the_buffer_grows_past_its_capacity() {
        let mut buffer = RollingBuffer::<Slot>::with_capacity(2);
        for pos in 0..9 {
            buffer.get(pos).value = pos;
        }
        assert_eq!(buffer.max_pos(), Some(8));
        assert_eq!(buffer.buffered_size(), 9);
        // Every value survived the growth and rotation.
        for pos in 0..9 {
            assert_eq!(buffer.get(pos).value, pos, "pos={pos}");
        }
    }

    #[test]
    fn freeing_recycles_reset_instances() {
        let mut buffer = RollingBuffer::<Slot>::with_capacity(4);
        for pos in 0..4 {
            buffer.get(pos).value = 100 + pos;
        }
        assert_eq!(buffer.buffered_size(), 4);
        buffer.free_before(4);
        assert_eq!(buffer.buffered_size(), 0);
        // The next lookup lands on a recycled slot, reset to its initial value.
        let slot = buffer.get(4);
        assert_eq!(slot.value, usize::MAX);
        assert!(slot.resets >= 1);
    }

    #[test]
    fn free_before_keeps_the_positions_it_names() {
        let mut buffer = RollingBuffer::<Slot>::new();
        for pos in 0..4 {
            buffer.get(pos).value = pos;
        }
        buffer.free_before(2);
        assert_eq!(buffer.buffered_size(), 2);
        // Positions 2 and 3 are still live...
        assert_eq!(buffer.get(2).value, 2);
        assert_eq!(buffer.get(3).value, 3);
    }

    #[test]
    fn reset_clears_every_live_instance() {
        let mut buffer = RollingBuffer::<Slot>::with_capacity(4);
        for pos in 0..4 {
            buffer.get(pos).value = pos;
        }
        buffer.free_before(2);
        buffer.reset();
        assert_eq!(buffer.max_pos(), None);
        assert_eq!(buffer.buffered_size(), 0);
        // The instance for position 0 was reset by `reset`.
        assert_eq!(buffer.get(0).value, usize::MAX);
    }

    #[test]
    fn free_before_cannot_run_ahead_of_the_positions_used() {
        let mut buffer = RollingBuffer::<Slot>::new();
        buffer.get(0);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            buffer.free_before(3);
        }));
        assert!(outcome.is_err(), "freeing a future position must panic");
    }

    #[test]
    fn free_before_cannot_reach_behind_the_live_window() {
        let mut buffer = RollingBuffer::<Slot>::new();
        for pos in 0..4 {
            buffer.get(pos);
        }
        buffer.free_before(3);
        // Positions 0..3 are gone, so asking to free before 1 is too late.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            buffer.free_before(1);
        }));
        assert!(outcome.is_err(), "freeing past positions must panic");
    }

    #[test]
    fn a_position_already_freed_cannot_be_read() {
        let mut buffer = RollingBuffer::<Slot>::new();
        for pos in 0..4 {
            buffer.get(pos);
        }
        buffer.free_before(4);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            buffer.get(0);
        }));
        assert!(outcome.is_err(), "reading a freed position must panic");
    }
}
