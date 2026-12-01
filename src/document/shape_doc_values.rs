//! Packed binary doc values for shapes, Lucene's `ShapeDocValues`.
//!
//! A shape field can store its geometry as a points tree (see
//! [`spatial_query`](super::spatial_query)) or, compactly, as one binary doc
//! value per document. The doc value keeps the tessellation as a binary tree
//! serialized in depth-first order, each node's bounding box and triangle
//! written as deltas from its parent's maximum corner, so the small integers a
//! variable-length encoding stores are the small ones.
//!
//! The tree is not a search structure the way a points tree is: a doc-values
//! query walks one document's tree to decide that document's relation with the
//! query region. It is a compressed layout of the same tessellation the indexed
//! form holds, and the combination a query needs is the same: the region either
//! misses the shape's bounding box, contains it, crosses some triangle of it, or
//! crosses none.
//!
//! Lucene splits this into `ShapeDocValues` plus a latitude/longitude and a
//! cartesian subclass that supply the coordinate encoding; ruscene picks the
//! encoding with a [`Coord`] at construction and keeps one type.
//!
//! One detail cannot be byte-for-byte: Lucene partitions the nodes with an
//! introspective quickselect, and this sorts the sub-range instead. The tree
//! that results is a different but equally valid one, so the serialized value
//! packs differently while the relation it answers is the same.

use crate::error::{Error, Result};
use crate::geo::Triangle;
use crate::geo::component_2d::Component2D;
use crate::index::Relation;
use crate::search::{IndexSearcher, Query};
use crate::store::{ByteArrayDataInput, ByteArrayDataOutput, DataInput, DataOutput};

use super::shape_field::{DecodedTriangle, QueryRelation, TriangleType};
use super::spatial_query::Coord;

/// The doc-values format version, Lucene's `ShapeDocValues.VERSION`.
const VERSION: u8 = 0;

/// The byte length of a variable-length long, Lucene's `ShapeDocValues.vLongSize`.
fn v_long_size(value: i64) -> i32 {
    let mut remaining = value;
    let mut size = 0;
    while (remaining & !0x7F_i64) != 0 {
        remaining = ((remaining as u64) >> 7) as i64;
        size += 1;
    }
    size + 1
}

/// The byte length of a variable-length int, Lucene's `ShapeDocValues.vIntSize`.
fn v_int_size(value: i32) -> i32 {
    let mut remaining = value;
    let mut size = 0;
    while (remaining & !0x7F_i32) != 0 {
        remaining = ((remaining as u32) >> 7) as i32;
        size += 1;
    }
    size + 1
}

/// The Lucene ordinal of a triangle type, its `TYPE.ordinal()`.
fn type_ordinal(triangle_type: TriangleType) -> i32 {
    match triangle_type {
        TriangleType::Point => 0,
        TriangleType::Line => 1,
        TriangleType::Triangle => 2,
    }
}

/// The triangle type for a Lucene ordinal, `TYPE.values()[ordinal]`.
fn type_from_ordinal(ordinal: i32) -> Result<TriangleType> {
    match ordinal {
        0 => Ok(TriangleType::Point),
        1 => Ok(TriangleType::Line),
        2 => Ok(TriangleType::Triangle),
        _ => Err(Error::illegal_argument(format!(
            "invalid triangle type ordinal [{ordinal}] in a shape doc value"
        ))),
    }
}

/// One node of the doc-value tree, Lucene's `ShapeDocValues.TreeNode`.
struct TreeNode {
    /// The triangle this node was built from.
    triangle: DecodedTriangle,
    /// The centroid running stat, in component space, weighted by length or area.
    mid_x: f64,
    /// The y counterpart of [`mid_x`](TreeNode::mid_x).
    mid_y: f64,
    /// The triangle's area in encoded space, Lucene's `signedArea`.
    signed_area: f64,
    /// The triangle's length in encoded space, Lucene's `length`.
    length: f64,
    /// The highest-dimensional type of this node's subtree.
    highest_type: TriangleType,
    /// The subtree bounding box, in encoded space.
    min_x: i32,
    /// See [`min_x`](TreeNode::min_x).
    max_x: i32,
    /// See [`min_x`](TreeNode::min_x).
    min_y: i32,
    /// See [`min_x`](TreeNode::min_x).
    max_y: i32,
    /// The left subtree, if any.
    left: Option<usize>,
    /// The right subtree, if any.
    right: Option<usize>,
    /// The parent node, if any.
    parent: Option<usize>,
    /// The serialized size of this node's subtree, Lucene's `byteSize`.
    byte_size: i32,
}

