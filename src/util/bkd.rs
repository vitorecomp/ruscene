//! A BKD tree for points, Lucene's `org.apache.lucene.util.bkd`.
//!
//! A BKD tree indexes multi-dimensional **points** — fixed-width packed values
//! that compare lexicographically — and answers exact-point and range queries.
//! It is the structure Lucene's points formats are built on: numeric, date and
//! geo fields all reduce to packed points.
//!
//! The serialization here is this port's **own-native** layout, not Lucene's
//! byte-compatible `.dim`/`.dii` framing; a byte-compatible codec can be layered
//! on later. The algorithm — recursive median partitioning on the dimension with
//! the largest spread, leaf blocks, and split-driven descent — follows Lucene.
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
pub const DEFAULT_MAX_POINTS_IN_LEAF_NODE: usize = 1024;

/// Maximum depth the reader will descend, guarding against a crafted tree with
/// cyclic child offsets. Median splits keep real trees far below this.
const MAX_DEPTH: usize = 512;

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

/// One packed point awaiting insertion, with the document that holds it.
#[derive(Clone, Debug)]
struct Entry {
    value: Vec<u8>,
    doc: i32,
}

/// Builds a BKD tree incrementally.
///
/// Points are buffered and the tree is produced by [`BKDWriter::build`], which
/// sorts and partitions them.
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
    pub fn build(mut self) -> Result<BKDReader> {
        let config = self.config;
        let point_count = self.entries.len();
        let doc_count = self.doc_count;
        let mut data = Vec::new();
        let mut entries = std::mem::take(&mut self.entries);
        let root = Self::write_node(config, &mut data, &mut entries);
        Ok(BKDReader {
            data,
            root,
            config,
            point_count,
            doc_count,
        })
    }

    /// Writes the subtree covering `entries` and returns its offset.
    ///
    /// The slice is reordered in place. Leaf blocks are written when the point
    /// count fits; otherwise the points are partitioned on the dimension with
    /// the largest spread.
    fn write_node(config: BKDConfig, out: &mut Vec<u8>, entries: &mut Vec<Entry>) -> usize {
        if entries.len() <= config.max_points_in_leaf {
            return Self::write_leaf(out, entries);
        }
        let Some(dim) = Self::widest_dim(config, entries) else {
            // Every point is identical: no split is possible, so emit a leaf.
            return Self::write_leaf(out, entries);
        };
        let bpd = config.bytes_per_dim;
        let range = dim * bpd..(dim + 1) * bpd;
        entries.sort_by(|a, b| a.value[range.clone()].cmp(&b.value[range.clone()]));

        let (split, mid) = Self::choose_split(config, entries, dim);
        let mut right = entries.split_off(mid);

        let offset = out.len();
        out.push(0); // inner
        out.push(dim as u8);
        out.extend_from_slice(&[0u8; 16]); // left, right offsets
        out.extend_from_slice(&split);

        let left_offset = Self::write_node(config, out, entries);
        let right_offset = Self::write_node(config, out, &mut right);

        out[offset + 2..offset + 10].copy_from_slice(&(left_offset as u64).to_le_bytes());
        out[offset + 10..offset + 18].copy_from_slice(&(right_offset as u64).to_le_bytes());
        offset
    }

    /// Writes a leaf block and returns its offset.
    fn write_leaf(out: &mut Vec<u8>, entries: &[Entry]) -> usize {
        let offset = out.len();
        out.push(1); // leaf
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for entry in entries {
            out.extend_from_slice(&entry.value);
            out.extend_from_slice(&entry.doc.to_le_bytes());
        }
        offset
    }

    /// The dimension with the largest spread of values, or `None` when all
    /// points are identical.
    fn widest_dim(config: BKDConfig, entries: &[Entry]) -> Option<usize> {
        let bpd = config.bytes_per_dim;
        let mut best = None;
        let mut best_spread: Option<Vec<u8>> = None;
        for dim in 0..config.num_dims {
            let mut min: Option<&[u8]> = None;
            let mut max: Option<&[u8]> = None;
            for entry in entries {
                let v = &entry.value[dim * bpd..(dim + 1) * bpd];
                if min.is_none_or(|m| v < m) {
                    min = Some(v);
                }
                if max.is_none_or(|m| v > m) {
                    max = Some(v);
                }
            }
            let (Some(min), Some(max)) = (min, max) else {
                continue;
            };
            if min == max {
                continue;
            }
            let spread = byte_sub(max, min);
            if best_spread.as_ref().is_none_or(|s| &spread > s) {
                best_spread = Some(spread);
                best = Some(dim);
            }
        }
        best
    }

    /// Chooses a strict split value for `dim` after `entries` are sorted by it.
    ///
    /// Returns `(split, mid)` such that `entries[..mid]` are `<= split` and
    /// `entries[mid..]` are `> split`, with both sides non-empty.
    fn choose_split(config: BKDConfig, entries: &[Entry], dim: usize) -> (Vec<u8>, usize) {
        let bpd = config.bytes_per_dim;
        let range = dim * bpd..(dim + 1) * bpd;
        let len = entries.len();
        let mid = len / 2;
        if entries[mid - 1].value[range.clone()] < entries[mid].value[range.clone()] {
            return (entries[mid - 1].value[range].to_vec(), mid);
        }
        // The median sits inside a run of equal values; split at the run edge.
        let v = &entries[mid].value[range.clone()];
        let mut lo = mid;
        while lo > 0 && &entries[lo - 1].value[range.clone()] == v {
            lo -= 1;
        }
        if lo > 0 {
            return (entries[lo - 1].value[range].to_vec(), lo);
        }
        let mut hi = mid + 1;
        while hi < len && &entries[hi].value[range.clone()] == v {
            hi += 1;
        }
        // `widest_dim` guarantees the values are not all equal, so `hi < len`.
        (v.to_vec(), hi)
    }
}

