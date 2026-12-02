//! A BKD tree for points, Lucene's `org.apache.lucene.util.bkd`.
//!
//! A BKD tree indexes multi-dimensional **points** — fixed-width packed values
//! that compare lexicographically — and answers exact-point and range queries.
//! It is the structure Lucene's points formats are built on: numeric, date and
//! geo fields all reduce to packed points.
//!
//! The serialization follows Lucene's byte-compatible BKD format: leaf blocks
//! live in the `.kdd` file, a prefix-coded inner-node index in `.kdi`, and a
//! per-field metadata block headed `BKD` in `.kdm`. [`BKDWriter::build_tree`]
//! produces the three payloads and [`BKDReader`] reads them back.
//!
//! Values are stored exactly as passed to [`BKDWriter::add`]. Callers must pack
//! them so that lexicographic byte order equals the field's value order (see
//! [`crate::util::numeric`] for the sortable integer encodings), which is what
//! the tree's comparisons and queries assume.

use crate::error::{Error, Result};
use crate::index::Relation;

/// Maximum number of dimensions a BKD tree supports.
///
/// Matches `BKDConfig.MAX_DIMS`.
pub const MAX_DIMS: usize = 16;

/// Default number of points allowed in a leaf block.
///
/// Matches `BKDConfig.DEFAULT_MAX_POINTS_IN_LEAF_NODE`.
pub const DEFAULT_MAX_POINTS_IN_LEAF_NODE: usize = 512;

/// Codec name written in each BKD metadata header.
///
/// Matches `BKDWriter.CODEC_NAME`.
pub const BKD_CODEC: &str = "BKD";

/// BKD format version written in the metadata header.
///
/// Matches `BKDWriter.VERSION_CURRENT` (10, `VERSION_VECTORIZE_BPV24_AND_INTRODUCE_BPV21`).
pub const BKD_VERSION: i32 = 10;

/// The shape of a BKD tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BKDConfig {
    /// Number of dimensions (between 1 and [`MAX_DIMS`]).
    pub num_dims: usize,
    /// Bytes stored per dimension (`4` for an int, `8` for a long).
    pub bytes_per_dim: usize,
    /// Maximum number of points in a leaf block.
    pub max_points_in_leaf: usize,
}

impl BKDConfig {
    /// Creates a configuration for `num_dims` dimensions of `bytes_per_dim`.
    pub fn new(num_dims: usize, bytes_per_dim: usize) -> Self {
        BKDConfig {
            num_dims,
            bytes_per_dim,
            max_points_in_leaf: DEFAULT_MAX_POINTS_IN_LEAF_NODE,
        }
    }

    /// Sets the maximum number of points in a leaf block.
    pub fn with_max_points_in_leaf(mut self, max_points_in_leaf: usize) -> Self {
        self.max_points_in_leaf = max_points_in_leaf;
        self
    }

    /// The number of bytes in one packed point.
    pub fn bytes_per_point(&self) -> usize {
        self.num_dims * self.bytes_per_dim
    }

    /// The number of bytes a packed *index* value occupies.
    ///
    /// ruscene indexes every dimension, so this equals [`bytes_per_point`](BKDConfig::bytes_per_point).
    pub fn packed_index_bytes_length(&self) -> usize {
        self.num_dims * self.bytes_per_dim
    }

    /// The number of index dimensions. ruscene always indexes all dimensions.
    pub fn num_index_dims(&self) -> usize {
        self.num_dims
    }