impl TreeNode {
    /// Builds a node from a triangle, computing its centroid stat and bounding
    /// box, Lucene's `TreeNode(ShapeField.DecodedTriangle)`.
    fn new(triangle: DecodedTriangle, coord: Coord) -> TreeNode {
        let ax = coord.x(triangle.a_x);
        let ay = coord.y(triangle.a_y);
        let (mid_x, mid_y, signed_area, length) = match triangle.triangle_type {
            TriangleType::Point => (ax, ay, 0.0, 0.0),
            TriangleType::Line => {
                let bx = coord.x(triangle.b_x);
                let by = coord.y(triangle.b_y);
                let length = (ax - bx).hypot(ay - by);
                (
                    (0.5 * (ax + bx)) * length,
                    (0.5 * (ay + by)) * length,
                    0.0,
                    length,
                )
            }
            TriangleType::Triangle => {
                let bx = coord.x(triangle.b_x);
                let by = coord.y(triangle.b_y);
                let cx = coord.x(triangle.c_x);
                let cy = coord.y(triangle.c_y);
                let signed_area = (0.5 * ((bx - ax) * (cy - ay) - (cx - ax) * (by - ay))).abs();
                (
                    ((ax + bx + cx) / 3.0) * signed_area,
                    ((ay + by + cy) / 3.0) * signed_area,
                    signed_area,
                    0.0,
                )
            }
        };
        TreeNode {
            min_x: triangle.a_x.min(triangle.b_x).min(triangle.c_x),
            max_x: triangle.a_x.max(triangle.b_x).max(triangle.c_x),
            min_y: triangle.a_y.min(triangle.b_y).min(triangle.c_y),
            max_y: triangle.a_y.max(triangle.b_y).max(triangle.c_y),
            triangle,
            mid_x,
            mid_y,
            signed_area,
            length,
            highest_type: TriangleType::Point,
            left: None,
            right: None,
            parent: None,
            byte_size: 1,
        }
    }
}

/// The serialized size of a node's component, Lucene's `computeComponentSize`.
fn component_size(triangle: &DecodedTriangle, max_x: i32, max_y: i32) -> i32 {
    let mut size = 0;
    size += v_long_size(i64::from(max_x) - i64::from(triangle.a_x));
    size += v_long_size(i64::from(max_y) - i64::from(triangle.a_y));
    if triangle.triangle_type != TriangleType::Point {
        size += v_long_size(i64::from(max_x) - i64::from(triangle.b_x));
        size += v_long_size(i64::from(max_y) - i64::from(triangle.b_y));
    }
    if triangle.triangle_type == TriangleType::Triangle {
        size += v_long_size(i64::from(max_x) - i64::from(triangle.c_x));
        size += v_long_size(i64::from(max_y) - i64::from(triangle.c_y));
    }
    size
}

/// The two integers a node is sorted by when the tree is built,
/// Lucene's `createTree` comparator.
fn sort_key(node: &TreeNode, split_x: bool) -> (i32, i32) {
    if split_x {
        (node.min_x, node.max_x)
    } else {
        (node.min_y, node.max_y)
    }
}

