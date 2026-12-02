//! Low level value types and numeric primitives used across the crate.
//!
//! Mirrors Lucene's `org.apache.lucene.util` package. Only the pieces needed so
//! far are implemented; the rest arrive as the port grows.

pub mod array_util;
pub mod automaton;
pub mod bit_util;
pub mod bitset;
pub mod bkd;
pub mod block_packed;
pub mod byte_block_pool;
pub mod bytes_ref;
pub mod char_ref;
pub mod constants;
pub mod crc32;
pub mod float16;
pub mod for_util;
pub mod fst;
pub mod group_vint;
pub mod hnsw;
pub mod int_ref;
pub mod lowercase_ascii_compression;
pub mod lz4;
pub mod math_util;
pub mod monotonic;
pub mod numeric;
pub mod packed;
pub mod priority_queue;
pub mod regex;
pub mod regexp;
pub mod rolling_buffer;
pub mod sloppy_math;
pub mod small_float;
pub mod sorter;
pub mod sparse_bitset;
pub mod string_helper;

pub use automaton::{Automaton, LevenshteinAutomata, RunAutomaton};
pub use bkd::{BKDConfig, BKDReader, BKDWriter};
pub use block_packed::{
    BlockPackedReader, BlockPackedReaderIterator, BlockPackedWriter, MAX_BLOCK_SIZE,
    MIN_BLOCK_SIZE, MonotonicBlockPackedReader, MonotonicBlockPackedWriter,
};
pub use byte_block_pool::{Allocator, ByteBlockPool, DirectAllocator};
pub use bytes_ref::{BytesRef, BytesRefBuilder};
pub use char_ref::{CharsRef, CharsRefBuilder};
pub use constants::Version;
pub use group_vint::{MAX_LENGTH_PER_GROUP, read_group_vint, read_group_vints, write_group_vints};
pub use hnsw::{HnswBuilder, HnswConfig, HnswGraph, HnswNode, search_level, search_level_filtered};
pub use int_ref::{IntsRef, IntsRefBuilder};
pub use monotonic::{DirectMonotonicMeta, DirectMonotonicReader, DirectMonotonicWriter};
pub use packed::{DirectReader, DirectWriter};
pub use priority_queue::BoundedPriorityQueue;
pub use regex::Regex;
pub use sorter::{LSBRadixSorter, Sorter};
pub use sparse_bitset::SparseFixedBitSet;