/// Byte-wise unsigned `max - min` of equal-length values, used to rank the
/// spread of each dimension. `max` must compare greater than or equal to `min`.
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

/// How a visitor reports the relation between a tree cell and the query region.
///
/// Mirrors Lucene's `PointValues.IntersectVisitor`, whose `compare` returns a
/// `PointValues.Relation`. The traversal prunes a cell reported
/// [`Relation::CellOutsideQuery`], accepts every document in one reported
/// [`Relation::CellInsideQuery`] without inspecting individual points, and
/// descends into one reported [`Relation::CellCrossesQuery`].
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
    data: Vec<u8>,
    root: usize,
    config: BKDConfig,
    point_count: usize,
    doc_count: usize,
}

impl BKDReader {
    /// Wraps an already-serialized tree (the own-native layout) whose root is
    /// the first byte.
    pub(crate) fn from_bytes(
        data: Vec<u8>,
        config: BKDConfig,
        point_count: usize,
        doc_count: usize,
    ) -> Self {
        BKDReader {
            data,
            root: 0,
            config,
            point_count,
            doc_count,
        }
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

    /// The tree's own-native serialized bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Visits every point inside the inclusive range `[min, max]`.
    ///
    /// `min` and `max` are packed points (`num_dims * bytes_per_dim` bytes).
    /// The visitor receives the point's document and packed value and returns
    /// `false` to stop the traversal early. Order is not specified.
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
        let _ = self.visit(self.root, 0, min, max, visitor);
    }

    /// Visits every point in the tree.
    pub fn visit_all(&self, visitor: &mut impl FnMut(i32, &[u8]) -> bool) {
        let bpp = self.config.bytes_per_point();
        let min = vec![0u8; bpp];
        let max = vec![0xFFu8; bpp];
        self.intersect(&min, &max, visitor);
    }