/// Builds the tree and returns the node arena plus the pre-order node indices,
/// Lucene's `ShapeDocValues.buildTree`.
fn build_tree(
    tessellation: &[DecodedTriangle],
    coord: Coord,
) -> Result<(Vec<TreeNode>, Vec<usize>)> {
    if tessellation.is_empty() {
        return Err(Error::illegal_argument("tessellation must not be empty"));
    }
    let mut nodes: Vec<TreeNode> = tessellation
        .iter()
        .map(|triangle| TreeNode::new(*triangle, coord))
        .collect();
    let mut dfs: Vec<usize> = Vec::with_capacity(nodes.len());
    if nodes.len() == 1 {
        let node = &mut nodes[0];
        if node.triangle.triangle_type == TriangleType::Line {
            if node.length != 0.0 {
                node.mid_x /= node.length;
                node.mid_y /= node.length;
            }
        } else if node.triangle.triangle_type == TriangleType::Triangle && node.signed_area != 0.0 {
            node.mid_x /= node.signed_area;
            node.mid_y /= node.signed_area;
        }
        node.highest_type = node.triangle.triangle_type;
        dfs.push(0);
        return Ok((nodes, dfs));
    }

    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    let mut total_signed_area = 0.0;
    let mut total_length = 0.0;
    let (mut num_x_pnt, mut num_y_pnt) = (0.0, 0.0);
    let (mut num_x_lin, mut num_y_lin) = (0.0, 0.0);
    let (mut num_x_ply, mut num_y_ply) = (0.0, 0.0);
    let mut highest_type = TriangleType::Point;
    for node in &nodes {
        min_x = min_x.min(node.min_x);
        min_y = min_y.min(node.min_y);
        max_x = max_x.max(node.max_x);
        max_y = max_y.max(node.max_y);
        total_signed_area += node.signed_area;
        total_length += node.length;
        match node.triangle.triangle_type {
            TriangleType::Point => {
                num_x_pnt += node.mid_x;
                num_y_pnt += node.mid_y;
            }
            TriangleType::Line => {
                if highest_type == TriangleType::Point {
                    highest_type = TriangleType::Line;
                }
                num_x_lin += node.mid_x;
                num_y_lin += node.mid_y;
            }
            TriangleType::Triangle => {
                if highest_type != TriangleType::Triangle {
                    highest_type = TriangleType::Triangle;
                }
                num_x_ply += node.mid_x;
                num_y_ply += node.mid_y;
            }
        }
    }

    let count = nodes.len() as f64;
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    let last = nodes.len() as isize - 1;
    let root = create_tree(&mut nodes, &mut order, 0, last, false, None, &mut dfs)
        .expect("a non-empty range always yields a root");
    nodes[root].min_x = min_x;
    nodes[root].min_y = min_y;
    nodes[root].highest_type = highest_type;
    let root_node = &mut nodes[root];
    match highest_type {
        TriangleType::Point => {
            root_node.mid_x = num_x_pnt / count;
            root_node.mid_y = num_y_pnt / count;
        }
        TriangleType::Line => {
            root_node.mid_x = num_x_lin;
            root_node.mid_y = num_y_lin;
            if total_length != 0.0 {
                root_node.mid_x /= total_length;
                root_node.mid_y /= total_length;
            }
        }
        TriangleType::Triangle => {
            root_node.mid_x = num_x_ply;
            root_node.mid_y = num_y_ply;
            if total_signed_area != 0.0 {
                root_node.mid_x /= total_signed_area;
                root_node.mid_y /= total_signed_area;
            }
        }
    }
    Ok((nodes, dfs))
}

/// Builds the subtree over `order[low..=high]`, Lucene's `createTree`.
fn create_tree(
    nodes: &mut [TreeNode],
    order: &mut [usize],
    low: isize,
    high: isize,
    split_x: bool,
    parent: Option<usize>,
    dfs: &mut Vec<usize>,
) -> Option<usize> {
    if low > high {
        return None;
    }
    let mid = (low + high) / 2;
    if low < high {
        let (start, end) = (low as usize, high as usize);
        order[start..=end].sort_by(|&a, &b| {
            let (a1, a2) = sort_key(&nodes[a], split_x);
            let (b1, b2) = sort_key(&nodes[b], split_x);
            a1.cmp(&b1).then_with(|| a2.cmp(&b2))
        });
    }
    let index = order[mid as usize];
    dfs.push(index);
    nodes[index].parent = parent;

    let left = create_tree(nodes, order, low, mid - 1, !split_x, Some(index), dfs);
    let right = create_tree(nodes, order, mid + 1, high, !split_x, Some(index), dfs);
    nodes[index].left = left;
    nodes[index].right = right;

    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        nodes[index].min_x,
        nodes[index].min_y,
        nodes[index].max_x,
        nodes[index].max_y,
    );
    for child in [left, right].into_iter().flatten() {
        min_x = min_x.min(nodes[child].min_x);
        min_y = min_y.min(nodes[child].min_y);
        max_x = max_x.max(nodes[child].max_x);
        max_y = max_y.max(nodes[child].max_y);
    }
    nodes[index].min_x = min_x;
    nodes[index].min_y = min_y;
    nodes[index].max_x = max_x;
    nodes[index].max_y = max_y;

    let mut extra = 0;
    for child in [left, right].into_iter().flatten() {
        {
            let node = &mut nodes[child];
            node.byte_size += v_long_size(i64::from(max_x) - i64::from(node.min_x));
            node.byte_size += v_long_size(i64::from(max_y) - i64::from(node.min_y));
            node.byte_size += v_long_size(i64::from(max_x) - i64::from(node.max_x));
            node.byte_size += v_long_size(i64::from(max_y) - i64::from(node.max_y));
            node.byte_size += component_size(&node.triangle, max_x, max_y);
        }
        extra += v_int_size(nodes[child].byte_size) + nodes[child].byte_size;
    }
    nodes[index].byte_size += extra;
    Some(index)
}

