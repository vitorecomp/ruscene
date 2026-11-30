//! Fixed-size buffer pool, Lucene's `ByteBlockPool`.
//!
//! A pool owns a growing vector of equally sized byte blocks and offers
//! append/read operations that transparently span block boundaries. It is the
//! backing store for Lucene's in-memory postings, slices and sorters.
//!
//! The Java version returns `BytesRef` **views** into its buffers; here
//! [`BytesRef`] is an owned value, so [`ByteBlockPool::set_bytes_ref`] copies.
//! Everything else mirrors Lucene's layout and semantics exactly.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::util::bytes_ref::BytesRef;

/// Shift used to map a global offset to a block index.
///
/// Matches `ByteBlockPool.BYTE_BLOCK_SHIFT`.
pub const BYTE_BLOCK_SHIFT: u32 = 15;

/// The size of each block in the pool.
///
/// Matches `ByteBlockPool.BYTE_BLOCK_SIZE`.
pub const BYTE_BLOCK_SIZE: usize = 1 << BYTE_BLOCK_SHIFT;

/// Mask used to map a global offset to a position within its block.
///
/// Matches `ByteBlockPool.BYTE_BLOCK_MASK`.
pub const BYTE_BLOCK_MASK: usize = BYTE_BLOCK_SIZE - 1;

/// Allocates and (optionally) recycles byte blocks.
///
/// Matches `ByteBlockPool.Allocator`. Recycling is reported as a block count;
/// the pool nulls the recycled slots itself, so an allocator only needs to keep
/// any accounting (e.g. a RAM counter) up to date.
pub trait Allocator {
    /// The size of the blocks this allocator hands out.
    fn block_size(&self) -> usize;

    /// Allocates a fresh, zeroed block.
    fn get_byte_block(&self) -> Vec<u8>;

    /// Called when `block_count` blocks are about to be released.
    fn recycle_byte_blocks(&self, _block_count: usize) {}
}

/// A simple [`Allocator`] that never recycles, matching `DirectAllocator`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DirectAllocator;

impl Allocator for DirectAllocator {
    fn block_size(&self) -> usize {
        BYTE_BLOCK_SIZE
    }

    fn get_byte_block(&self) -> Vec<u8> {
        vec![0u8; BYTE_BLOCK_SIZE]
    }
}

/// A [`Allocator`] that never recycles but tracks the RAM it hands out.
///
/// Matches `DirectTrackingAllocator`; the shared counter can be read with
/// [`DirectTrackingAllocator::bytes_used`].
#[derive(Clone, Debug)]
pub struct DirectTrackingAllocator {
    bytes_used: Arc<AtomicI64>,
}

impl DirectTrackingAllocator {
    /// Creates an allocator charging `bytes_used`.
    pub fn new(bytes_used: Arc<AtomicI64>) -> Self {
        DirectTrackingAllocator { bytes_used }
    }

    /// The bytes currently accounted for.
    pub fn bytes_used(&self) -> i64 {
        self.bytes_used.load(Ordering::Relaxed)
    }
}

impl Allocator for DirectTrackingAllocator {
    fn block_size(&self) -> usize {
        BYTE_BLOCK_SIZE
    }

    fn get_byte_block(&self) -> Vec<u8> {
        self.bytes_used
            .fetch_add(BYTE_BLOCK_SIZE as i64, Ordering::Relaxed);
        vec![0u8; BYTE_BLOCK_SIZE]
    }

    fn recycle_byte_blocks(&self, block_count: usize) {
        self.bytes_used
            .fetch_add(-((block_count * BYTE_BLOCK_SIZE) as i64), Ordering::Relaxed);
    }
}

/// A pool of fixed-size byte blocks, Lucene's `ByteBlockPool`.
///
/// Call [`next_buffer`](ByteBlockPool::next_buffer) once before the first
/// [`append`](ByteBlockPool::append).
pub struct ByteBlockPool {
    /// The blocks handed out so far; `None` marks a recycled slot.
    buffers: Vec<Option<Vec<u8>>>,
    /// Index of the head block, or `-1` before the first `next_buffer`.
    buffer_upto: isize,
    /// Write position within the head block.
    byte_upto: usize,
    /// Offset from the first block to the head block.
    byte_offset: isize,
    allocator: Box<dyn Allocator>,
}