    /// Validates the configuration.
    pub(crate) fn validate(&self) -> Result<()> {
        if self.num_dims == 0 || self.num_dims > MAX_DIMS {
            return Err(Error::illegal_argument(format!(
                "num_dims must be in 1..={MAX_DIMS}, got {}",
                self.num_dims
            )));
        }
        if self.bytes_per_dim == 0 {
            return Err(Error::illegal_argument(
                "bytes_per_dim must be positive".to_string(),
            ));
        }
        if self.max_points_in_leaf == 0 {
            return Err(Error::illegal_argument(
                "max_points_in_leaf must be positive".to_string(),
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// little-endian / varint buffer helpers
// ---------------------------------------------------------------------------

fn wvint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn wvlong(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn wint(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn wshort(out: &mut Vec<u8>, value: i16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn wlong(out: &mut Vec<u8>, value: i64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn rvint(input: &[u8], pos: &mut usize) -> Result<i32> {
    let mut value = 0u32;
    let mut shift = 0;
    loop {
        if *pos >= input.len() {
            return Err(Error::corrupt("truncated vint"));
        }
        let byte = input[*pos];
        *pos += 1;
        value |= ((byte & 0x7f) as u32) << shift;
        if byte < 0x80 {
            break;
        }
        shift += 7;
        if shift > 35 {
            return Err(Error::corrupt("vint too long"));
        }
    }
    Ok(value as i32)
}

fn rvlong(input: &[u8], pos: &mut usize) -> Result<i64> {
    let mut value = 0u64;
    let mut shift = 0;
    loop {
        if *pos >= input.len() {
            return Err(Error::corrupt("truncated vlong"));
        }
        let byte = input[*pos];
        *pos += 1;
        value |= ((byte & 0x7f) as u64) << shift;
        if byte < 0x80 {
            break;
        }
        shift += 7;
        if shift > 70 {
            return Err(Error::corrupt("vlong too long"));
        }
    }
    Ok(value as i64)
}

fn take<'a>(input: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8]> {
    let end = pos
        .checked_add(len)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| Error::corrupt("unexpected end of BKD stream"))?;
    let slice = &input[*pos..end];
    *pos = end;
    Ok(slice)
}

/// The length of the common prefix of two equal-length byte strings.
fn prefix_len(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

// ---------------------------------------------------------------------------
// DocIdsWriter
// ---------------------------------------------------------------------------

const CONTINUOUS_IDS: u8 = 0xFE; // (byte) -2
const BITSET_IDS: u8 = 0xFF; // (byte) -1
const DELTA_BPV_16: u8 = 16;
const BPV_21: u8 = 21;
const BPV_24: u8 = 24;
const BPV_32: u8 = 32;
const LEGACY_DELTA_VINT: u8 = 0;

/// The number of `long` words a bit set of `num_bits` bits needs.
fn bits2words(num_bits: usize) -> usize {
    if num_bits == 0 {
        0
    } else {
        ((num_bits - 1) >> 6) + 1
    }
}

fn floor_to_multiple_of_16(n: usize) -> usize {
    n & !0xF
}

/// Writes `docs` using Lucene's `DocIdsWriter`, the compact leaf doc-id chunk.
fn write_doc_ids(out: &mut Vec<u8>, docs: &[i32]) {
    let count = docs.len();
    let mut strictly_sorted = true;
    let mut min = docs[0];
    let mut max = docs[0];
    for i in 1..count {
        let last = docs[i - 1];
        let current = docs[i];
        if last >= current {
            strictly_sorted = false;
        }
        min = min.min(current);
        max = max.max(current);
    }
    let min2max = (max - min + 1) as i64;
    if strictly_sorted {
        if min2max == count as i64 {
            out.push(CONTINUOUS_IDS);
            wvint(out, docs[0] as u32);
            return;
        } else if min2max <= (count as i64) << 4 {
            out.push(BITSET_IDS);
            write_ids_as_bit_set(out, docs);
            return;
        }
    }

    if min2max <= 0xFFFF {
        out.push(DELTA_BPV_16);
        let mut scratch: Vec<i32> = docs.iter().map(|d| d - min).collect();
        wvint(out, min as u32);
        let half = count >> 1;
        for i in 0..half {
            scratch[i] = scratch[half + i] | (scratch[i] << 16);
        }
        for &word in scratch.iter().take(half) {
            wint(out, word);
        }
        if count & 1 == 1 {
            wshort(out, scratch[count - 1] as i16);
        }
    } else if max <= 0x1FFFFF {
        out.push(BPV_21);
        let one_third = floor_to_multiple_of_16(count / 3);
        let num_ints = one_third * 2;
        let mut scratch = vec![0i32; num_ints.max(count)];
        for i in 0..num_ints {
            scratch[i] = docs[i] << 11;
        }
        for i in 0..one_third {
            let long_idx = i + num_ints;
            scratch[i] |= docs[long_idx] & 0x7FF;
            scratch[i + one_third] |= (docs[long_idx] >> 11) & 0x7FF;
        }
        for &word in scratch.iter().take(num_ints) {
            wint(out, word);
        }
        let mut i = one_third * 3;
        while i + 2 < count {
            let packed = (docs[i] as i64 as u64)
                | ((docs[i + 1] as i64 as u64) << 21)
                | ((docs[i + 2] as i64 as u64) << 42);
            wlong(out, packed as i64);
            i += 3;
        }
        while i < count {
            wshort(out, docs[i] as i16);
            out.push((docs[i] >> 16) as u8);
            i += 1;
        }
    } else if max <= 0xFFFFFF {
        out.push(BPV_24);
        let quarter = count >> 2;
        let num_ints = quarter * 3;
        let mut scratch = vec![0i32; num_ints.max(quarter * 3 + quarter)];
        for i in 0..num_ints {
            scratch[i] = docs[i] << 8;
        }
        for i in 0..quarter {
            let long_idx = i + num_ints;
            scratch[i] |= docs[long_idx] & 0xFF;
            scratch[i + quarter] |= (docs[long_idx] >> 8) & 0xFF;
            scratch[i + quarter * 2] |= docs[long_idx] >> 16;
        }
        for &word in scratch.iter().take(num_ints) {
            wint(out, word);
        }
        for &doc in &docs[quarter << 2..count] {
            wshort(out, doc as i16);
            out.push((doc >> 16) as u8);
        }
    } else {
        out.push(BPV_32);
        for d in docs {
            wint(out, *d);
        }
    }
}

fn write_ids_as_bit_set(out: &mut Vec<u8>, docs: &[i32]) {
    let count = docs.len();
    let min = docs[0];
    let max = docs[count - 1];
    let offset_words = (min >> 6) as u32;
    let offset_bits = (min >> 6) << 6;
    let total_word_count = bits2words((max - offset_bits + 1) as usize);
    wvint(out, offset_words);
    wvint(out, total_word_count as u32);
    let mut current_word: i64 = 0;
    let mut current_word_index = 0usize;
    for &doc in docs {
        let index = doc - offset_bits;
        let next_word_index = (index >> 6) as usize;
        if current_word_index < next_word_index {
            wlong(out, current_word);
            current_word = 0;
            current_word_index += 1;
            while current_word_index < next_word_index {
                current_word_index += 1;
                wlong(out, 0);
            }
        }
        current_word |= 1i64 << index;
    }
    wlong(out, current_word);
}

/// Reads `count` doc ids written by [`write_doc_ids`].
fn read_doc_ids(input: &[u8], pos: &mut usize, count: usize) -> Result<Vec<i32>> {
    let bpv = *take(input, pos, 1)?.first().unwrap();
    let mut docs = vec![0i32; count];
    match bpv {
        CONTINUOUS_IDS => {
            let start = rvint(input, pos)?;
            for (i, d) in docs.iter_mut().enumerate() {
                *d = start + i as i32;
            }
        }
        BITSET_IDS => {
            let offset_words = rvint(input, pos)? as i64;
            let long_len = rvint(input, pos)? as usize;
            let offset_bits = (offset_words << 6) as i32;
            let mut out = 0;
            for w in 0..long_len {
                let word = i64::from_le_bytes(take(input, pos, 8)?.try_into().unwrap()) as u64;
                let mut bits = word;
                while bits != 0 {
                    let bit = bits.trailing_zeros() as i32;
                    bits &= bits - 1;
                    if out < count {
                        docs[out] = offset_bits + (w as i32) * 64 + bit;
                        out += 1;
                    }
                }
            }
        }
        DELTA_BPV_16 => {
            let min = rvint(input, pos)?;
            let half = count >> 1;
            for slot in docs.iter_mut().take(half) {
                *slot = i32::from_le_bytes(take(input, pos, 4)?.try_into().unwrap());
            }
            for i in 0..half {
                let l = docs[i];
                docs[i] = (l >> 16) + min;
                docs[i + half] = (l & 0xFFFF) + min;
            }
            for doc in docs.iter_mut().take(count).skip(half << 1) {
                let v = i16::from_le_bytes(take(input, pos, 2)?.try_into().unwrap());
                *doc = (v as u16 as i32) + min;
            }
        }
        BPV_21 => {
            let one_third = floor_to_multiple_of_16(count / 3);
            let num_ints = one_third << 1;
            let mut scratch = vec![0i32; num_ints];
            for s in scratch.iter_mut() {
                *s = i32::from_le_bytes(take(input, pos, 4)?.try_into().unwrap());
            }
            for i in 0..num_ints {
                docs[i] = (scratch[i] as u32 >> 11) as i32;
            }
            for i in 0..one_third {
                docs[i + num_ints] =
                    (scratch[i] & 0x7FF) | ((scratch[i + one_third] & 0x7FF) << 11);
            }
            let mut i = one_third * 3;
            while i + 2 < count {
                let l = i64::from_le_bytes(take(input, pos, 8)?.try_into().unwrap()) as u64;
                docs[i] = (l & 0x1FFFFF) as i32;
                docs[i + 1] = ((l >> 21) & 0x1FFFFF) as i32;
                docs[i + 2] = (l >> 42) as i32;
                i += 3;
            }
            while i < count {
                let lo = i16::from_le_bytes(take(input, pos, 2)?.try_into().unwrap()) as u16 as i32;
                let hi = *take(input, pos, 1)?.first().unwrap() as i32;
                docs[i] = lo | (hi << 16);
                i += 1;
            }
        }
        BPV_24 => {
            let quarter = count >> 2;
            let num_ints = quarter * 3;
            let mut scratch = vec![0i32; num_ints];
            for s in scratch.iter_mut() {
                *s = i32::from_le_bytes(take(input, pos, 4)?.try_into().unwrap());
            }
            for i in 0..num_ints {
                docs[i] = (scratch[i] as u32 >> 8) as i32;
            }
            for i in 0..quarter {
                docs[i + num_ints] = (scratch[i] & 0xFF)
                    | ((scratch[i + quarter] & 0xFF) << 8)
                    | ((scratch[i + quarter * 2] & 0xFF) << 16);
            }
            for doc in docs.iter_mut().take(count).skip(quarter << 2) {
                let lo = i16::from_le_bytes(take(input, pos, 2)?.try_into().unwrap()) as u16 as i32;
                let hi = *take(input, pos, 1)?.first().unwrap() as i32;
                *doc = lo | (hi << 16);
            }
        }
        BPV_32 => {
            for d in docs.iter_mut() {
                *d = i32::from_le_bytes(take(input, pos, 4)?.try_into().unwrap());
            }
        }
        LEGACY_DELTA_VINT => {
            let mut doc = 0;
            for d in docs.iter_mut() {
                doc += rvint(input, pos)?;
                *d = doc;
            }
        }
        other => {
            return Err(Error::corrupt(format!(
                "unsupported bits per value in doc ids: {other}"
            )));
        }
    }
    Ok(docs)
}

// ---------------------------------------------------------------------------
// leaf block codec
// ---------------------------------------------------------------------------

/// Buffers a run of run-length-encoded values: the byte at `byte_offset`, the
/// run length, and the values' suffix bytes.
fn run_len(values: &[&[u8]], start: usize, end: usize, byte_offset: usize) -> usize {
    let b = values[start][byte_offset];
    for (offset, value) in values[start + 1..end].iter().enumerate() {
        if value[byte_offset] != b {
            return offset + 1;
        }
    }
    end - start
}

/// Streams the leaf's values, grouped by their common prefix, into `out`.
fn write_leaf_block_packed_values(
    out: &mut Vec<u8>,
    prefix: &mut [usize],
    sorted_dim: usize,
    values: &[&[u8]],
    leaf_cardinality: usize,
    config: &BKDConfig,
) {
    let count = values.len();
    let bpd = config.bytes_per_dim;
    let packed_bytes = config.bytes_per_point();
    let prefix_sum: usize = prefix.iter().sum();
    if prefix_sum == packed_bytes {
        out.push(0xFF); // (byte) -1: all values equal
        return;
    }
    let compressed_byte_offset = sorted_dim * bpd + prefix[sorted_dim];
    let (high_cost, low_cost);
    if count == leaf_cardinality {
        high_cost = 0usize;
        low_cost = 1usize;
    } else {
        let mut num_run_lens = 0usize;
        let mut i = 0usize;
        while i < count {
            let run = run_len(values, i, (i + 0xff).min(count), compressed_byte_offset);
            num_run_lens += 1;
            i += run;
        }
        high_cost = count * (packed_bytes - prefix_sum - 1) + 2 * num_run_lens;
        low_cost = leaf_cardinality * (packed_bytes - prefix_sum + 1);
    }
    if low_cost <= high_cost {
        out.push(0xFE); // (byte) -2: low cardinality
        if config.num_index_dims() != 1 {
            write_actual_bounds(out, prefix, values, config);
        }
        write_low_cardinality(out, prefix, values, config);
    } else {
        out.push(sorted_dim as u8);
        if config.num_index_dims() != 1 {
            write_actual_bounds(out, prefix, values, config);
        }
        write_high_cardinality(
            out,
            prefix,
            sorted_dim,
            values,
            compressed_byte_offset,
            config,
        );
    }
}

fn write_low_cardinality(
    out: &mut Vec<u8>,
    prefix: &[usize],
    values: &[&[u8]],
    config: &BKDConfig,
) {
    let bpd = config.bytes_per_dim;
    let num_dims = config.num_dims;
    let mut scratch = values[0].to_vec();
    let mut cardinality = 1i32;
    for value in &values[1..] {
        let mut differs = false;
        for dim in 0..num_dims {
            let start = dim * bpd;
            if value[start..start + bpd] != scratch[start..start + bpd] {
                wvint(out, cardinality as u32);
                for j in 0..num_dims {
                    out.extend_from_slice(&scratch[j * bpd + prefix[j]..(j + 1) * bpd]);
                }
                scratch = value.to_vec();
                cardinality = 1;
                differs = true;
                break;
            }
        }
        if !differs {
            cardinality += 1;
        }
    }
    wvint(out, cardinality as u32);
    for j in 0..num_dims {
        out.extend_from_slice(&scratch[j * bpd + prefix[j]..(j + 1) * bpd]);
    }
}

fn write_high_cardinality(
    out: &mut Vec<u8>,
    prefix: &[usize],
    sorted_dim: usize,
    values: &[&[u8]],
    compressed_byte_offset: usize,
    config: &BKDConfig,
) {
    let bpd = config.bytes_per_dim;
    let num_dims = config.num_dims;
    let count = values.len();
    let mut prefix = prefix.to_vec();
    prefix[sorted_dim] += 1;
    let mut i = 0usize;
    while i < count {
        let run = run_len(values, i, (i + 0xff).min(count), compressed_byte_offset);
        out.push(values[i][compressed_byte_offset]);
        out.push(run as u8);
        for value in &values[i..i + run] {
            for dim in 0..num_dims {
                out.extend_from_slice(&value[dim * bpd + prefix[dim]..(dim + 1) * bpd]);
            }
        }
        i += run;
    }
}

fn write_actual_bounds(out: &mut Vec<u8>, prefix: &[usize], values: &[&[u8]], config: &BKDConfig) {
    let bpd = config.bytes_per_dim;
    for (dim, &common) in prefix.iter().enumerate().take(config.num_index_dims()) {
        let suffix = bpd - common;
        if suffix == 0 {
            continue;
        }
        let start = dim * bpd + common;
        let end = (dim + 1) * bpd;
        let mut min = &values[0][start..end];
        let mut max = min;
        for value in &values[1..] {
            let candidate = &value[start..end];
            if candidate < min {
                min = candidate;
            } else if candidate > max {
                max = candidate;
            }
        }
        out.extend_from_slice(min);
        out.extend_from_slice(max);
    }
}

// ---------------------------------------------------------------------------
// writer
// ---------------------------------------------------------------------------

/// One packed point awaiting insertion, with the document that holds it.
#[derive(Clone, Debug)]
struct Entry {
    value: Vec<u8>,
    doc: i32,
}

/// The three payloads a BKD tree write produces.
#[derive(Clone, Debug)]
pub struct BKDTree {
    /// The `.kdd` leaf-block payload, with leaf file pointers relative to its start.
    pub data: Vec<u8>,
    /// The `.kdi` packed inner-node index payload.
    pub index: Vec<u8>,
    /// The `.kdm` metadata block: the BKD header and per-field meta.
    pub meta: Vec<u8>,
    /// The tree's shape.
    pub config: BKDConfig,
    /// How many points the tree holds.
    pub point_count: usize,
    /// How many distinct documents the tree holds points for.
    pub doc_count: usize,
    /// The tree's minimum packed value.
    pub min_packed_value: Vec<u8>,
    /// The tree's maximum packed value.
    pub max_packed_value: Vec<u8>,
    /// The number of leaves.
    pub num_leaves: usize,
}

impl BKDTree {
    /// Opens a reader over this tree's payloads.
    pub fn reader(&self) -> BKDReader {
        BKDReader {
            index: self.index.clone(),
            index_start: 0,
            data: self.data.clone(),
            config: self.config,
            num_leaves: self.num_leaves,
            point_count: self.point_count,
            doc_count: self.doc_count,
            min_packed_value: self.min_packed_value.clone(),
            max_packed_value: self.max_packed_value.clone(),
        }
    }
}

/// Builds a BKD tree incrementally.
///
/// Points are buffered and the tree is produced by [`BKDWriter::build_tree`],
/// which sorts and partitions them exactly as Lucene's `BKDWriter` does.
pub struct BKDWriter {
    config: BKDConfig,
    entries: Vec<Entry>,
    doc_count: usize,
    last_doc: i32,
}

impl BKDWriter {
    /// Creates a writer for `config`.
    ///
    /// Returns an error when the configuration is invalid.
    pub fn new(config: BKDConfig) -> Result<Self> {
        config.validate()?;
        Ok(BKDWriter {
            config,
            entries: Vec::new(),
            doc_count: 0,
            last_doc: -1,
        })
    }

    /// The configuration this writer was created with.
    pub fn config(&self) -> BKDConfig {
        self.config
    }

    /// Buffers one point.
    ///
    /// `value` must be exactly `num_dims * bytes_per_dim` bytes, packed so that
    /// lexicographic order matches value order. `doc` must be non-negative and
    /// must not decrease across successive calls.
    pub fn add(&mut self, value: &[u8], doc: i32) -> Result<()> {
        if value.len() != self.config.bytes_per_point() {
            return Err(Error::illegal_argument(format!(
                "point is {} bytes but the config expects {}",
                value.len(),
                self.config.bytes_per_point()
            )));
        }
        if doc < 0 {
            return Err(Error::illegal_argument(format!(
                "doc must be non-negative, got {doc}"
            )));
        }
        if doc < self.last_doc {
            return Err(Error::illegal_argument(format!(
                "docs must be added in ascending order, got {doc} after {}",
                self.last_doc
            )));
        }
        if doc > self.last_doc {
            self.doc_count += 1;
            self.last_doc = doc;
        }
        self.entries.push(Entry {
            value: value.to_vec(),
            doc,
        });
        Ok(())
    }

    /// The number of points buffered so far.
    pub fn point_count(&self) -> usize {
        self.entries.len()
    }

    /// Sorts and serializes the buffered points into a [`BKDReader`].
    ///
    /// An empty tree is valid and yields no results.
    pub fn build(self) -> Result<BKDReader> {
        Ok(self.build_tree(0, 0)?.reader())
    }

    /// Builds the tree into its `BKD` metadata, `.kdi` index and `.kdd` data payloads.
    ///
    /// `data_start_fp` is the absolute file pointer the field's leaf blocks start
    /// at in `.kdd`; `index_start_fp` is the absolute file pointer the field's
    /// packed index starts at in `.kdi`. Both are recorded in the metadata so a
    /// reader can seek to them.
    pub fn build_tree(mut self, data_start_fp: u64, index_start_fp: u64) -> Result<BKDTree> {
        let config = self.config;
        let point_count = self.entries.len();
        let doc_count = self.doc_count;
        if point_count == 0 {
            return Err(Error::illegal_argument(
                "cannot build an empty BKD tree".to_string(),
            ));
        }
        let num_leaves = point_count.div_ceil(config.max_points_in_leaf);
        let mut data = Vec::new();
        let mut entries = std::mem::take(&mut self.entries);
        let mut min_pv = entries[0].value.clone();
        let mut max_pv = entries[0].value.clone();
        for entry in &entries {
            for dim in 0..config.num_index_dims() {
                let range = dim * config.bytes_per_dim..(dim + 1) * config.bytes_per_dim;
                if entry.value[range.clone()] < min_pv[range.clone()] {
                    min_pv[range.clone()].copy_from_slice(&entry.value[range.clone()]);
                }
                if entry.value[range.clone()] > max_pv[range.clone()] {
                    max_pv[range.clone()].copy_from_slice(&entry.value[range.clone()]);
                }
            }
        }
        let mut split_values = vec![Vec::new(); num_leaves - 1];
        let mut split_dims = vec![0u8; num_leaves - 1];
        let mut leaf_fps = vec![0u64; num_leaves];
        let mut parent_splits = vec![0i32; config.num_index_dims()];
        build_node(
            &config,
            &mut data,
            data_start_fp,
            &mut entries,
            &min_pv,
            &max_pv,
            &mut parent_splits,
            &mut split_values,
            &mut split_dims,
            &mut leaf_fps,
            0,
            num_leaves,
            num_leaves,
        );
        let index = pack_index(&leaf_fps, &split_values, &split_dims, num_leaves, &config);
        let meta = build_meta(
            &config,
            num_leaves,
            &min_pv,
            &max_pv,
            point_count,
            doc_count,
            index.len(),
            data_start_fp,
            index_start_fp,
        )?;
        Ok(BKDTree {
            data,
            index,
            meta,
            config,
            point_count,
            doc_count,
            min_packed_value: min_pv,
            max_packed_value: max_pv,
            num_leaves,
        })
    }
}

/// The number of leaf nodes in the left subtree of a tree with `num_leaves` leaves.
///
/// Matches `BKDWriter.getNumLeftLeafNodes`.
fn get_num_left_leaf_nodes(num_leaves: usize) -> usize {
    let last_full_level = (usize::BITS - 1 - num_leaves.leading_zeros()) as usize;
    let leaves_full_level = 1usize << last_full_level;
    let mut num_left = leaves_full_level / 2;
    let unbalanced = num_leaves - leaves_full_level;
    num_left += unbalanced.min(num_left);
    num_left
}

/// Unsigned big-endian `max - min` of an equal-length pair of byte strings.
fn byte_sub(max: &[u8], min: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; max.len()];
    let mut borrow = 0i16;
    for i in (0..max.len()).rev() {
        let diff = max[i] as i16 - min[i] as i16 - borrow;
        if diff < 0 {
            out[i] = (diff + 256) as u8;
            borrow = 1;
        } else {
            out[i] = diff as u8;
            borrow = 0;
        }
    }
    out
}

/// Chooses the dimension to split on given the node's bounds.
///
/// Matches `BKDWriter.split`: first a dimension that has been split less often
/// than the most-split one, otherwise the dimension with the widest span.
fn split(min: &[u8], max: &[u8], parent_splits: &[i32], config: &BKDConfig) -> usize {
    let bpd = config.bytes_per_dim;
    let max_num_splits = parent_splits.iter().copied().max().unwrap_or(0);
    for (dim, &splits) in parent_splits
        .iter()
        .enumerate()
        .take(config.num_index_dims())
    {
        let offset = dim * bpd;
        if splits < max_num_splits / 2 && min[offset..offset + bpd] != max[offset..offset + bpd] {
            return dim;
        }
    }
    let mut split_dim = 0usize;
    let mut best: Option<Vec<u8>> = None;
    for dim in 0..config.num_index_dims() {
        let offset = dim * bpd;
        let diff = byte_sub(&max[offset..offset + bpd], &min[offset..offset + bpd]);
        if best.as_ref().is_none_or(|b| diff > *b) {
            best = Some(diff);
            split_dim = dim;
        }
    }
    split_dim
}

/// Orders a leaf's points the way Lucene's `sortByDim` does: by the chosen
/// dimension, then by the dimensions not used for indexing, then by doc id.
fn sort_leaf(entries: &mut [Entry], sorted_dim: usize, config: &BKDConfig) {
    let bpd = config.bytes_per_dim;
    let index_len = config.packed_index_bytes_length();
    let start = sorted_dim * bpd;
    entries.sort_by(|a, b| {
        a.value[start..start + bpd]
            .cmp(&b.value[start..start + bpd])
            .then_with(|| a.value[index_len..].cmp(&b.value[index_len..]))
            .then_with(|| a.doc.cmp(&b.doc))
    });
}

/// Lucene's point comparator inside an inner node's partition.
fn node_cmp(
    a: &Entry,
    b: &Entry,
    split_dim: usize,
    common_prefix_len: usize,
    config: &BKDConfig,
) -> std::cmp::Ordering {
    let bpd = config.bytes_per_dim;
    let start = split_dim * bpd + common_prefix_len;
    let end = (split_dim + 1) * bpd;
    a.value[start..end]
        .cmp(&b.value[start..end])
        .then_with(|| {
            a.value[config.packed_index_bytes_length()..]
                .cmp(&b.value[config.packed_index_bytes_length()..])
        })
        .then_with(|| a.doc.cmp(&b.doc))
}

/// Partitions `entries` so `entries[..mid]` precede `entries[mid..]` in the
/// inner-node order. A full sort is a valid selection, and the boundary value
/// and the two point sets match Lucene's radix select.
fn partition(
    entries: &mut [Entry],
    mid: usize,
    split_dim: usize,
    common_prefix_len: usize,
    config: &BKDConfig,
) {
    let _ = mid;
    entries.sort_by(|a, b| node_cmp(a, b, split_dim, common_prefix_len, config));
}

/// Recomputes a node's min/max bounds from its points (all index dimensions).
fn compute_packed_value_bounds(
    entries: &[Entry],
    min_pv: &mut [u8],
    max_pv: &mut [u8],
    config: &BKDConfig,
) {
    let bpd = config.bytes_per_dim;
    min_pv.copy_from_slice(&entries[0].value[..min_pv.len()]);
    max_pv.copy_from_slice(&entries[0].value[..max_pv.len()]);
    for entry in &entries[1..] {
        for dim in 0..config.num_index_dims() {
            let range = dim * bpd..(dim + 1) * bpd;
            if entry.value[range.clone()] < min_pv[range.clone()] {
                min_pv[range.clone()].copy_from_slice(&entry.value[range.clone()]);
            } else if entry.value[range.clone()] > max_pv[range.clone()] {
                max_pv[range.clone()].copy_from_slice(&entry.value[range.clone()]);
            }
        }
    }
}

/// Recursively partitions `entries` and writes its leaf blocks into `data`.
///
/// `entries` is the slice of points for this node; `min_pv`/`max_pv` are its
/// packed index bounds. `leaf_fps`, `split_values` and `split_dims` are filled
/// in place as the leaves and splits are emitted.
#[allow(clippy::too_many_arguments)]
fn build_node(
    config: &BKDConfig,
    data: &mut Vec<u8>,
    data_start_fp: u64,
    entries: &mut [Entry],
    min_pv: &[u8],
    max_pv: &[u8],
    parent_splits: &mut [i32],
    split_values: &mut [Vec<u8>],
    split_dims: &mut [u8],
    leaf_fps: &mut [u64],
    leaves_offset: usize,
    num_leaves: usize,
    total_num_leaves: usize,
) {
    if num_leaves == 1 {
        write_leaf(
            config,
            data,
            data_start_fp,
            entries,
            leaf_fps,
            leaves_offset,
        );
        return;
    }
    let bpd = config.bytes_per_dim;
    let split_dim = if config.num_index_dims() == 1 {
        0
    } else {
        if num_leaves != total_num_leaves
            && config.num_index_dims() > 2
            && parent_splits.iter().sum::<i32>() % 4 == 0
        {
            compute_packed_value_bounds(
                entries,
                &mut min_pv.to_vec(),
                &mut max_pv.to_vec(),
                config,
            );
        }
        split(min_pv, max_pv, parent_splits, config)
    };
    let num_left = get_num_left_leaf_nodes(num_leaves);
    let mid = num_left * config.max_points_in_leaf;
    let common_prefix_len = prefix_len(
        &min_pv[split_dim * bpd..(split_dim + 1) * bpd],
        &max_pv[split_dim * bpd..(split_dim + 1) * bpd],
    );
    partition(entries, mid, split_dim, common_prefix_len, config);

    let right_offset = leaves_offset + num_left;
    let split_offset = right_offset - 1;
    split_dims[split_offset] = split_dim as u8;
    let split_value = entries[mid].value[split_dim * bpd..(split_dim + 1) * bpd].to_vec();
    split_values[split_offset] = split_value.clone();

    let mut min_split = min_pv.to_vec();
    let mut max_split = max_pv.to_vec();
    min_split[split_dim * bpd..(split_dim + 1) * bpd].copy_from_slice(&split_value);
    max_split[split_dim * bpd..(split_dim + 1) * bpd].copy_from_slice(&split_value);

    parent_splits[split_dim] += 1;
    let (left, right) = entries.split_at_mut(mid);
    build_node(
        config,
        data,
        data_start_fp,
        left,
        min_pv,
        &max_split,
        parent_splits,
        split_values,
        split_dims,
        leaf_fps,
        leaves_offset,
        num_left,
        total_num_leaves,
    );
    build_node(
        config,
        data,
        data_start_fp,
        right,
        &min_split,
        max_pv,
        parent_splits,
        split_values,
        split_dims,
        leaf_fps,
        right_offset,
        num_leaves - num_left,
        total_num_leaves,
    );
    parent_splits[split_dim] -= 1;
}

/// Writes one leaf block: doc ids, common prefixes, then packed values.
fn write_leaf(
    config: &BKDConfig,
    data: &mut Vec<u8>,
    data_start_fp: u64,
    entries: &mut [Entry],
    leaf_fps: &mut [u64],
    leaves_offset: usize,
) {
    let bpd = config.bytes_per_dim;
    let num_dims = config.num_dims;
    let count = entries.len();
    let mut prefix = vec![bpd; num_dims];
    for entry in &entries[1..] {
        for (dim, common_prefix) in prefix.iter_mut().enumerate() {
            let offset = dim * bpd;
            let common = prefix_len(
                &entries[0].value[offset..offset + bpd],
                &entry.value[offset..offset + bpd],
            );
            *common_prefix = (*common_prefix).min(common);
        }
    }
    let mut sorted_dim = 0usize;
    let mut best = usize::MAX;
    for dim in 0..num_dims {
        if prefix[dim] < bpd {
            let mut seen = [false; 256];
            for entry in &entries[1..] {
                seen[entry.value[dim * bpd + prefix[dim]] as usize] = true;
            }
            let cardinality = seen.iter().filter(|x| **x).count();
            if cardinality < best {
                best = cardinality;
                sorted_dim = dim;
            }
        }
    }
    sort_leaf(entries, sorted_dim, config);

    let mut leaf_cardinality = 1usize;
    for i in 1..count {
        if entries[i].value != entries[i - 1].value {
            leaf_cardinality += 1;
        }
    }

    leaf_fps[leaves_offset] = data_start_fp + data.len() as u64;
    let docs: Vec<i32> = entries.iter().map(|e| e.doc).collect();
    wvint(data, count as u32);
    write_doc_ids(data, &docs);
    for (dim, &common) in prefix.iter().enumerate() {
        wvint(data, common as u32);
        if common > 0 {
            data.extend_from_slice(&entries[0].value[dim * bpd..dim * bpd + common]);
        }
    }
    let values: Vec<&[u8]> = entries.iter().map(|e| e.value.as_slice()).collect();
    write_leaf_block_packed_values(
        data,
        &mut prefix,
        sorted_dim,
        &values,
        leaf_cardinality,
        config,
    );
}

/// Packs the leaf file pointers and split values into the `.kdi` index.
///
/// Matches `BKDWriter.packIndex`: a prefix-coded, unbalanced binary tree.
fn pack_index(
    leaf_fps: &[u64],
    split_values: &[Vec<u8>],
    split_dims: &[u8],
    num_leaves: usize,
    config: &BKDConfig,
) -> Vec<u8> {
    let mut last_split_values = vec![0u8; config.bytes_per_dim * config.num_index_dims()];
    let mut negative_deltas = vec![false; config.num_index_dims()];
    recurse_pack(
        leaf_fps,
        split_values,
        split_dims,
        0,
        &mut last_split_values,
        &mut negative_deltas,
        false,
        0,
        num_leaves,
        config,
    )
}

#[allow(clippy::too_many_arguments)]
fn recurse_pack(
    leaf_fps: &[u64],
    split_values: &[Vec<u8>],
    split_dims: &[u8],
    min_block_fp: u64,
    last_split_values: &mut [u8],
    negative_deltas: &mut [bool],
    is_left: bool,
    leaves_offset: usize,
    num_leaves: usize,
    config: &BKDConfig,
) -> Vec<u8> {
    let bpd = config.bytes_per_dim;
    let num_index_dims = config.num_index_dims();
    if num_leaves == 1 {
        if is_left {
            return Vec::new();
        }
        let delta = leaf_fps[leaves_offset] - min_block_fp;
        let mut out = Vec::new();
        wvlong(&mut out, delta);
        return out;
    }
    let mut out = Vec::new();
    let left_block_fp;
    if is_left {
        left_block_fp = min_block_fp;
    } else {
        left_block_fp = leaf_fps[leaves_offset];
        wvlong(&mut out, left_block_fp - min_block_fp);
    }
    let num_left = get_num_left_leaf_nodes(num_leaves);
    let right_offset = leaves_offset + num_left;
    let split_offset = right_offset - 1;
    let split_dim = split_dims[split_offset] as usize;
    let split_value = &split_values[split_offset];
    let address = split_dim * bpd;
    let prefix = prefix_len(split_value, &last_split_values[address..address + bpd]);
    let mut first_diff_byte_delta = 0i32;
    if prefix < bpd {
        first_diff_byte_delta =
            split_value[prefix] as i32 - last_split_values[address + prefix] as i32;
        if negative_deltas[split_dim] {
            first_diff_byte_delta = -first_diff_byte_delta;
        }
    }
    let code = (first_diff_byte_delta * (1 + bpd as i32) + prefix as i32) * num_index_dims as i32
        + split_dim as i32;
    wvint(&mut out, code as u32);
    let suffix = bpd - prefix;
    let saved: Vec<u8> = last_split_values[address + prefix..address + bpd].to_vec();
    if suffix > 1 {
        out.extend_from_slice(&split_value[prefix + 1..prefix + suffix]);
    }
    last_split_values[address + prefix..address + bpd].copy_from_slice(&split_value[prefix..]);

    let saved_negative = negative_deltas[split_dim];
    negative_deltas[split_dim] = true;
    let left_bytes = recurse_pack(
        leaf_fps,
        split_values,
        split_dims,
        left_block_fp,
        last_split_values,
        negative_deltas,
        true,
        leaves_offset,
        num_left,
        config,
    );
    if num_left != 1 {
        wvint(&mut out, left_bytes.len() as u32);
    }
    negative_deltas[split_dim] = false;
    let right_bytes = recurse_pack(
        leaf_fps,
        split_values,
        split_dims,
        left_block_fp,
        last_split_values,
        negative_deltas,
        false,
        right_offset,
        num_leaves - num_left,
        config,
    );
    negative_deltas[split_dim] = saved_negative;
    last_split_values[address + prefix..address + bpd].copy_from_slice(&saved);
    out.extend_from_slice(&left_bytes);
    out.extend_from_slice(&right_bytes);
    out
}

/// Builds the `BKD` metadata block for one field: the codec header plus the
/// per-field tree shape, bounds and file pointers.
#[allow(clippy::too_many_arguments)]
fn build_meta(
    config: &BKDConfig,
    num_leaves: usize,
    min_pv: &[u8],
    max_pv: &[u8],
    point_count: usize,
    doc_count: usize,
    index_len: usize,
    data_start_fp: u64,
    index_start_fp: u64,
) -> Result<Vec<u8>> {
    use crate::codecs::codec_util::write_header;
    use crate::store::ByteArrayDataOutput;

    let mut header = ByteArrayDataOutput::new();
    write_header(&mut header, BKD_CODEC, BKD_VERSION)?;
    let mut out = header.into_bytes();
    wvint(&mut out, config.num_dims as u32);
    wvint(&mut out, config.num_index_dims() as u32);
    wvint(&mut out, config.max_points_in_leaf as u32);
    wvint(&mut out, config.bytes_per_dim as u32);
    wvint(&mut out, num_leaves as u32);
    out.extend_from_slice(&min_pv[..config.packed_index_bytes_length()]);
    out.extend_from_slice(&max_pv[..config.packed_index_bytes_length()]);
    wvlong(&mut out, point_count as u64);
    wvint(&mut out, doc_count as u32);
    wvint(&mut out, index_len as u32);
    wlong(&mut out, data_start_fp as i64);
    wlong(&mut out, index_start_fp as i64);
    Ok(out)
}

// ---------------------------------------------------------------------------
// reader
// ---------------------------------------------------------------------------

/// How a visitor reports the relation between a tree cell and the query region.
///
/// Mirrors Lucene's `PointValues.IntersectVisitor`.
pub trait IntersectVisitor {
    /// The relation between the cell spanning the inclusive box `[min, max]`
    /// and the query region.
    fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation;

    /// Called once per point of a cell that lies wholly inside the query, in
    /// place of [`IntersectVisitor::visit_point`].
    fn visit_doc(&mut self, _doc: i32) {}

    /// Called for each point of a cell that crosses the query, with the point's
    /// document and packed value.
    fn visit_point(&mut self, doc: i32, packed_value: &[u8]);
}

/// A serialized BKD tree that answers point and range queries.
pub struct BKDReader {
    index: Vec<u8>,
    index_start: usize,
    data: Vec<u8>,
    config: BKDConfig,
    num_leaves: usize,
    point_count: usize,
    doc_count: usize,
    min_packed_value: Vec<u8>,
    max_packed_value: Vec<u8>,
}

impl BKDReader {
    /// Wraps a field's packed index payload and the `.kdd` data it points into.
    ///
    /// `index_start` is the absolute file pointer of the field's index inside
    /// `.kdi`; `data` must be the whole `.kdd` file so the metadata's absolute
    /// leaf file pointers index straight into it.
    #[allow(clippy::too_many_arguments)]
    pub fn from_payloads(
        index: Vec<u8>,
        index_start: usize,
        data: Vec<u8>,
        config: BKDConfig,
        num_leaves: usize,
        point_count: usize,
        doc_count: usize,
        min_packed_value: Vec<u8>,
        max_packed_value: Vec<u8>,
    ) -> Self {
        BKDReader {
            index,
            index_start,
            data,
            config,
            num_leaves,
            point_count,
            doc_count,
            min_packed_value,
            max_packed_value,
        }
    }

    /// Parses a field's `BKD` metadata block into a reader over `index`/`data`.
    ///
    /// `meta` starts at the `BKD` codec header. `index`/`data` are the full
    /// `.kdi`/`.kdd` buffers, so the metadata's absolute file pointers index
    /// straight into them.
    pub fn open(meta: &[u8], index: Vec<u8>, data: Vec<u8>) -> Result<BKDReader> {
        Ok(Self::open_with_len(meta, index, data)?.0)
    }

    /// Like [`open`](BKDReader::open), but also returns how many bytes of `meta`
    /// the metadata block occupied, so a caller can advance past it.
    pub fn open_with_len(meta: &[u8], index: Vec<u8>, data: Vec<u8>) -> Result<(BKDReader, usize)> {
        use crate::codecs::codec_util::check_header;
        use crate::store::ByteArrayDataInput;

        let mut header = ByteArrayDataInput::new(meta.to_vec());
        let version = check_header(&mut header, BKD_CODEC, 4, BKD_VERSION)?;
        let mut pos = header.position();
        let num_dims = rvint(meta, &mut pos)? as usize;
        let num_index_dims = if version >= 6 {
            rvint(meta, &mut pos)? as usize
        } else {
            num_dims
        };
        let max_points_in_leaf = rvint(meta, &mut pos)? as usize;
        let bytes_per_dim = rvint(meta, &mut pos)? as usize;
        if num_dims == 0 || num_index_dims == 0 || bytes_per_dim == 0 {
            return Err(Error::corrupt("invalid BKD dimensions in metadata"));
        }
        let config = BKDConfig::new(num_dims, bytes_per_dim)
            .with_max_points_in_leaf(max_points_in_leaf.max(1));
        let num_leaves = rvint(meta, &mut pos)? as usize;
        let index_bytes = config.packed_index_bytes_length();
        let min_packed_value = take(meta, &mut pos, index_bytes)?.to_vec();
        let max_packed_value = take(meta, &mut pos, index_bytes)?.to_vec();
        let point_count = rvlong(meta, &mut pos)? as usize;
        let doc_count = rvint(meta, &mut pos)? as usize;
        let _index_len = rvint(meta, &mut pos)? as usize;
        // `dataStartFP`; the `.kdd` buffer is the whole file, so leaf pointers
        // index into it directly and this is only informational.
        let _data_start = i64::from_le_bytes(take(meta, &mut pos, 8)?.try_into().unwrap());
        let index_start = i64::from_le_bytes(take(meta, &mut pos, 8)?.try_into().unwrap()) as usize;
        Ok((
            BKDReader::from_payloads(
                index,
                index_start,
                data,
                config,
                num_leaves,
                point_count,
                doc_count,
                min_packed_value,
                max_packed_value,
            ),
            pos,
        ))
    }

    /// The configuration the tree was built with.
    pub fn config(&self) -> BKDConfig {
        self.config
    }

    /// How many points the tree holds.
    pub fn point_count(&self) -> usize {
        self.point_count
    }

    /// How many distinct documents the tree holds points for.
    pub fn doc_count(&self) -> usize {
        self.doc_count
    }

    /// The tightest box containing every point, as its two opposite corners.
    pub fn packed_bounds(&self) -> (Vec<u8>, Vec<u8>) {
        (self.min_packed_value.clone(), self.max_packed_value.clone())
    }

    /// Visits every point of the tree inside the inclusive range `[min, max]`.
    ///
    /// `min` and `max` are packed points (`num_dims * bytes_per_dim` bytes).
    /// The visitor returns `false` to stop early. Order is not specified.
    pub fn intersect(&self, min: &[u8], max: &[u8], visitor: &mut impl FnMut(i32, &[u8]) -> bool) {
        assert_eq!(
            min.len(),
            self.config.bytes_per_point(),
            "min length mismatch"
        );
        assert_eq!(
            max.len(),
            self.config.bytes_per_point(),
            "max length mismatch"
        );
        if self.point_count == 0 {
            return;
        }
        let bpd = self.config.bytes_per_dim;
        let dims = self.config.num_dims;
        let inside = |value: &[u8]| {
            (0..dims).all(|dim| {
                let r = dim * bpd..(dim + 1) * bpd;
                value[r.clone()] >= min[r.clone()] && value[r.clone()] <= max[r.clone()]
            })
        };
        let mut cont = true;
        let _ = self.walk_points(1, self.index_start, false, 0, &mut |doc, value| {
            if inside(value) {
                cont = visitor(doc, value);
            }
            cont
        });
    }

    /// Walks every point of `field`, letting `visitor` prune, accept and descend,
    /// Lucene's `BKDReader` traversal. Deleted documents are not filtered here.
    pub fn intersect_visitor(&self, visitor: &mut impl IntersectVisitor) {
        if self.point_count == 0 {
            return;
        }
        let nid = self.config.num_index_dims();
        let idx = self.config.packed_index_bytes_length();
        let mut min = self.min_packed_value.clone();
        let mut max = self.max_packed_value.clone();
        let _ = self.walk_visitor(
            1,
            self.index_start,
            false,
            0,
            &vec![false; nid],
            &vec![0u8; idx],
            None,
            &mut min,
            &mut max,
            visitor,
        );
    }

    /// Decodes one leaf block, calling `emit` for each `(doc, value)`.
    fn read_leaf(&self, leaf_fp: u64, emit: &mut impl FnMut(i32, &[u8])) -> Result<()> {
        let config = &self.config;
        let bpd = config.bytes_per_dim;
        let num_dims = config.num_dims;
        let packed = config.bytes_per_point();
        let mut p = leaf_fp as usize;
        let count = rvint(&self.data, &mut p)? as usize;
        let docs = read_doc_ids(&self.data, &mut p, count)?;
        let mut scratch = vec![0u8; packed];
        let mut prefix = vec![0usize; num_dims];
        for dim in 0..num_dims {
            prefix[dim] = rvint(&self.data, &mut p)? as usize;
            if prefix[dim] > 0 {
                let start = dim * bpd;
                let bytes = take(&self.data, &mut p, prefix[dim])?;
                scratch[start..start + prefix[dim]].copy_from_slice(bytes);
            }
        }
        let compressed_dim = self.data[p] as i8;
        p += 1;
        if compressed_dim == -1 {
            for doc in &docs {
                emit(*doc, &scratch);
            }
            return Ok(());
        }
        if config.num_index_dims() != 1 {
            for &common in prefix.iter().take(config.num_index_dims()) {
                let suffix = bpd - common;
                if suffix > 0 {
                    take(&self.data, &mut p, 2 * suffix)?;
                }
            }
        }
        if compressed_dim == -2 {
            let mut i = 0usize;
            while i < count {
                let len = rvint(&self.data, &mut p)? as usize;
                for (dim, &common) in prefix.iter().enumerate() {
                    let suffix = bpd - common;
                    if suffix > 0 {
                        let start = dim * bpd + common;
                        let bytes = take(&self.data, &mut p, suffix)?;
                        scratch[start..start + suffix].copy_from_slice(bytes);
                    }
                }
                for j in 0..len {
                    emit(docs[i + j], &scratch);
                }
                i += len;
            }
        } else {
            let cd = compressed_dim as usize;
            let cbo = cd * bpd + prefix[cd];
            prefix[cd] += 1;
            let mut i = 0usize;
            while i < count {
                scratch[cbo] = self.data[p];
                p += 1;
                let run = self.data[p] as usize;
                p += 1;
                for j in 0..run {
                    for (dim, &common) in prefix.iter().enumerate() {
                        let suffix = bpd - common;
                        if suffix > 0 {
                            let start = dim * bpd + common;
                            let bytes = take(&self.data, &mut p, suffix)?;
                            scratch[start..start + suffix].copy_from_slice(bytes);
                        }
                    }
                    emit(docs[i + j], &scratch);
                }
                i += run;
            }
        }
        Ok(())
    }

    /// Reads one leaf block's doc ids only.
    fn read_leaf_docs(&self, leaf_fp: u64, emit: &mut impl FnMut(i32)) -> Result<()> {
        let mut p = leaf_fp as usize;
        let count = rvint(&self.data, &mut p)? as usize;
        let docs = read_doc_ids(&self.data, &mut p, count)?;
        for doc in docs {
            emit(doc);
        }
        Ok(())
    }
}

/// The header of one node in the packed index.
struct NodeHeader {
    is_leaf: bool,
    leaf_fp: u64,
    split_dim: usize,
    split_values: Vec<u8>,
    negative_deltas: Vec<bool>,
    left_pos: usize,
    right_pos: usize,
}

impl BKDReader {
    /// Reads a node's header at absolute index position `pos`.
    ///
    /// `is_left` says whether the node is a left child; a non-left child first
    /// contributes a leaf-file-pointer delta. `parent_*` carry the split value
    /// and negative-delta state needed to prefix-decode this node's split.
    #[allow(clippy::too_many_arguments)]
    fn read_node_header(
        &self,
        node_id: i64,
        pos: usize,
        is_left: bool,
        parent_leaf_fp: u64,
        parent_negative: &[bool],
        parent_split_values: &[u8],
        parent_split_dim: Option<usize>,
    ) -> Result<NodeHeader> {
        let bpd = self.config.bytes_per_dim;
        let nid = self.config.num_index_dims() as i32;
        let mut p = pos;
        let mut leaf_fp = parent_leaf_fp;
        if !is_left {
            leaf_fp = leaf_fp.wrapping_add(rvlong(&self.index, &mut p)? as u64);
        }
        if node_id >= self.num_leaves as i64 {
            return Ok(NodeHeader {
                is_leaf: true,
                leaf_fp,
                split_dim: 0,
                split_values: parent_split_values.to_vec(),
                negative_deltas: parent_negative.to_vec(),
                left_pos: p,
                right_pos: p,
            });
        }
        let mut nd = parent_negative.to_vec();
        if let Some(dim) = parent_split_dim {
            nd[dim] = is_left;
        }
        let mut sv = parent_split_values.to_vec();
        let code = rvint(&self.index, &mut p)?;
        let split_dim = (code % nid) as usize;
        let mut code = code / nid;
        let prefix = (code % (1 + bpd as i32)) as usize;
        code /= 1 + bpd as i32;
        let suffix = bpd - prefix;
        if suffix > 0 {
            let mut first = code;
            if nd[split_dim] {
                first = -first;
            }
            let start = split_dim * bpd + prefix;
            sv[start] = (sv[start] as i32 + first) as u8;
            if suffix > 1 {
                let bytes = take(&self.index, &mut p, suffix - 1)?;
                sv[start + 1..start + suffix].copy_from_slice(bytes);
            }
        }
        let left_num_bytes = if node_id * 2 < self.num_leaves as i64 {
            rvint(&self.index, &mut p)? as usize
        } else {
            0
        };
        let left_pos = p;
        let right_pos = p + left_num_bytes;
        Ok(NodeHeader {
            is_leaf: false,
            leaf_fp,
            split_dim,
            split_values: sv,
            negative_deltas: nd,
            left_pos,
            right_pos,
        })
    }

    /// Recurses through every leaf, calling `f` for each point.
    fn walk_points(
        &self,
        node_id: i64,
        pos: usize,
        is_left: bool,
        parent_leaf_fp: u64,
        f: &mut impl FnMut(i32, &[u8]) -> bool,
    ) -> Result<bool> {
        let nid = self.config.num_index_dims();
        let idx = self.config.packed_index_bytes_length();
        let header = self.read_node_header(
            node_id,
            pos,
            is_left,
            parent_leaf_fp,
            &vec![false; nid],
            &vec![0u8; idx],
            None,
        )?;
        if header.is_leaf {
            let mut cont = true;
            self.read_leaf(header.leaf_fp, &mut |doc, value| {
                cont = f(doc, value);
            })?;
            return Ok(cont);
        }
        let cont = self.walk_points(node_id * 2, header.left_pos, true, header.leaf_fp, f)?;
        if !cont {
            return Ok(false);
        }
        self.walk_points(node_id * 2 + 1, header.right_pos, false, header.leaf_fp, f)
    }

    /// Cell-aware descent for [`intersect_visitor`](BKDReader::intersect_visitor).
    #[allow(clippy::too_many_arguments)]
    fn walk_visitor(
        &self,
        node_id: i64,
        pos: usize,
        is_left: bool,
        parent_leaf_fp: u64,
        parent_negative: &[bool],
        parent_split_values: &[u8],
        parent_split_dim: Option<usize>,
        min: &mut [u8],
        max: &mut [u8],
        visitor: &mut impl IntersectVisitor,
    ) -> Result<()> {
        let header = self.read_node_header(
            node_id,
            pos,
            is_left,
            parent_leaf_fp,
            parent_negative,
            parent_split_values,
            parent_split_dim,
        )?;
        if header.is_leaf {
            self.read_leaf(header.leaf_fp, &mut |doc, value| {
                visitor.visit_point(doc, value)
            })?;
            return Ok(());
        }
        match visitor.compare(min, max) {
            Relation::CellOutsideQuery => return Ok(()),
            Relation::CellInsideQuery => {
                self.add_all_node(
                    node_id * 2,
                    header.left_pos,
                    true,
                    header.leaf_fp,
                    &header.negative_deltas,
                    &header.split_values,
                    Some(header.split_dim),
                    visitor,
                )?;
                self.add_all_node(
                    node_id * 2 + 1,
                    header.right_pos,
                    false,
                    header.leaf_fp,
                    &header.negative_deltas,
                    &header.split_values,
                    Some(header.split_dim),
                    visitor,
                )?;
                return Ok(());
            }
            Relation::CellCrossesQuery => {}
        }
        let bpd = self.config.bytes_per_dim;
        let range = header.split_dim * bpd..(header.split_dim + 1) * bpd;
        let saved_max = max[range.clone()].to_vec();
        max[range.clone()].copy_from_slice(&header.split_values[range.clone()]);
        self.walk_visitor(
            node_id * 2,
            header.left_pos,
            true,
            header.leaf_fp,
            &header.negative_deltas,
            &header.split_values,
            Some(header.split_dim),
            min,
            max,
            visitor,
        )?;
        max[range.clone()].copy_from_slice(&saved_max);
        let saved_min = min[range.clone()].to_vec();
        min[range.clone()].copy_from_slice(&header.split_values[range.clone()]);
        self.walk_visitor(
            node_id * 2 + 1,
            header.right_pos,
            false,
            header.leaf_fp,
            &header.negative_deltas,
            &header.split_values,
            Some(header.split_dim),
            min,
            max,
            visitor,
        )?;
        min[range].copy_from_slice(&saved_min);
        Ok(())
    }

    /// Reports every document under a cell the visitor accepted as a whole.
    #[allow(clippy::too_many_arguments)]
    fn add_all_node(
        &self,
        node_id: i64,
        pos: usize,
        is_left: bool,
        parent_leaf_fp: u64,
        parent_negative: &[bool],
        parent_split_values: &[u8],
        parent_split_dim: Option<usize>,
        visitor: &mut impl IntersectVisitor,
    ) -> Result<()> {
        let header = self.read_node_header(
            node_id,
            pos,
            is_left,
            parent_leaf_fp,
            parent_negative,
            parent_split_values,
            parent_split_dim,
        )?;
        if header.is_leaf {
            self.read_leaf_docs(header.leaf_fp, &mut |doc| visitor.visit_doc(doc))?;
            return Ok(());
        }
        self.add_all_node(
            node_id * 2,
            header.left_pos,
            true,
            header.leaf_fp,
            &header.negative_deltas,
            &header.split_values,
            Some(header.split_dim),
            visitor,
        )?;
        self.add_all_node(
            node_id * 2 + 1,
            header.right_pos,
            false,
            header.leaf_fp,
            &header.negative_deltas,
            &header.split_values,
            Some(header.split_dim),
            visitor,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::numeric::{int_to_sortable_bytes, sortable_bytes_to_int};

    fn tree_from(values: &[i32], max_leaf: usize) -> BKDReader {
        let mut writer =
            BKDWriter::new(BKDConfig::new(1, 4).with_max_points_in_leaf(max_leaf)).unwrap();
        for (doc, &value) in values.iter().enumerate() {
            writer
                .add(&int_to_sortable_bytes(value), doc as i32)
                .unwrap();
        }
        writer.build_tree(0, 0).unwrap().reader()
    }

    fn collect(reader: &BKDReader, values: &[i32], lo: i32, hi: i32) -> Vec<i32> {
        let min = int_to_sortable_bytes(lo);
        let max = int_to_sortable_bytes(hi);
        let mut docs = Vec::new();
        reader.intersect(&min, &max, &mut |doc, value| {
            assert_eq!(sortable_bytes_to_int(value), values[doc as usize]);
            docs.push(doc);
            true
        });
        docs.sort_unstable();
        docs
    }

    fn brute(values: &[i32], lo: i32, hi: i32) -> Vec<i32> {
        values
            .iter()
            .enumerate()
            .filter(|(_, v)| **v >= lo && **v <= hi)
            .map(|(doc, _)| doc as i32)
            .collect()
    }

    #[test]
    fn single_leaf_round_trips() {
        let values: Vec<i32> = (0..10).collect();
        let reader = tree_from(&values, 512);
        assert_eq!(collect(&reader, &values, 3, 7), brute(&values, 3, 7));
    }

    #[test]
    fn multi_leaf_round_trips() {
        let values: Vec<i32> = (0..300).collect();
        let reader = tree_from(&values, 16);
        assert_eq!(reader.point_count(), 300);
        assert_eq!(collect(&reader, &values, 0, 299), brute(&values, 0, 299));
        for lo in (0..300).step_by(29) {
            assert_eq!(
                collect(&reader, &values, lo, lo + 5),
                brute(&values, lo, lo + 5)
            );
        }
    }

    #[test]
    fn single_leaf_with_duplicates() {
        let values: Vec<i32> = (0..300).map(|i| (i * 37) % 101 - 50).collect();
        let reader = tree_from(&values, 512);
        assert_eq!(
            collect(&reader, &values, -50, -50),
            brute(&values, -50, -50)
        );
        assert_eq!(collect(&reader, &values, -50, 50), brute(&values, -50, 50));
    }
}