/// Serializes the tree, Lucene's `ShapeDocValues.Writer`.
fn write_tree(nodes: &[TreeNode], dfs: &[usize], coord: Coord) -> Result<Vec<u8>> {
    let mut out = ByteArrayDataOutput::with_capacity(dfs.len() * 24 + 16);
    // Write the encoding version and the number of terms (triangles).
    out.write_byte(VERSION)?;
    out.write_vint(dfs.len() as i32)?;

    // The root's bounding box is absolute, translated to positive values.
    let root = &nodes[dfs[0]];
    out.write_vlong(i64::from(root.min_x) - i64::from(i32::MIN))?;
    out.write_vlong(i64::from(root.max_x) - i64::from(i32::MIN))?;
    out.write_vlong(i64::from(root.min_y) - i64::from(i32::MIN))?;
    out.write_vlong(i64::from(root.max_y) - i64::from(i32::MIN))?;
    // The centroid, in encoded space, and the highest-dimensional type.
    out.write_vlong(i64::from(coord.encode_x(root.mid_x)?) - i64::from(i32::MIN))?;
    out.write_vlong(i64::from(coord.encode_y(root.mid_y)?) - i64::from(i32::MIN))?;
    out.write_vint(type_ordinal(root.highest_type))?;
    write_header(&mut out, root)?;
    write_component(&mut out, &root.triangle, root.max_x, root.max_y)?;

    // Every other node is described relative to its parent.
    for &index in &dfs[1..] {
        let node = &nodes[index];
        let parent = &nodes[node.parent.expect("a non-root node has a parent")];
        out.write_vint(node.byte_size)?;
        out.write_vlong(i64::from(parent.max_x) - i64::from(node.min_x))?;
        out.write_vlong(i64::from(parent.max_y) - i64::from(node.min_y))?;
        out.write_vlong(i64::from(parent.max_x) - i64::from(node.max_x))?;
        out.write_vlong(i64::from(parent.max_y) - i64::from(node.max_y))?;
        write_header(&mut out, node)?;
        write_component(&mut out, &node.triangle, parent.max_x, parent.max_y)?;
    }
    Ok(out.into_bytes())
}

/// Writes a node's one-byte header, Lucene's `writeHeader`.
fn write_header(out: &mut ByteArrayDataOutput, node: &TreeNode) -> Result<()> {
    let mut header = 0x00_i32;
    if node.right.is_some() {
        header |= 0x01;
    }
    if node.left.is_some() {
        header |= 0x02;
    }
    match node.triangle.triangle_type {
        TriangleType::Point => header |= 0x04,
        TriangleType::Line => header |= 0x08,
        TriangleType::Triangle => {}
    }
    if node.triangle.ab {
        header |= 0x10;
    }
    if node.triangle.bc {
        header |= 0x20;
    }
    if node.triangle.ca {
        header |= 0x40;
    }
    out.write_vint(header)?;
    Ok(())
}

/// Writes a node's component as deltas from a corner, Lucene's `writeComponent`.
fn write_component(
    out: &mut ByteArrayDataOutput,
    triangle: &DecodedTriangle,
    max_x: i32,
    max_y: i32,
) -> Result<()> {
    out.write_vlong(i64::from(max_x) - i64::from(triangle.a_x))?;
    out.write_vlong(i64::from(max_y) - i64::from(triangle.a_y))?;
    if triangle.triangle_type != TriangleType::Point {
        out.write_vlong(i64::from(max_x) - i64::from(triangle.b_x))?;
        out.write_vlong(i64::from(max_y) - i64::from(triangle.b_y))?;
    }
    if triangle.triangle_type == TriangleType::Triangle {
        out.write_vlong(i64::from(max_x) - i64::from(triangle.c_x))?;
        out.write_vlong(i64::from(max_y) - i64::from(triangle.c_y))?;
    }
    Ok(())
}

/// A node read back from a doc value, enough to relate it to a query region.
struct ReadNode {
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
    triangle: DecodedTriangle,
    left: Option<Box<ReadNode>>,
    right: Option<Box<ReadNode>>,
}

/// The header fields and tree of a decoded doc value,
/// Lucene's `ShapeDocValues.ShapeComparator` plus its `Reader`.
struct ParsedShapeDocValues {
    number_of_terms: i32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
    centroid_x: i32,
    centroid_y: i32,
    highest_dimension: TriangleType,
    root: ReadNode,
}

/// Reads one translated bounding-box or centroid value, Lucene's `readBBox`.
fn read_translated(input: &mut ByteArrayDataInput) -> Result<i32> {
    Ok((input.read_vlong()? + i64::from(i32::MIN)) as i32)
}