impl std::fmt::Debug for ByteBlockPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ByteBlockPool")
            .field("buffer_upto", &self.buffer_upto)
            .field("byte_upto", &self.byte_upto)
            .field("byte_offset", &self.byte_offset)
            .field("buffers", &self.buffers.len())
            .finish()
    }
}

impl ByteBlockPool {
    /// Creates an empty pool using `allocator`.
    pub fn new(allocator: Box<dyn Allocator>) -> Self {
        ByteBlockPool {
            buffers: Vec::new(),
            buffer_upto: -1,
            byte_upto: BYTE_BLOCK_SIZE,
            byte_offset: -(BYTE_BLOCK_SIZE as isize),
            allocator,
        }
    }

    /// The index of the head block, or `None` before the first `next_buffer`.
    pub fn buffer_upto(&self) -> Option<usize> {
        if self.buffer_upto < 0 {
            None
        } else {
            Some(self.buffer_upto as usize)
        }
    }

    /// The current write position within the head block.
    pub fn byte_upto(&self) -> usize {
        self.byte_upto
    }

    /// The absolute position (in bytes) written so far.
    pub fn position(&self) -> u64 {
        (self.buffer_upto * self.allocator.block_size() as isize + self.byte_upto as isize) as u64
    }

    /// The block at `index`, if it has been allocated.
    pub fn buffer(&self, index: usize) -> Option<&[u8]> {
        self.buffers.get(index).and_then(|slot| slot.as_deref())
    }

    /// The number of blocks currently held.
    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }
}

impl ByteBlockPool {
    /// Allocates a new head block and advances the pool to it.
    ///
    /// Must be called once after [`new`](ByteBlockPool::new). A
    /// [`reset`](ByteBlockPool::reset) that reuses the first block leaves the
    /// pool already positioned on it.
    pub fn next_buffer(&mut self) {
        let next = self.buffer_upto + 1;
        if next as usize == self.buffers.len() {
            self.buffers.push(None);
        }
        self.buffers[next as usize] = Some(self.allocator.get_byte_block());
        self.buffer_upto = next;
        self.byte_upto = 0;
        self.byte_offset += self.allocator.block_size() as isize;
    }

    /// Resets the pool to its initial state, optionally reusing the first block.
    ///
    /// When `reuse_first` is set and the pool held at least one block, the pool
    /// is positioned on block zero afterwards (as though `next_buffer` had just
    /// been called); otherwise it returns to the pre-`next_buffer` state.
    /// `zero_fill_buffers` clears the bytes that were written.
    pub fn reset(&mut self, zero_fill_buffers: bool, reuse_first: bool) {
        if self.buffer_upto == -1 {
            return;
        }
        if zero_fill_buffers {
            for index in 0..self.buffer_upto as usize {
                if let Some(block) = self.buffers[index].as_mut() {
                    block.fill(0);
                }
            }
            if let Some(block) = self.buffers[self.buffer_upto as usize].as_mut() {
                block[..self.byte_upto].fill(0);
            }
        }
        if self.buffer_upto > 0 || !reuse_first {
            let offset = if reuse_first { 1 } else { 0 };
            let end = self.buffer_upto as usize + 1;
            self.allocator.recycle_byte_blocks(end - offset);
            for slot in &mut self.buffers[offset..end] {
                *slot = None;
            }
        }
        if reuse_first {
            self.buffer_upto = 0;
            self.byte_upto = 0;
            self.byte_offset = 0;
        } else {
            self.buffer_upto = -1;
            self.byte_upto = BYTE_BLOCK_SIZE;
            self.byte_offset = -(BYTE_BLOCK_SIZE as isize);
        }
    }

    /// Appends `length` bytes from `bytes` starting at `offset`.
    ///
    /// The bytes are written across block boundaries as needed. As in Lucene,
    /// a write that exactly fills the head block allocates the next block.
    pub fn append(&mut self, bytes: &[u8], offset: usize, length: usize) {
        let mut offset = offset;
        let mut bytes_left = length;
        while bytes_left > 0 {
            let buffer_left = BYTE_BLOCK_SIZE - self.byte_upto;
            if bytes_left < buffer_left {
                let upto = self.byte_upto;
                let head = self.head_mut();
                head[upto..upto + bytes_left].copy_from_slice(&bytes[offset..offset + bytes_left]);
                self.byte_upto = upto + bytes_left;
                break;
            }
            if buffer_left > 0 {
                let upto = self.byte_upto;
                let head = self.head_mut();
                head[upto..upto + buffer_left]
                    .copy_from_slice(&bytes[offset..offset + buffer_left]);
            }
            self.next_buffer();
            bytes_left -= buffer_left;
            offset += buffer_left;
        }
    }