    /// Walks the tree, letting `visitor` prune, accept and descend,
    /// Lucene's `BKDReader.intersect(IntersectVisitor)`.
    ///
    /// Unlike [`intersect`](BKDReader::intersect), which takes the box to look
    /// for, this lets the visitor decide how each cell relates to an arbitrary
    /// query — the shape queries need a cell that their region contains, or that
    /// contains their region, handled differently from one it cuts through.
    ///
    /// The first cell is the tree's own bounding box, Lucene's
    /// `PointValues.getMinPackedValue`/`getMaxPackedValue`, so a visitor that
    /// accepts a whole cell can accept the entire tree in one step. It has to be
    /// the bounding box of the values rather than the whole byte space: a
    /// cartesian encoding's extreme sortable bytes decode to `NaN`, which no
    /// relation can be computed against.
    pub fn intersect_visitor(&self, visitor: &mut impl IntersectVisitor) {
        if self.point_count == 0 {
            return;
        }
        let (mut min, mut max) = self.packed_bounds();
        self.visit_with_cells(self.root, 0, &mut min, &mut max, visitor);
    }

    /// The tightest box containing every point, as its two opposite corners.
    ///
    /// Narrowed by descending the tree, the same way
    /// [`visit_with_cells`](BKDReader::visit_with_cells) narrows a cell. The
    /// running corners start at the byte strings no value can be smaller (or
    /// larger) than, and each leaf folds in the extremes of its points, so the
    /// result is the componentwise minimum and maximum of every value — a corner
    /// the point comparisons can be run against.
    pub fn packed_bounds(&self) -> (Vec<u8>, Vec<u8>) {
        let bpp = self.config.bytes_per_point();
        if self.point_count == 0 {
            return (vec![0u8; bpp], vec![0u8; bpp]);
        }
        let mut min = vec![0xFFu8; bpp];
        let mut max = vec![0x00u8; bpp];
        self.narrow_bounds(self.root, 0, &mut min, &mut max);
        (min, max)
    }

    /// Narrows `min`/`max` to the bounding box of the subtree at `offset`.
    fn narrow_bounds(&self, offset: usize, depth: usize, min: &mut [u8], max: &mut [u8]) {
        if depth > MAX_DEPTH || offset >= self.data.len() {
            return;
        }
        let bpd = self.config.bytes_per_dim;
        if self.data[offset] == 0 {
            if offset + 18 + bpd > self.data.len() {
                return;
            }
            let dim = self.data[offset + 1] as usize;
            if dim >= self.config.num_dims {
                return;
            }
            let left = u64::from_le_bytes(self.data[offset + 2..offset + 10].try_into().unwrap());
            let right = u64::from_le_bytes(self.data[offset + 10..offset + 18].try_into().unwrap());
            if left as usize <= offset || right <= left {
                return;
            }
            let split = self.data[offset + 18..offset + 18 + bpd].to_vec();
            let range = dim * bpd..(dim + 1) * bpd;

            let saved = max[range.clone()].to_vec();
            max[range.clone()].copy_from_slice(&split);
            self.narrow_bounds(left as usize, depth + 1, min, max);
            max[range.clone()].copy_from_slice(&saved);

            let saved = min[range.clone()].to_vec();
            min[range.clone()].copy_from_slice(&split);
            increment(&mut min[range.clone()]);
            self.narrow_bounds(right as usize, depth + 1, min, max);
            min[range].copy_from_slice(&saved);
        } else {
            if offset + 5 > self.data.len() {
                return;
            }
            let count =
                u32::from_le_bytes(self.data[offset + 1..offset + 5].try_into().unwrap()) as usize;
            let bpp = self.config.bytes_per_point();
            let mut pos = offset + 5;
            let tree_end = self.data.len();
            for _ in 0..count {
                if pos + bpp + 4 > tree_end {
                    return;
                }
                let value = &self.data[pos..pos + bpp];
                pos += bpp + 4;
                for dim in 0..self.config.num_dims {
                    let range = dim * bpd..(dim + 1) * bpd;
                    if value[range.clone()] < min[range.clone()] {
                        min[range.clone()].copy_from_slice(&value[range.clone()]);
                    }
                    if value[range.clone()] > max[range.clone()] {
                        max[range.clone()].copy_from_slice(&value[range.clone()]);
                    }
                }
            }
        }
    }