/// Reads the component type from a header, Lucene's `Header.readType`.
fn read_type(header: i32) -> Result<TriangleType> {
    if header & 0x04 != 0 {
        Ok(TriangleType::Point)
    } else if header & 0x08 != 0 {
        Ok(TriangleType::Line)
    } else if header & 0x0C == 0 {
        Ok(TriangleType::Triangle)
    } else {
        Err(Error::illegal_argument(
            "invalid component type in a shape doc value".to_string(),
        ))
    }
}

/// Whether a header marks a left subtree, Lucene's `Header.readHasLeftSubtree`.
fn read_has_left(header: i32) -> bool {
    header & 0x02 != 0
}

/// Whether a header marks a right subtree, Lucene's `Header.readHasRightSubtree`.
fn read_has_right(header: i32) -> bool {
    header & 0x01 != 0
}

/// Reads one component's vertices as deltas from a corner,
/// Lucene's `readComponent` inlined into the relate methods.
fn read_component(
    input: &mut ByteArrayDataInput,
    triangle_type: TriangleType,
    header: i32,
    max_x: i32,
    max_y: i32,
    a_x: i32,
) -> Result<DecodedTriangle> {
    let a_y = (i64::from(max_y) - input.read_vlong()?) as i32;
    let mut triangle = DecodedTriangle {
        a_x,
        a_y,
        b_x: a_x,
        b_y: a_y,
        c_x: a_x,
        c_y: a_y,
        ab: header & 0x10 != 0,
        bc: header & 0x20 != 0,
        ca: header & 0x40 != 0,
        triangle_type,
    };
    if triangle_type != TriangleType::Point {
        triangle.b_x = (i64::from(max_x) - input.read_vlong()?) as i32;
        triangle.b_y = (i64::from(max_y) - input.read_vlong()?) as i32;
    }
    if triangle_type == TriangleType::Triangle {
        triangle.c_x = (i64::from(max_x) - input.read_vlong()?) as i32;
        triangle.c_y = (i64::from(max_y) - input.read_vlong()?) as i32;
    }
    Ok(triangle)
}

/// Reads one non-root node, Lucene's `ShapeDocValues.Reader.relate`.
///
/// The relative maximum corner the node's own deltas are measured against is
/// `p_max_x`/`p_max_y`, its parent's maximum corner.
fn read_node(input: &mut ByteArrayDataInput, p_max_x: i32, p_max_y: i32) -> Result<ReadNode> {
    // Lucene uses the byte size to skip a subtree it does not need; a full read
    // consumes it and discards it.
    let _byte_size = input.read_vint()?;
    let min_x = (i64::from(p_max_x) - input.read_vlong()?) as i32;
    let min_y = (i64::from(p_max_y) - input.read_vlong()?) as i32;
    let max_x = (i64::from(p_max_x) - input.read_vlong()?) as i32;
    let max_y = (i64::from(p_max_y) - input.read_vlong()?) as i32;
    let header = input.read_vint()?;
    let triangle_type = read_type(header)?;
    let a_x = (i64::from(max_x) - input.read_vlong()?) as i32;
    let triangle = read_component(input, triangle_type, header, max_x, max_y, a_x)?;
    let left = if read_has_left(header) {
        Some(Box::new(read_node(input, max_x, max_y)?))
    } else {
        None
    };
    let right = if read_has_right(header) {
        Some(Box::new(read_node(input, max_x, max_y)?))
    } else {
        None
    };
    Ok(ReadNode {
        min_x,
        max_x,
        min_y,
        max_y,
        triangle,
        left,
        right,
    })
}

/// Reads a whole doc value, Lucene's `ShapeDocValues.ShapeComparator`.
fn parse_tree(input: &mut ByteArrayDataInput, _coord: Coord) -> Result<ParsedShapeDocValues> {
    let version = input.read_byte()?;
    if version != VERSION {
        return Err(Error::illegal_argument(format!(
            "unsupported shape doc value version [{version}]"
        )));
    }
    let number_of_terms = input.read_vint()?;
    let min_x = read_translated(input)?;
    let max_x = read_translated(input)?;
    let min_y = read_translated(input)?;
    let max_y = read_translated(input)?;
    let centroid_x = read_translated(input)?;
    let centroid_y = read_translated(input)?;
    let highest_dimension = type_from_ordinal(input.read_vint()?)?;

    let header = input.read_vint()?;
    let triangle_type = read_type(header)?;
    let a_x = (i64::from(max_x) - input.read_vlong()?) as i32;
    let triangle = read_component(input, triangle_type, header, max_x, max_y, a_x)?;
    let left = if read_has_left(header) {
        Some(Box::new(read_node(input, max_x, max_y)?))
    } else {
        None
    };
    let right = if read_has_right(header) {
        Some(Box::new(read_node(input, max_x, max_y)?))
    } else {
        None
    };
    Ok(ParsedShapeDocValues {
        number_of_terms,
        min_x,
        max_x,
        min_y,
        max_y,
        centroid_x,
        centroid_y,
        highest_dimension,
        root: ReadNode {
            min_x,
            max_x,
            min_y,
            max_y,
            triangle,
            left,
            right,
        },
    })
}