    /// Appends every byte of `bytes`.
    pub fn append_slice(&mut self, bytes: &[u8]) {
        self.append(bytes, 0, bytes.len());
    }

    /// Appends the bytes held by `bytes`.
    pub fn append_bytes_ref(&mut self, bytes: &BytesRef) {
        self.append(bytes.as_slice(), 0, bytes.len());
    }

    /// Copies `length` bytes from `src` (starting at `src_offset`) to the head.
    ///
    /// Mirrors Lucene's `append(ByteBlockPool, long, int)`: the copy keeps
    /// filling the current block and advancing until the source is exhausted.
    pub fn append_from(&mut self, src: &ByteBlockPool, src_offset: u64, length: usize) {
        let mut src_offset = src_offset;
        let mut bytes_left = length;
        while bytes_left > 0 {
            let buffer_left = BYTE_BLOCK_SIZE - self.byte_upto;
            if bytes_left < buffer_left {
                self.append_from_single(src, src_offset, bytes_left);
                break;
            }
            if buffer_left > 0 {
                self.append_from_single(src, src_offset, buffer_left);
                bytes_left -= buffer_left;
                src_offset += buffer_left as u64;
            }
            self.next_buffer();
        }
    }

    /// Copies `length` bytes from `src` into the head block, spanning source
    /// blocks as necessary. `length` must fit in the head block's free space.
    fn append_from_single(&mut self, src: &ByteBlockPool, src_offset: u64, length: usize) {
        let mut src_offset = src_offset;
        let mut length = length;
        while length > 0 {
            let src_index = (src_offset >> BYTE_BLOCK_SHIFT) as usize;
            let src_pos = (src_offset & BYTE_BLOCK_MASK as u64) as usize;
            let bytes_to_copy = length.min(BYTE_BLOCK_SIZE - src_pos);
            let source = src.buffers[src_index]
                .as_deref()
                .expect("source block must be allocated");
            let upto = self.byte_upto;
            let head = self.head_mut();
            head[upto..upto + bytes_to_copy]
                .copy_from_slice(&source[src_pos..src_pos + bytes_to_copy]);
            length -= bytes_to_copy;
            src_offset += bytes_to_copy as u64;
            self.byte_upto = upto + bytes_to_copy;
        }
    }

    /// Reads `out.len()` bytes starting at `offset`, spanning block boundaries.
    pub fn read_bytes(&self, offset: u64, out: &mut [u8]) {
        let mut bytes_left = out.len();
        let mut buffer_index = (offset >> BYTE_BLOCK_SHIFT) as usize;
        let mut pos = (offset & BYTE_BLOCK_MASK as u64) as usize;
        let mut out_offset = 0;
        while bytes_left > 0 {
            let block = self.buffers[buffer_index]
                .as_deref()
                .expect("block must be allocated");
            let chunk = bytes_left.min(BYTE_BLOCK_SIZE - pos);
            out[out_offset..out_offset + chunk].copy_from_slice(&block[pos..pos + chunk]);
            out_offset += chunk;
            bytes_left -= chunk;
            buffer_index += 1;
            pos = 0;
        }
    }

    /// Reads a single byte at `offset`.
    pub fn read_byte(&self, offset: u64) -> u8 {
        let buffer_index = (offset >> BYTE_BLOCK_SHIFT) as usize;
        let pos = (offset & BYTE_BLOCK_MASK as u64) as usize;
        self.buffers[buffer_index]
            .as_deref()
            .expect("block must be allocated")[pos]
    }

    /// Copies `length` bytes at `offset` into `result`.
    ///
    /// Lucene returns an aliasing view for a single-block slice; because
    /// [`BytesRef`] owns its bytes here, this always copies.
    pub fn set_bytes_ref(&self, result: &mut BytesRef, offset: u64, length: usize) {
        let mut bytes = vec![0u8; length];
        self.read_bytes(offset, &mut bytes);
        *result = BytesRef::from(bytes);
    }