    /// Recursive descent; returns `false` to stop.
    fn visit(
        &self,
        offset: usize,
        depth: usize,
        min: &[u8],
        max: &[u8],
        visitor: &mut impl FnMut(i32, &[u8]) -> bool,
    ) -> bool {
        // Guard against a truncated or malformed tree, and cap the depth so a
        // crafted tree with cyclic child offsets cannot overflow the stack.
        if depth > MAX_DEPTH || offset >= self.data.len() {
            return true;
        }
        let bpd = self.config.bytes_per_dim;
        if self.data[offset] == 0 {
            if offset + 18 + bpd > self.data.len() {
                return true;
            }
            let dim = self.data[offset + 1] as usize;
            if dim >= self.config.num_dims {
                return true;
            }
            let left = u64::from_le_bytes(self.data[offset + 2..offset + 10].try_into().unwrap());
            let right = u64::from_le_bytes(self.data[offset + 10..offset + 18].try_into().unwrap());
            // Children are always written after their parent, and the left child
            // before the right; a child that does not advance is a cycle.
            if left as usize <= offset || right <= left {
                return true;
            }
            let split = &self.data[offset + 18..offset + 18 + bpd];
            let qmin = &min[dim * bpd..(dim + 1) * bpd];
            let qmax = &max[dim * bpd..(dim + 1) * bpd];
            if qmax <= split {
                self.visit(left as usize, depth + 1, min, max, visitor)
            } else if qmin > split {
                self.visit(right as usize, depth + 1, min, max, visitor)
            } else {
                self.visit(left as usize, depth + 1, min, max, visitor)
                    && self.visit(right as usize, depth + 1, min, max, visitor)
            }
        } else {
            if offset + 5 > self.data.len() {
                return true;
            }
            let count =
                u32::from_le_bytes(self.data[offset + 1..offset + 5].try_into().unwrap()) as usize;
            let bpp = self.config.bytes_per_point();
            let mut pos = offset + 5;
            let tree_end = self.data.len();
            for _ in 0..count {
                if pos + bpp + 4 > tree_end {
                    return true;
                }
                let value = &self.data[pos..pos + bpp];
                pos += bpp;
                let doc = i32::from_le_bytes(self.data[pos..pos + 4].try_into().unwrap());
                pos += 4;
                if Self::contains(min, max, value, &self.config) && !visitor(doc, value) {
                    return false;
                }
            }
            true
        }
    }

    /// Whether `value` lies inside `[min, max]` on every dimension.
    fn contains(min: &[u8], max: &[u8], value: &[u8], config: &BKDConfig) -> bool {
        let bpd = config.bytes_per_dim;
        (0..config.num_dims).all(|dim| {
            let range = dim * bpd..(dim + 1) * bpd;
            let v = &value[range.clone()];
            v >= &min[range.clone()] && v <= &max[range]
        })
    }