/// Relates the shape to a query region, Lucene's
/// `ShapeDocValues.ShapeComparator.relate`.
fn relate_shape(
    parsed: &ParsedShapeDocValues,
    component: &dyn Component2D,
    coord: Coord,
) -> Relation {
    let root = &parsed.root;
    let relation = component.relate(
        coord.x(root.min_x),
        coord.x(root.max_x),
        coord.y(root.min_y),
        coord.y(root.max_y),
    );
    if relation != Relation::CellCrossesQuery {
        return relation;
    }
    if relate_component(root, component, coord) == Relation::CellCrossesQuery {
        return Relation::CellCrossesQuery;
    }
    let mut result = Relation::CellOutsideQuery;
    if let Some(left) = &root.left {
        result = relate_inner(left, component, false, root.max_x, root.max_y, coord);
        if result == Relation::CellCrossesQuery {
            return Relation::CellCrossesQuery;
        }
    }
    if let Some(right) = &root.right
        && component.max_x() >= coord.x(root.min_x)
    {
        result = relate_inner(right, component, false, root.max_x, root.max_y, coord);
        if result == Relation::CellCrossesQuery {
            return Relation::CellCrossesQuery;
        }
    }
    result
}

/// Relates one node and its subtrees, Lucene's recursive `relate`.
fn relate_inner(
    node: &ReadNode,
    component: &dyn Component2D,
    split_x: bool,
    p_max_x: i32,
    p_max_y: i32,
    coord: Coord,
) -> Relation {
    if component.min_x() > coord.x(node.max_x) || component.min_y() > coord.y(node.max_y) {
        return Relation::CellOutsideQuery;
    }
    if relate_component(node, component, coord) == Relation::CellCrossesQuery {
        return Relation::CellCrossesQuery;
    }
    if let Some(left) = &node.left
        && relate_inner(left, component, !split_x, node.max_x, node.max_y, coord)
            == Relation::CellCrossesQuery
    {
        return Relation::CellCrossesQuery;
    }
    if let Some(right) = &node.right {
        let recurse = if split_x {
            component.max_x() >= coord.x(node.min_x)
        } else {
            component.max_y() >= coord.y(node.min_y)
        };
        if recurse
            && relate_inner(right, component, !split_x, node.max_x, node.max_y, coord)
                == Relation::CellCrossesQuery
        {
            return Relation::CellCrossesQuery;
        }
    }
    // The parent's maximum corner is unused by Lucene's relation either; it is
    // kept so the signature matches the traversal it mirrors.
    let _ = (p_max_x, p_max_y);
    Relation::CellOutsideQuery
}

/// Relates one component against the query region,
/// Lucene's `ShapeDocValues.ShapeComparator.relateComponent`.
fn relate_component(node: &ReadNode, component: &dyn Component2D, coord: Coord) -> Relation {
    let triangle = &node.triangle;
    let crosses = match triangle.triangle_type {
        TriangleType::Point => component.contains(coord.x(triangle.a_x), coord.y(triangle.a_y)),
        TriangleType::Line => component.intersects_line_segment(
            coord.x(triangle.a_x),
            coord.y(triangle.a_y),
            coord.x(triangle.b_x),
            coord.y(triangle.b_y),
        ),
        TriangleType::Triangle => component.intersects_triangle_points(
            coord.x(triangle.a_x),
            coord.y(triangle.a_y),
            coord.x(triangle.b_x),
            coord.y(triangle.b_y),
            coord.x(triangle.c_x),
            coord.y(triangle.c_y),
        ),
    };
    if crosses {
        Relation::CellCrossesQuery
    } else {
        Relation::CellOutsideQuery
    }
}

/// The tessellated triangles of a polygon as doc-value components, Lucene's
/// `LatLonShape.createDocValueField(String, Polygon, boolean)` and `XYShape`'s.
///
/// Lucene hands the second edge flag the *first* edge's value; the relation only
/// ever reads the vertices, so the flag is copied exactly as Lucene has it.
pub(crate) fn polygon_components(tessellation: &[Triangle]) -> Vec<DecodedTriangle> {
    tessellation
        .iter()
        .map(|triangle| DecodedTriangle {
            a_x: triangle.encoded_x(0),
            a_y: triangle.encoded_y(0),
            b_x: triangle.encoded_x(1),
            b_y: triangle.encoded_y(1),
            c_x: triangle.encoded_x(2),
            c_y: triangle.encoded_y(2),
            ab: triangle.is_edge_from_polygon(0),
            bc: triangle.is_edge_from_polygon(0),
            ca: triangle.is_edge_from_polygon(2),
            triangle_type: TriangleType::Triangle,
        })
        .collect()
}