    /// The head block, which must be allocated.
    fn head_mut(&mut self) -> &mut [u8] {
        self.buffers[self.buffer_upto as usize]
            .as_deref_mut()
            .expect("head block must be allocated")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> ByteBlockPool {
        let mut pool = ByteBlockPool::new(Box::new(DirectAllocator));
        pool.next_buffer();
        pool
    }

    #[test]
    fn append_and_read_within_a_single_block() {
        let mut pool = pool();
        pool.append_slice(b"hello world");
        assert_eq!(pool.position(), 11);
        let mut out = [0u8; 11];
        pool.read_bytes(0, &mut out);
        assert_eq!(&out, b"hello world");
        assert_eq!(pool.read_byte(0), b'h');
        assert_eq!(pool.read_byte(10), b'd');
        assert_eq!(pool.buffer_count(), 1);
    }

    #[test]
    fn append_and_read_span_block_boundaries() {
        let mut pool = pool();
        // Write one and a half blocks plus a bit; read it all back.
        let len = BYTE_BLOCK_SIZE + BYTE_BLOCK_SIZE / 2 + 7;
        let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        pool.append_slice(&data);
        assert!(pool.buffer_count() >= 2);
        assert_eq!(pool.position(), len as u64);

        let mut out = vec![0u8; len];
        pool.read_bytes(0, &mut out);
        assert_eq!(out, data);

        // A read that starts mid-block and crosses into the next block.
        let start = BYTE_BLOCK_SIZE - 5;
        let mut tail = vec![0u8; 10];
        pool.read_bytes(start as u64, &mut tail);
        assert_eq!(tail, &data[start..start + 10]);
    }

    #[test]
    fn exactly_filling_a_block_allocates_the_next_one() {
        let mut pool = pool();
        pool.append_slice(&vec![7u8; BYTE_BLOCK_SIZE]);
        // Lucene advances eagerly when a write exactly fills the head block.
        assert_eq!(pool.buffer_count(), 2);
        assert_eq!(pool.byte_upto(), 0);
        assert_eq!(pool.position(), BYTE_BLOCK_SIZE as u64);
    }

    #[test]
    fn append_from_copies_across_pools() {
        let mut source = pool();
        let data: Vec<u8> = (0..(BYTE_BLOCK_SIZE + 100))
            .map(|i| (i % 97) as u8)
            .collect();
        source.append_slice(&data);

        let mut target = pool();
        target.append_from(&source, 0, data.len());
        assert_eq!(target.position(), data.len() as u64);

        let mut out = vec![0u8; data.len()];
        target.read_bytes(0, &mut out);
        assert_eq!(out, data);
    }

    #[test]
    fn set_bytes_ref_round_trips() {
        let mut pool = pool();
        pool.append_slice(b"abcdef");
        let mut result = BytesRef::new();
        pool.set_bytes_ref(&mut result, 1, 3);
        assert_eq!(result.as_slice(), b"bcd");
    }

    #[test]
    fn reset_reuses_or_drops_the_first_block() {
        let mut pool = ByteBlockPool::new(Box::new(DirectAllocator));
        pool.next_buffer();
        pool.append_slice(&vec![1u8; BYTE_BLOCK_SIZE + 10]);
        assert_eq!(pool.buffer_count(), 2);

        // Reuse: positioned on block zero, writing from the start again.
        pool.reset(true, true);
        assert_eq!(pool.position(), 0);
        assert_eq!(pool.byte_upto(), 0);
        pool.append_slice(b"xy");
        let mut out = [0u8; 2];
        pool.read_bytes(0, &mut out);
        assert_eq!(&out, b"xy");
        // No stale byte survives the zero fill.
        assert_eq!(pool.read_byte(2), 0);

        // Full reset: back to the uninitialised state.
        pool.reset(false, false);
        assert_eq!(pool.position(), 0);
        assert!(pool.buffer_upto().is_none());
    }

    #[test]
    fn tracking_allocator_accounts_for_recycled_blocks() {
        let counter = Arc::new(AtomicI64::new(0));
        let allocator = DirectTrackingAllocator::new(Arc::clone(&counter));
        let mut pool = ByteBlockPool::new(Box::new(allocator));
        pool.next_buffer();
        assert_eq!(counter.load(Ordering::Relaxed), BYTE_BLOCK_SIZE as i64);
        pool.append_slice(&vec![0u8; BYTE_BLOCK_SIZE + 1]);
        assert!(counter.load(Ordering::Relaxed) >= 2 * BYTE_BLOCK_SIZE as i64);
        pool.reset(false, false);
        assert_eq!(counter.load(Ordering::Relaxed), 0);
    }
}