    /// Recursive descent for [`intersect_visitor`](BKDReader::intersect_visitor),
    /// narrowing `min`/`max` to the current cell as it goes.
    fn visit_with_cells(
        &self,
        offset: usize,
        depth: usize,
        min: &mut [u8],
        max: &mut [u8],
        visitor: &mut impl IntersectVisitor,
    ) {
        if depth > MAX_DEPTH || offset >= self.data.len() {
            return;
        }
        match visitor.compare(min, max) {
            Relation::CellOutsideQuery => return,
            Relation::CellInsideQuery => {
                self.visit_cell_docs(offset, depth, visitor);
                return;
            }
            Relation::CellCrossesQuery => {}
        }

        let bpd = self.config.bytes_per_dim;
        if self.data[offset] == 0 {
            if offset + 18 + bpd > self.data.len() {
                return;
            }
            let dim = self.data[offset + 1] as usize;
            if dim >= self.config.num_dims {
                return;
            }
            let left = u64::from_le_bytes(self.data[offset + 2..offset + 10].try_into().unwrap());
            let right = u64::from_le_bytes(self.data[offset + 10..offset + 18].try_into().unwrap());
            // Children are always written after their parent, and the left child
            // before the right; a child that does not advance is a cycle.
            if left as usize <= offset || right <= left {
                return;
            }
            let split = &self.data[offset + 18..offset + 18 + bpd];
            let range = dim * bpd..(dim + 1) * bpd;

            // The left child holds the values `<= split`, the right the ones
            // strictly greater.
            let saved = max[range.clone()].to_vec();
            max[range.clone()].copy_from_slice(split);
            self.visit_with_cells(left as usize, depth + 1, min, max, visitor);
            max[range.clone()].copy_from_slice(&saved);

            let saved = min[range.clone()].to_vec();
            min[range.clone()].copy_from_slice(split);
            increment(&mut min[range.clone()]);
            self.visit_with_cells(right as usize, depth + 1, min, max, visitor);
            min[range].copy_from_slice(&saved);
        } else {
            if offset + 5 > self.data.len() {
                return;
            }
            let count =
                u32::from_le_bytes(self.data[offset + 1..offset + 5].try_into().unwrap()) as usize;
            let bpp = self.config.bytes_per_point();
            let mut pos = offset + 5;
            let tree_end = self.data.len();
            for _ in 0..count {
                if pos + bpp + 4 > tree_end {
                    return;
                }
                let value = &self.data[pos..pos + bpp];
                pos += bpp;
                let doc = i32::from_le_bytes(self.data[pos..pos + 4].try_into().unwrap());
                pos += 4;
                // A point in a leaf lies inside the leaf's cell by construction.
                visitor.visit_point(doc, value);
            }
        }
    }

    /// Reports every document under a cell the visitor accepted as a whole.
    fn visit_cell_docs(&self, offset: usize, depth: usize, visitor: &mut impl IntersectVisitor) {
        if depth > MAX_DEPTH || offset >= self.data.len() {
            return;
        }
        if self.data[offset] == 0 {
            if offset + 18 + self.config.bytes_per_dim > self.data.len() {
                return;
            }
            let left = u64::from_le_bytes(self.data[offset + 2..offset + 10].try_into().unwrap());
            let right = u64::from_le_bytes(self.data[offset + 10..offset + 18].try_into().unwrap());
            if left as usize <= offset || right <= left {
                return;
            }
            self.visit_cell_docs(left as usize, depth + 1, visitor);
            self.visit_cell_docs(right as usize, depth + 1, visitor);
        } else {
            if offset + 5 > self.data.len() {
                return;
            }
            let count =
                u32::from_le_bytes(self.data[offset + 1..offset + 5].try_into().unwrap()) as usize;
            let bpp = self.config.bytes_per_point();
            let mut pos = offset + 5 + bpp;
            let tree_end = self.data.len();
            for _ in 0..count {
                if pos + 4 > tree_end {
                    return;
                }
                let doc = i32::from_le_bytes(self.data[pos..pos + 4].try_into().unwrap());
                pos += bpp + 4;
                visitor.visit_doc(doc);
            }
        }
    }
}