/// A shape stored as one packed binary doc value, Lucene's `ShapeDocValues`.
///
/// Lucene reaches this through `LatLonShapeDocValues` and `XYShapeDocValues`,
/// which differ only in the coordinate encoding; ruscene picks the encoding with
/// [`ShapeDocValues::lat_lon`] or [`ShapeDocValues::xy`].
pub struct ShapeDocValues {
    coord: Coord,
    data: Vec<u8>,
    parsed: ParsedShapeDocValues,
}

impl ShapeDocValues {
    /// Packs a latitude/longitude tessellation, like Lucene's
    /// `LatLonShapeDocValues(List)`.
    pub fn lat_lon(tessellation: &[DecodedTriangle]) -> Result<ShapeDocValues> {
        ShapeDocValues::from_tessellation(Coord::LatLon, tessellation)
    }

    /// Reads a packed latitude/longitude doc value, like Lucene's
    /// `LatLonShapeDocValues(BytesRef)`.
    pub fn lat_lon_from_binary(bytes: &[u8]) -> Result<ShapeDocValues> {
        ShapeDocValues::from_binary(Coord::LatLon, bytes)
    }

    /// Packs a cartesian tessellation, like Lucene's
    /// `XYShapeDocValues(List)`.
    pub fn xy(tessellation: &[DecodedTriangle]) -> Result<ShapeDocValues> {
        ShapeDocValues::from_tessellation(Coord::Xy, tessellation)
    }

    /// Reads a packed cartesian doc value, like Lucene's
    /// `XYShapeDocValues(BytesRef)`.
    pub fn xy_from_binary(bytes: &[u8]) -> Result<ShapeDocValues> {
        ShapeDocValues::from_binary(Coord::Xy, bytes)
    }

    /// Packs a tessellation, Lucene's `ShapeDocValues(List)`.
    fn from_tessellation(coord: Coord, tessellation: &[DecodedTriangle]) -> Result<ShapeDocValues> {
        let (nodes, dfs) = build_tree(tessellation, coord)?;
        let bytes = write_tree(&nodes, &dfs, coord)?;
        ShapeDocValues::from_binary(coord, &bytes)
    }

    /// Reads a packed doc value, Lucene's `ShapeDocValues(BytesRef)`.
    fn from_binary(coord: Coord, bytes: &[u8]) -> Result<ShapeDocValues> {
        let mut input = ByteArrayDataInput::from_slice(bytes);
        let parsed = parse_tree(&mut input, coord)?;
        Ok(ShapeDocValues {
            coord,
            data: bytes.to_vec(),
            parsed,
        })
    }

    /// The packed bytes, Lucene's `binaryValue`.
    pub fn binary_value(&self) -> &[u8] {
        &self.data
    }

    /// The number of tessellated triangles, Lucene's `numberOfTerms`.
    pub fn number_of_terms(&self) -> i32 {
        self.parsed.number_of_terms
    }

    /// The bounding box's encoded minimum x, Lucene's `getEncodedMinX`.
    pub fn encoded_min_x(&self) -> i32 {
        self.parsed.min_x
    }

    /// The bounding box's encoded maximum x, Lucene's `getEncodedMaxX`.
    pub fn encoded_max_x(&self) -> i32 {
        self.parsed.max_x
    }

    /// The bounding box's encoded minimum y, Lucene's `getEncodedMinY`.
    pub fn encoded_min_y(&self) -> i32 {
        self.parsed.min_y
    }

    /// The bounding box's encoded maximum y, Lucene's `getEncodedMaxY`.
    pub fn encoded_max_y(&self) -> i32 {
        self.parsed.max_y
    }

    /// The centroid's encoded x, Lucene's `getEncodedCentroidX`.
    pub fn encoded_centroid_x(&self) -> i32 {
        self.parsed.centroid_x
    }

    /// The centroid's encoded y, Lucene's `getEncodedCentroidY`.
    pub fn encoded_centroid_y(&self) -> i32 {
        self.parsed.centroid_y
    }

    /// The highest-dimensional type of the shape, Lucene's
    /// `getHighestDimension`.
    pub fn highest_dimension(&self) -> TriangleType {
        self.parsed.highest_dimension
    }

    /// The centroid in component space as `(x, y)`, Lucene's `getCentroid`.
    pub fn centroid(&self) -> (f64, f64) {
        (
            self.coord.x(self.parsed.centroid_x),
            self.coord.y(self.parsed.centroid_y),
        )
    }

    /// The bounding box in component space as `(min_x, max_x, min_y, max_y)`,
    /// Lucene's `getBoundingBox`.
    pub fn bounding_box(&self) -> (f64, f64, f64, f64) {
        (
            self.coord.x(self.parsed.min_x),
            self.coord.x(self.parsed.max_x),
            self.coord.y(self.parsed.min_y),
            self.coord.y(self.parsed.max_y),
        )
    }

    /// The relation between the shape and a query region, Lucene's `relate`.
    pub fn relate(&self, component: &dyn Component2D) -> Relation {
        relate_shape(&self.parsed, component, self.coord)
    }
}

/// A query over shape doc values, Lucene's `BaseShapeDocValuesQuery`.
///
/// Lucene reaches this through `LatLonShapeDocValuesQuery` and
/// `XYShapeDocValuesQuery`, which differ only in the coordinate encoding;
/// ruscene picks the encoding with [`ShapeDocValuesQuery::lat_lon`] or
/// [`ShapeDocValuesQuery::xy`].
///
/// `CONTAINS` is rejected, as in Lucene: unlike the points-indexed twin, the
/// doc-values relation answers whether *the shape* relates to the region, and it
/// has no per-value notion of the region being contained.
pub struct ShapeDocValuesQuery {
    coord: Coord,
    field: String,
    relation: QueryRelation,
    component: Box<dyn Component2D>,
}

impl ShapeDocValuesQuery {
    /// Creates a query over latitude/longitude shape doc values.
    pub fn lat_lon(
        field: impl Into<String>,
        relation: QueryRelation,
        component: Box<dyn Component2D>,
    ) -> Result<ShapeDocValuesQuery> {
        ShapeDocValuesQuery::new(Coord::LatLon, field, relation, component)
    }

    /// Creates a query over cartesian shape doc values.
    pub fn xy(
        field: impl Into<String>,
        relation: QueryRelation,
        component: Box<dyn Component2D>,
    ) -> Result<ShapeDocValuesQuery> {
        ShapeDocValuesQuery::new(Coord::Xy, field, relation, component)
    }

    /// Validates the arguments every shape doc-values query shares.
    fn new(
        coord: Coord,
        field: impl Into<String>,
        relation: QueryRelation,
        component: Box<dyn Component2D>,
    ) -> Result<ShapeDocValuesQuery> {
        let field = field.into();
        if field.is_empty() {
            return Err(Error::illegal_argument("field must not be null"));
        }
        if relation == QueryRelation::Contains {
            return Err(Error::illegal_argument(
                "ShapeDocValuesQuery does not yet support CONTAINS queries",
            ));
        }
        Ok(ShapeDocValuesQuery {
            coord,
            field,
            relation,
            component,
        })
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The relation the stored shape must have with the query region.
    pub fn relation(&self) -> QueryRelation {
        self.relation
    }

    /// Whether one document's stored shape satisfies the query, Lucene's
    /// `BaseShapeDocValuesQuery.match`.
    fn matches_shape(&self, values: &ShapeDocValues) -> bool {
        let relation = values.relate(&*self.component);
        let result = match relation {
            Relation::CellOutsideQuery => false,
            Relation::CellInsideQuery | Relation::CellCrossesQuery => {
                if self.relation == QueryRelation::Within {
                    relation == Relation::CellInsideQuery
                } else {
                    true
                }
            }
        };
        if self.relation == QueryRelation::Disjoint {
            !result
        } else {
            result
        }
    }
}

impl Query for ShapeDocValuesQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            // A document without the field, or one that is deleted, has no
            // stored shape, Lucene's `getBinaryDocValues` returning null.
            let Some(bytes) = reader.binary_doc_value(doc, &self.field) else {
                continue;
            };
            if bytes.is_empty() {
                continue;
            }
            let values = ShapeDocValues::from_binary(self.coord, bytes)?;
            if self.matches_shape(&values) {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "ShapeDocValuesQuery: field={}: relation={:?}: bbox=[{},{} x {},{}]",
            self.field,
            self.relation,
            self.component.min_x(),
            self.component.max_x(),
            self.component.min_y(),
            self.component.max_y()
        )
    }
}

impl std::fmt::Debug for ShapeDocValuesQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShapeDocValuesQuery")
            .field("field", &self.field)
            .field("relation", &self.relation)
            .finish_non_exhaustive()
    }
}