/// Adds one to a big-endian byte string in place.
///
/// The split value a tree stores is always smaller than the largest value it
/// holds, so the increment never runs off the end; a saturating fallback keeps
/// a crafted tree from wrapping the cell around.
fn increment(bytes: &mut [u8]) {
    for byte in bytes.iter_mut().rev() {
        let (next, carry) = byte.overflowing_add(1);
        *byte = next;
        if !carry {
            return;
        }
    }
    bytes.fill(0xFF);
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
        writer.build().unwrap()
    }

    fn collect(reader: &BKDReader, values: &[i32], lo: i32, hi: i32) -> Vec<i32> {
        let min = int_to_sortable_bytes(lo);
        let max = int_to_sortable_bytes(hi);
        let mut docs = Vec::new();
        reader.intersect(&min, &max, &mut |doc, value| {
            assert_eq!(
                sortable_bytes_to_int(value),
                values[doc as usize],
                "visitor reported the wrong value for doc {doc}"
            );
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

    fn lcg(seed: &mut u64) -> u64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *seed >> 33
    }

    #[test]
    fn range_queries_match_brute_force() {
        let mut seed = 0x1234_5678u64;
        let values: Vec<i32> = (0..1000)
            .map(|_| (lcg(&mut seed) as i32).wrapping_sub(1 << 30))
            .collect();
        let reader = tree_from(&values, 16);

        assert_eq!(reader.point_count(), 1000);
        assert_eq!(reader.doc_count(), 1000);

        for _ in 0..200 {
            let a = (lcg(&mut seed) as i32).wrapping_sub(1 << 30);
            let b = (lcg(&mut seed) as i32).wrapping_sub(1 << 30);
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            assert_eq!(
                collect(&reader, &values, lo, hi),
                brute(&values, lo, hi),
                "range [{lo},{hi}]"
            );
        }

        // Exact point queries.
        for &v in values.iter().take(50) {
            assert_eq!(collect(&reader, &values, v, v), brute(&values, v, v));
        }
    }

    /// A box query over the visitor API, mirroring Lucene's `PointRangeQuery`.
    struct BoxVisitor<'a> {
        min: &'a [u8],
        max: &'a [u8],
        bytes_per_dim: usize,
        docs: Vec<i32>,
    }

    impl IntersectVisitor for BoxVisitor<'_> {
        fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation {
            let bpd = self.bytes_per_dim;
            let dims = self.min.len() / bpd;
            let mut outside = false;
            let mut inside = true;
            for dim in 0..dims {
                let range = dim * bpd..(dim + 1) * bpd;
                if max[range.clone()] < self.min[range.clone()]
                    || min[range.clone()] > self.max[range.clone()]
                {
                    outside = true;
                } else if min[range.clone()] < self.min[range.clone()]
                    || max[range.clone()] > self.max[range.clone()]
                {
                    inside = false;
                }
            }
            if outside {
                Relation::CellOutsideQuery
            } else if inside {
                Relation::CellInsideQuery
            } else {
                Relation::CellCrossesQuery
            }
        }

        fn visit_doc(&mut self, doc: i32) {
            self.docs.push(doc);
        }

        fn visit_point(&mut self, doc: i32, packed_value: &[u8]) {
            let bpd = self.bytes_per_dim;
            let dims = self.min.len() / bpd;
            let contained = (0..dims).all(|dim| {
                let range = dim * bpd..(dim + 1) * bpd;
                packed_value[range.clone()] >= self.min[range.clone()]
                    && packed_value[range.clone()] <= self.max[range.clone()]
            });
            if contained {
                self.docs.push(doc);
            }
        }
    }

    #[test]
    fn the_visitor_walk_matches_the_box_walk() {
        let mut seed = 0x9E37_79B9u64;
        let values: Vec<i32> = (0..1000)
            .map(|_| (lcg(&mut seed) as i32).wrapping_sub(1 << 30))
            .collect();
        let reader = tree_from(&values, 16);

        for _ in 0..200 {
            let a = (lcg(&mut seed) as i32).wrapping_sub(1 << 30);
            let b = (lcg(&mut seed) as i32).wrapping_sub(1 << 30);
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            let min = int_to_sortable_bytes(lo);
            let max = int_to_sortable_bytes(hi);
            let mut visitor = BoxVisitor {
                min: &min,
                max: &max,
                bytes_per_dim: 4,
                docs: Vec::new(),
            };
            reader.intersect_visitor(&mut visitor);
            visitor.docs.sort_unstable();
            assert_eq!(visitor.docs, brute(&values, lo, hi), "range [{lo},{hi}]");
        }
    }

    #[test]
    fn the_visitor_walk_handles_several_dimensions() {
        // Two-dimensional points, so the walk has to narrow one dimension at a
        // time.
        let config = BKDConfig::new(2, 4).with_max_points_in_leaf(8);
        let mut writer = BKDWriter::new(config).unwrap();
        let mut points = Vec::new();
        let mut seed = 0x00C0_FFEEu64;
        for doc in 0..300 {
            let x = (lcg(&mut seed) % 100) as i32;
            let y = (lcg(&mut seed) % 100) as i32;
            let mut packed = Vec::new();
            packed.extend_from_slice(&int_to_sortable_bytes(x));
            packed.extend_from_slice(&int_to_sortable_bytes(y));
            writer.add(&packed, doc).unwrap();
            points.push((x, y));
        }
        let reader = writer.build().unwrap();

        let mut min = Vec::new();
        min.extend_from_slice(&int_to_sortable_bytes(20));
        min.extend_from_slice(&int_to_sortable_bytes(30));
        let mut max = Vec::new();
        max.extend_from_slice(&int_to_sortable_bytes(70));
        max.extend_from_slice(&int_to_sortable_bytes(60));

        let mut visitor = BoxVisitor {
            min: &min,
            max: &max,
            bytes_per_dim: 4,
            docs: Vec::new(),
        };
        reader.intersect_visitor(&mut visitor);
        visitor.docs.sort_unstable();

        let expected: Vec<i32> = points
            .iter()
            .enumerate()
            .filter(|(_, (x, y))| (20..=70).contains(x) && (30..=60).contains(y))
            .map(|(doc, _)| doc as i32)
            .collect();
        assert_eq!(visitor.docs, expected);
    }

    #[test]
    fn duplicates_and_identical_points_are_handled() {
        // All points identical: no split is possible, so it must stay a leaf.
        let values = vec![42i32; 100];
        let reader = tree_from(&values, 16);
        assert_eq!(collect(&reader, &values, 42, 42).len(), 100);
        assert!(collect(&reader, &values, 0, 41).is_empty());
        assert!(collect(&reader, &values, 43, 100).is_empty());

        // Mixed duplicates, exercising the equal-run split path.
        let mut values = Vec::new();
        for v in [1, 1, 1, 2, 2, 3, 3, 3, 3, 4, 5, 5] {
            values.push(v);
        }
        let reader = tree_from(&values, 2);
        for lo in -1..=6 {
            for hi in lo..=6 {
                assert_eq!(
                    collect(&reader, &values, lo, hi),
                    brute(&values, lo, hi),
                    "[{lo},{hi}]"
                );
            }
        }
    }

    #[test]
    fn two_dimension_points() {
        let mut seed = 0x9e37_79b9u64;
        let points: Vec<(i32, i32)> = (0..600)
            .map(|_| {
                let x = (lcg(&mut seed) as i32) % 100 - 50;
                let y = (lcg(&mut seed) as i32) % 100 - 50;
                (x, y)
            })
            .collect();
        let mut writer = BKDWriter::new(BKDConfig::new(2, 4).with_max_points_in_leaf(8)).unwrap();
        for (doc, &(x, y)) in points.iter().enumerate() {
            let mut value = Vec::new();
            value.extend_from_slice(&int_to_sortable_bytes(x));
            value.extend_from_slice(&int_to_sortable_bytes(y));
            writer.add(&value, doc as i32).unwrap();
        }
        let reader = writer.build().unwrap();

        for _ in 0..100 {
            let x1 = (lcg(&mut seed) as i32) % 100 - 50;
            let x2 = (lcg(&mut seed) as i32) % 100 - 50;
            let y1 = (lcg(&mut seed) as i32) % 100 - 50;
            let y2 = (lcg(&mut seed) as i32) % 100 - 50;
            let (xlo, xhi) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
            let (ylo, yhi) = if y1 <= y2 { (y1, y2) } else { (y2, y1) };
            let mut min = Vec::new();
            min.extend_from_slice(&int_to_sortable_bytes(xlo));
            min.extend_from_slice(&int_to_sortable_bytes(ylo));
            let mut max = Vec::new();
            max.extend_from_slice(&int_to_sortable_bytes(xhi));
            max.extend_from_slice(&int_to_sortable_bytes(yhi));

            let mut got = Vec::new();
            reader.intersect(&min, &max, &mut |doc, _| {
                got.push(doc);
                true
            });
            got.sort_unstable();

            let expected: Vec<i32> = points
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    let (x, y) = **p;
                    x >= xlo && x <= xhi && y >= ylo && y <= yhi
                })
                .map(|(doc, _)| doc as i32)
                .collect();
            assert_eq!(got, expected, "box x[{xlo},{xhi}] y[{ylo},{yhi}]");
        }
    }

    #[test]
    fn empty_tree_yields_nothing() {
        let reader = BKDWriter::new(BKDConfig::new(1, 4))
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(reader.point_count(), 0);
        assert_eq!(reader.doc_count(), 0);
        let mut seen = 0;
        reader.visit_all(&mut |_, _| {
            seen += 1;
            true
        });
        assert_eq!(seen, 0);
        assert!(collect(&reader, &[], 0, 100).is_empty());
    }

    #[test]
    fn visitor_can_stop_early() {
        let values: Vec<i32> = (0..500).collect();
        let reader = tree_from(&values, 16);
        let mut seen = 0;
        reader.visit_all(&mut |_, _| {
            seen += 1;
            false
        });
        assert_eq!(seen, 1);
    }

    #[test]
    fn add_rejects_bad_points() {
        let mut writer = BKDWriter::new(BKDConfig::new(1, 4)).unwrap();
        assert!(writer.add(&[0, 0, 0], 0).is_err()); // wrong length
        assert!(writer.add(&int_to_sortable_bytes(1), -1).is_err()); // negative doc
        writer.add(&int_to_sortable_bytes(1), 5).unwrap();
        assert!(writer.add(&int_to_sortable_bytes(2), 4).is_err()); // descending doc
        writer.add(&int_to_sortable_bytes(2), 6).unwrap();
        assert_eq!(writer.point_count(), 2);
    }

    #[test]
    fn config_is_validated() {
        assert!(BKDWriter::new(BKDConfig::new(0, 4)).is_err());
        assert!(BKDWriter::new(BKDConfig::new(MAX_DIMS + 1, 4)).is_err());
        assert!(BKDWriter::new(BKDConfig::new(1, 0)).is_err());
        assert!(BKDWriter::new(BKDConfig::new(1, 4).with_max_points_in_leaf(0)).is_err());
    }

    #[test]
    fn cyclic_child_offsets_are_guarded() {
        // An inner node whose left and right offsets point back at itself.
        let mut data = vec![0u8]; // inner node
        data.push(0); // split dimension
        data.extend_from_slice(&0u64.to_le_bytes()); // left = 0 (self)
        data.extend_from_slice(&0u64.to_le_bytes()); // right = 0 (self)
        data.extend_from_slice(&[0u8; 4]); // split value
        let reader = BKDReader::from_bytes(data, BKDConfig::new(1, 4), 0, 0);

        // A range straddling the split takes the "both" branch; the guard must
        // stop the cycle instead of recursing forever.
        let mut seen = 0;
        reader.intersect(&[0, 0, 0, 0], &[0xFF, 0xFF, 0xFF, 0xFF], &mut |_, _| {
            seen += 1;
            true
        });
        assert_eq!(seen, 0);
    }

    #[test]
    fn truncated_tree_does_not_panic() {
        // An inner header cut off before its child offsets.
        let reader = BKDReader::from_bytes(vec![0u8, 0, 1, 2], BKDConfig::new(1, 4), 0, 0);
        reader.intersect(&[0; 4], &[0xFF; 4], &mut |_, _| true);

        // A leaf whose declared count runs past the buffer.
        let mut data = vec![1u8];
        data.extend_from_slice(&9u32.to_le_bytes());
        let reader = BKDReader::from_bytes(data, BKDConfig::new(1, 4), 0, 0);
        reader.intersect(&[0; 4], &[0xFF; 4], &mut |_, _| true);
    }
}
