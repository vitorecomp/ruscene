//! A triangular mesh tessellation of a polygon, Lucene's `Tessellator`.
//!
//! The algorithm is a port of mapbox's earcut, itself inspired by FIST (Held)
//! and ear clipping (Eberly). A polygon's shell and holes are linked into a
//! circular doubly-linked list; ears are sliced off one at a time, with
//! progressively more aggressive recovery — filtering collinear points, curing
//! local self-intersections, and finally splitting the ring along a valid
//! diagonal — when no ear can be found.
//!
//! Lucene's `Node` is a mutable reference-linked structure. A faithful port in
//! Rust is an *arena* of nodes indexed by `usize`, held in one `Mesh`, with the
//! link fields pointing at other slots. The returned [`Triangle`]s own the
//! coordinates and encoded values they expose, so they outlive the arena.
//!
//! Unlike Lucene, the polygon argument is not threaded through the recursive
//! calls: it is used only for the hole bounds, which are resolved before the
//! ear-clipping loop starts.

use crate::error::{Error, Result};
use crate::util::bit_util;

use super::geo_encoding_utils::{encode_latitude, encode_longitude};
use super::geo_utils::{WindingOrder, line_crosses_line, line_overlap_line};
use super::point::Point;
use super::polygon::{Polygon, XYPolygon};
use super::rectangle::Rectangle;
use super::xy_encoding_utils;

/// The vertex count above which z-order (morton) sorting takes over, Lucene's
/// `Tessellator.VERTEX_THRESHOLD`.
const VERTEX_THRESHOLD: usize = 80;

/// The recovery stage of the ear-clipping loop, Lucene's `Tessellator.State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The initial pass.
    Init,
    /// Retrying after filtering collinear points.
    Cure,
    /// Retrying after curing local self-intersections.
    Split,
}

impl State {
    /// The name Lucene's `enum.name()` would print.
    fn name(self) -> &'static str {
        match self {
            State::Init => "INIT",
            State::Cure => "CURE",
            State::Split => "SPLIT",
        }
    }
}

/// Receives the internal state at each step of the triangulation, Lucene's
/// `Tessellator.Monitor`.
///
/// This is a debugging hook: the coordinates arrive as latitude/longitude
/// [`Point`]s, matching Lucene's `getPoints`.
pub trait Monitor {
    /// Called once per iteration of the ear-clipping loop.
    fn current_state(&mut self, status: &str, points: Option<&[Point]>, tessellation: &[Triangle]);
    /// Called when a polygon split begins, in the [`State::Split`] pass.
    fn start_split(&mut self, status: &str, left_polygon: &[Point], right_polygon: &[Point]);
    /// Called when a polygon split ends.
    fn end_split(&mut self, status: &str);
}

/// One triangle of the tessellated mesh, Lucene's `Tessellator.Triangle`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Triangle {
    encoded_x: [i32; 3],
    encoded_y: [i32; 3],
    x: [f64; 3],
    y: [f64; 3],
    edge_from_polygon: [bool; 3],
}

impl Triangle {
    /// The quantized x value of `vertex`, Lucene's `getEncodedX`.
    pub fn encoded_x(&self, vertex: usize) -> i32 {
        self.encoded_x[vertex]
    }

    /// The quantized y value of `vertex`, Lucene's `getEncodedY`.
    pub fn encoded_y(&self, vertex: usize) -> i32 {
        self.encoded_y[vertex]
    }

    /// The x value of `vertex`, Lucene's `getX`.
    pub fn x(&self, vertex: usize) -> f64 {
        self.x[vertex]
    }

    /// The y value of `vertex`, Lucene's `getY`.
    pub fn y(&self, vertex: usize) -> f64 {
        self.y[vertex]
    }

    /// Whether the edge starting at `vertex` is shared with the polygon,
    /// Lucene's `isEdgefromPolygon`.
    pub fn is_edge_from_polygon(&self, vertex: usize) -> bool {
        self.edge_from_polygon[vertex]
    }
}

/// Tessellates a latitude/longitude polygon, Lucene's
/// `Tessellator.tessellate(Polygon, boolean)`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the polygon is malformed, has an
/// invalid hole, or self-intersects (when `check_self_intersections` is set).
pub fn tessellate(polygon: &Polygon, check_self_intersections: bool) -> Result<Vec<Triangle>> {
    tessellate_with_monitor(polygon, check_self_intersections, None)
}

/// Tessellates a latitude/longitude polygon, reporting to a [`Monitor`].
///
/// # Errors
///
/// See [`tessellate`].
pub fn tessellate_with_monitor(
    polygon: &Polygon,
    check_self_intersections: bool,
    monitor: Option<&mut dyn Monitor>,
) -> Result<Vec<Triangle>> {
    let mut mesh = Mesh::new();
    mesh.tessellate_geo(polygon, check_self_intersections, monitor)
}

/// Tessellates a cartesian polygon, Lucene's
/// `Tessellator.tessellate(XYPolygon, boolean)`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the polygon is malformed, has an
/// invalid hole, or self-intersects (when `check_self_intersections` is set).
pub fn tessellate_xy(polygon: &XYPolygon, check_self_intersections: bool) -> Result<Vec<Triangle>> {
    tessellate_xy_with_monitor(polygon, check_self_intersections, None)
}

/// Tessellates a cartesian polygon, reporting to a [`Monitor`].
///
/// # Errors
///
/// See [`tessellate_xy`].
pub fn tessellate_xy_with_monitor(
    polygon: &XYPolygon,
    check_self_intersections: bool,
    monitor: Option<&mut dyn Monitor>,
) -> Result<Vec<Triangle>> {
    let mut mesh = Mesh::new();
    mesh.tessellate_xy_impl(polygon, check_self_intersections, monitor)
}

/// Whether two line segments intersect, Lucene's `Tessellator.linesIntersect`.
#[allow(clippy::too_many_arguments)]
pub fn lines_intersect(
    a_x0: f64,
    a_y0: f64,
    a_x1: f64,
    a_y1: f64,
    b_x0: f64,
    b_y0: f64,
    b_x1: f64,
    b_y1: f64,
) -> bool {
    (area(a_x0, a_y0, a_x1, a_y1, b_x0, b_y0) > 0.0)
        != (area(a_x0, a_y0, a_x1, a_y1, b_x1, b_y1) > 0.0)
        && (area(b_x0, b_y0, b_x1, b_y1, a_x0, a_y0) > 0.0)
            != (area(b_x0, b_y0, b_x1, b_y1, a_x1, a_y1) > 0.0)
}

/// A node of the circular doubly-linked list, Lucene's `Tessellator.Node`.
///
/// Lucene keeps a reference to the polygon's coordinate arrays plus a vertex
/// index and reads `getX`/`getY` through them. Both are immutable once built, so
/// the port stores the coordinates directly.
#[derive(Clone, Copy, Debug)]
struct Node {
    /// Node index in the linked list.
    idx: i32,
    /// The x value (longitude for geo, `x` for cartesian).
    x_value: f64,
    /// The y value (latitude for geo, `y` for cartesian).
    y_value: f64,
    /// The encoded x value.
    x: i32,
    /// The encoded y value.
    y: i32,
    /// The morton (z-order) code for sorting.
    morton: u64,
    previous: usize,
    next: usize,
    previous_z: Option<usize>,
    next_z: Option<usize>,
    /// Whether the edge from this node to the next is a polygon edge.
    is_next_edge_from_polygon: bool,
}

/// The arena of nodes plus the tessellation state, standing in for Lucene's
/// reference-linked `Node` graph.
struct Mesh {
    nodes: Vec<Node>,
}

/// The bounding box of a hole, resolved from either polygon flavour.
#[derive(Clone, Copy)]
struct HoleBounds {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

/// A hole polygon plus its bounds and a description for error messages.
struct HolePolygon<'a> {
    bounds: HoleBounds,
    label: HoleLabel<'a>,
}

/// The flavour-specific description of a hole, for the error message.
enum HoleLabel<'a> {
    Geo(&'a Polygon),
    Xy(&'a XYPolygon),
}

impl HoleLabel<'_> {
    /// A short description of the hole, standing in for Lucene's
    /// `verticesToGeoJSON` (the exact text is not semantically meaningful).
    fn describe(&self) -> String {
        let mut text = match self {
            HoleLabel::Geo(polygon) => polygon.to_string(),
            HoleLabel::Xy(polygon) => polygon.to_string(),
        };
        if text.chars().count() > 100 {
            text = text.chars().take(100).collect::<String>() + "...";
        }
        text
    }
}

/// The signed area of a triangle, Lucene's `Tessellator.area`.
///
/// Negative means a convex angle, positive a reflex one.
fn area(a_x: f64, a_y: f64, b_x: f64, b_y: f64, c_x: f64, c_y: f64) -> f64 {
    (b_y - a_y) * (c_x - b_x) - (b_x - a_x) * (c_y - b_y)
}

/// Whether a point lies inside a candidate ear, Lucene's
/// `Tessellator.pointInEar`.
#[allow(clippy::too_many_arguments)]
fn point_in_ear(x: f64, y: f64, ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> bool {
    (cx - x) * (ay - y) - (ax - x) * (cy - y) >= 0.0
        && (ax - x) * (by - y) - (bx - x) * (ay - y) >= 0.0
        && (bx - x) * (cy - y) - (cx - x) * (by - y) >= 0.0
}

/// Reborrows an optional [`Monitor`] for a nested call, keeping the borrow
/// shorter than the outer lifetime.
fn monitor_mut<'a>(monitor: &'a mut Option<&mut dyn Monitor>) -> Option<&'a mut dyn Monitor> {
    match monitor {
        Some(m) => Some(&mut **m),
        None => None,
    }
}

impl Mesh {
    /// An empty mesh.
    fn new() -> Mesh {
        Mesh { nodes: Vec::new() }
    }

    /// Builds a fresh node, Lucene's `Node(double[], double[], int, int, boolean)`.
    fn new_node(&mut self, x_value: f64, y_value: f64, index: i32, is_geo: bool) -> usize {
        let (x, y) = if is_geo {
            (
                encode_longitude(x_value).expect("polygon longitude is validated"),
                encode_latitude(y_value).expect("polygon latitude is validated"),
            )
        } else {
            (
                xy_encoding_utils::encode(x_value as f32).expect("polygon x is validated"),
                xy_encoding_utils::encode(y_value as f32).expect("polygon y is validated"),
            )
        };
        let node = Node {
            idx: index,
            x_value,
            y_value,
            x,
            y,
            morton: bit_util::interleave(x ^ i32::MIN, y ^ i32::MIN),
            previous: 0,
            next: 0,
            previous_z: None,
            next_z: None,
            is_next_edge_from_polygon: true,
        };
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// A deep copy of node `other`, Lucene's `Node(Node)`.
    fn copy_node(&mut self, other: usize) -> usize {
        self.nodes.push(self.nodes[other]);
        self.nodes.len() - 1
    }

    /// Whether the two nodes share coordinates, Lucene's
    /// `isVertexEquals(Node, Node)`.
    fn is_vertex_equals(&self, a: usize, b: usize) -> bool {
        self.nodes[a].x_value == self.nodes[b].x_value
            && self.nodes[a].y_value == self.nodes[b].y_value
    }

    /// Whether node `a` sits at `(x, y)`, Lucene's `isVertexEquals(Node,
    /// double, double)`.
    fn is_vertex_at(&self, a: usize, x: f64, y: f64) -> bool {
        self.nodes[a].x_value == x && self.nodes[a].y_value == y
    }

    /// Creates a node and links it into the circular list, Lucene's
    /// `insertNode`.
    fn insert_node(
        &mut self,
        x: &[f64],
        y: &[f64],
        index: i32,
        vertex_index: usize,
        last_node: Option<usize>,
        is_geo: bool,
    ) -> usize {
        let node = self.new_node(x[vertex_index], y[vertex_index], index, is_geo);
        match last_node {
            None => {
                self.nodes[node].previous = node;
                self.nodes[node].previous_z = Some(node);
                self.nodes[node].next = node;
                self.nodes[node].next_z = Some(node);
            }
            Some(last) => {
                let last_next = self.nodes[last].next;
                self.nodes[node].next = last_next;
                self.nodes[node].next_z = Some(last_next);
                self.nodes[node].previous = last;
                self.nodes[node].previous_z = Some(last);
                self.nodes[last_next].previous = node;
                self.nodes[last_next].previous_z = Some(node);
                self.nodes[last].next = node;
                self.nodes[last].next_z = Some(node);
            }
        }
        node
    }

    /// Removes a node from the doubly-linked list, Lucene's `removeNode`.
    fn remove_node(&mut self, node: usize, edge_from_polygon: bool) {
        let next = self.nodes[node].next;
        let previous = self.nodes[node].previous;
        self.nodes[next].previous = previous;
        self.nodes[previous].next = next;
        self.nodes[previous].is_next_edge_from_polygon = edge_from_polygon;

        if let Some(previous_z) = self.nodes[node].previous_z {
            self.nodes[previous_z].next_z = self.nodes[node].next_z;
        }
        if let Some(next_z) = self.nodes[node].next_z {
            self.nodes[next_z].previous_z = self.nodes[node].previous_z;
        }
    }

    /// Builds a circular doubly-linked list from a ring, Lucene's
    /// `createDoublyLinkedList`.
    fn create_doubly_linked_list(
        &mut self,
        x: &[f64],
        y: &[f64],
        poly_winding_order: WindingOrder,
        is_geo: bool,
        start_index: i32,
        winding_order: WindingOrder,
    ) -> Option<usize> {
        let mut last_node: Option<usize> = None;
        let mut index = start_index;
        if winding_order == poly_winding_order {
            for i in 0..x.len() {
                last_node = Some(self.insert_node(x, y, index, i, last_node, is_geo));
                index += 1;
            }
        } else {
            for i in (0..x.len()).rev() {
                last_node = Some(self.insert_node(x, y, index, i, last_node, is_geo));
                index += 1;
            }
        }

        // A ring whose first and last points coincide drops the closing point.
        if let Some(last) = last_node
            && self.is_vertex_equals(last, self.nodes[last].next)
        {
            self.remove_node(last, true);
            last_node = Some(self.nodes[last].next);
        }

        self.filter_points(last_node, None)
    }
}

/// Orders two doubles the way Lucene's `Double.compare`-free arithmetic does:
/// equal when they compare neither less nor greater (so `NaN` and `-0.0`/`0.0`
/// compare equal).
fn cmp_f64(a: f64, b: f64) -> std::cmp::Ordering {
    if a < b {
        std::cmp::Ordering::Less
    } else if a > b {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

impl Mesh {
    /// Eliminates collinear and duplicate points from the list, Lucene's
    /// `filterPoints`.
    fn filter_points(&mut self, start: Option<usize>, end: Option<usize>) -> Option<usize> {
        let start = start?;
        let mut end = end.unwrap_or(start);
        let mut node = start;
        loop {
            let next_node = self.nodes[node].next;
            let prev_node = self.nodes[node].previous;
            let remove = self.is_vertex_equals(node, next_node)
                || self.is_vertex_equals(prev_node, next_node)
                || ((self.nodes[prev_node].is_next_edge_from_polygon
                    == self.nodes[node].is_next_edge_from_polygon
                    || self.is_point_in_line(
                        prev_node,
                        node,
                        self.nodes[next_node].x_value,
                        self.nodes[next_node].y_value,
                    ))
                    && area(
                        self.nodes[prev_node].x_value,
                        self.nodes[prev_node].y_value,
                        self.nodes[node].x_value,
                        self.nodes[node].y_value,
                        self.nodes[next_node].x_value,
                        self.nodes[next_node].y_value,
                    ) == 0.0);

            let mut continue_iteration = false;
            if remove {
                self.remove_node(node, self.nodes[prev_node].is_next_edge_from_polygon);
                node = prev_node;
                end = prev_node;
                if node == next_node {
                    break;
                }
                continue_iteration = true;
            } else {
                node = next_node;
            }

            if !continue_iteration && node == end {
                break;
            }
        }
        Some(end)
    }

    /// Finds the left-most node of a ring, Lucene's `fetchLeftmost`.
    fn fetch_leftmost(&self, start: usize) -> usize {
        let mut node = start;
        let mut left_most = start;
        loop {
            if self.nodes[node].x_value < self.nodes[left_most].x_value
                || (self.nodes[node].x_value == self.nodes[left_most].x_value
                    && self.nodes[node].y_value < self.nodes[left_most].y_value)
            {
                left_most = node;
            }
            node = self.nodes[node].next;
            if node == start {
                break;
            }
        }
        left_most
    }

    /// Resets the z-links to mirror the ring links, then sorts by morton code,
    /// Lucene's `sortByMortonWithReset`.
    fn sort_by_morton_with_reset(&mut self, start: usize) {
        let mut next = start;
        loop {
            let previous = self.nodes[next].previous;
            let following = self.nodes[next].next;
            self.nodes[next].previous_z = Some(previous);
            self.nodes[next].next_z = Some(following);
            next = following;
            if next == start {
                break;
            }
        }
        self.sort_by_morton(start);
    }

    /// Unlinks the ring's z-links from the ring links and sorts them, Lucene's
    /// `sortByMorton`.
    fn sort_by_morton(&mut self, start: usize) {
        if let Some(previous_z) = self.nodes[start].previous_z {
            self.nodes[previous_z].next_z = None;
        }
        self.nodes[start].previous_z = None;
        self.tatham_sort(Some(start));
    }

    /// Simon Tatham's doubly-linked list merge sort over the z-links, Lucene's
    /// `tathamSort`.
    fn tatham_sort(&mut self, list: Option<usize>) {
        let Some(head) = list else {
            return;
        };
        let mut in_size = 1usize;
        let mut list_head = Some(head);
        loop {
            let mut p = list_head;
            list_head = None;
            let mut tail: Option<usize> = None;
            let mut num_merges = 0usize;

            while let Some(run_start) = p {
                num_merges += 1;
                // Step `in_size` places along from the run start.
                let mut q = Some(run_start);
                let mut p_size = 0usize;
                for _ in 0..in_size {
                    let Some(qv) = q else { break };
                    p_size += 1;
                    q = self.nodes[qv].next_z;
                }
                let mut q_size = in_size;
                let mut p_cur = Some(run_start);

                while p_size > 0 || (q_size > 0 && q.is_some()) {
                    let take_p = if p_size == 0 {
                        false
                    } else if q_size == 0 || q.is_none() {
                        true
                    } else {
                        let pv = p_cur.expect("p is present while pSize > 0");
                        let qv = q.expect("q is present while qSize > 0");
                        self.nodes[pv].morton <= self.nodes[qv].morton
                    };

                    let element = if take_p {
                        let pv = p_cur.expect("p is present while pSize > 0");
                        p_cur = self.nodes[pv].next_z;
                        p_size -= 1;
                        pv
                    } else {
                        let qv = q.expect("q is present while merging");
                        q = self.nodes[qv].next_z;
                        q_size -= 1;
                        qv
                    };

                    match tail {
                        Some(t) => self.nodes[t].next_z = Some(element),
                        None => list_head = Some(element),
                    }
                    self.nodes[element].previous_z = tail;
                    tail = Some(element);
                }

                p = q;
            }

            if let Some(t) = tail {
                self.nodes[t].next_z = None;
            }
            in_size *= 2;
            if num_merges <= 1 {
                break;
            }
        }
    }
}

impl Mesh {
    /// The ring's `(lat, lon)` points, Lucene's `getPoints`.
    fn get_points(&self, start: usize) -> Vec<Point> {
        let mut points = Vec::new();
        let mut node = start;
        loop {
            let n = self.nodes[node];
            points
                .push(Point::new(n.y_value, n.x_value).expect("monitored vertex is a valid point"));
            node = n.next;
            if node == start {
                break;
            }
        }
        points
    }

    /// Reports the current ring and mesh to a monitor, Lucene's
    /// `notifyMonitor`.
    fn notify(
        &self,
        status: &str,
        monitor: &mut dyn Monitor,
        start: Option<usize>,
        tessellation: &[Triangle],
    ) {
        match start {
            None => monitor.current_state(status, None, tessellation),
            Some(node) => {
                let points = self.get_points(node);
                monitor.current_state(status, Some(&points), tessellation);
            }
        }
    }

    /// Reports the loop state to a monitor, Lucene's `notifyMonitor(State, ...)`.
    fn notify_state(
        &self,
        state: State,
        depth: usize,
        monitor: &mut dyn Monitor,
        start: Option<usize>,
        tessellation: &[Triangle],
    ) {
        let status = if depth == 0 {
            state.name().to_string()
        } else {
            format!("{}[{}]", state.name(), depth)
        };
        self.notify(&status, monitor, start, tessellation);
    }

    /// Links every hole into the outer ring, Lucene's
    /// `eliminateHoles(Polygon, Node)`.
    fn eliminate_holes_geo(&mut self, polygon: &Polygon, outer_node: usize) -> Result<usize> {
        let mut hole_list: Vec<(usize, HolePolygon<'_>)> = Vec::new();
        let mut node_index = polygon.num_points() as i32;
        for hole in polygon.holes() {
            let lons = hole.poly_lons();
            let lats = hole.poly_lats();
            let list = self.create_doubly_linked_list(
                &lons,
                &lats,
                hole.winding_order(),
                true,
                node_index,
                WindingOrder::Ccw,
            );
            let list = list.ok_or_else(|| {
                Error::illegal_argument(format!("Points are all coplanar in hole: {hole}"))
            })?;
            if list == self.nodes[list].next {
                return Err(Error::illegal_argument(format!(
                    "Points are all coplanar in hole: {hole}"
                )));
            }
            let left_most = self.fetch_leftmost(list);
            hole_list.push((
                left_most,
                HolePolygon {
                    bounds: HoleBounds {
                        min_x: hole.min_lon,
                        max_x: hole.max_lon,
                        min_y: hole.min_lat,
                        max_y: hole.max_lat,
                    },
                    label: HoleLabel::Geo(hole),
                },
            ));
            node_index += hole.num_points() as i32;
        }
        self.eliminate_holes_common(&mut hole_list, outer_node)
    }

    /// Links every hole into the outer ring, Lucene's
    /// `eliminateHoles(XYPolygon, Node)`.
    fn eliminate_holes_xy(&mut self, polygon: &XYPolygon, outer_node: usize) -> Result<usize> {
        let mut hole_list: Vec<(usize, HolePolygon<'_>)> = Vec::new();
        let mut node_index = polygon.num_points() as i32;
        for hole in polygon.holes() {
            let x = xy_encoding_utils::float_array_to_double_array(&hole.poly_x());
            let y = xy_encoding_utils::float_array_to_double_array(&hole.poly_y());
            let list = self.create_doubly_linked_list(
                &x,
                &y,
                hole.winding_order(),
                false,
                node_index,
                WindingOrder::Ccw,
            );
            if let Some(list) = list {
                let left_most = self.fetch_leftmost(list);
                hole_list.push((
                    left_most,
                    HolePolygon {
                        bounds: HoleBounds {
                            min_x: f64::from(hole.min_x),
                            max_x: f64::from(hole.max_x),
                            min_y: f64::from(hole.min_y),
                            max_y: f64::from(hole.max_y),
                        },
                        label: HoleLabel::Xy(hole),
                    },
                ));
            }
            node_index += hole.num_points() as i32;
        }
        self.eliminate_holes_common(&mut hole_list, outer_node)
    }

    /// Sorts the holes left-to-right and bridges each into the outer ring,
    /// Lucene's `eliminateHoles(List, Map, Node)`.
    fn eliminate_holes_common(
        &mut self,
        hole_list: &mut Vec<(usize, HolePolygon<'_>)>,
        outer_node: usize,
    ) -> Result<usize> {
        hole_list.sort_by(|(a, _), (b, _)| {
            let na = self.nodes[*a];
            let nb = self.nodes[*b];
            cmp_f64(na.x_value, nb.x_value)
                .then_with(|| cmp_f64(na.y_value, nb.y_value))
                .then_with(|| {
                    let a_low = self.nodes[na.previous]
                        .y_value
                        .min(self.nodes[na.next].y_value);
                    let b_low = self.nodes[nb.previous]
                        .y_value
                        .min(self.nodes[nb.next].y_value);
                    cmp_f64(a_low, b_low)
                })
        });

        let mut outer_node = outer_node;
        for (hole_node, hole) in hole_list.iter() {
            match self.eliminate_hole(*hole_node, outer_node, hole.bounds) {
                Some(result) => {
                    // The result node determines the new outer position: for a
                    // leftmost shared-vertex merge it is at the bridge.
                    let next = self.nodes[result].next;
                    outer_node = self
                        .filter_points(Some(result), Some(next))
                        .expect("filtering a live ring yields a node");
                }
                None => {
                    return Err(Error::illegal_argument(format!(
                        "Illegal hole detected: {}",
                        hole.label.describe()
                    )));
                }
            }
        }

        Ok(self
            .filter_points(Some(outer_node), None)
            .expect("filtering a live ring yields a node"))
    }

    /// Bridges one hole into the outer ring, Lucene's `eliminateHole`.
    ///
    /// Returns the node to use as the new outer position, or `None` when no
    /// bridge was found.
    fn eliminate_hole(
        &mut self,
        hole_node: usize,
        outer_node: usize,
        bounds: HoleBounds,
    ) -> Option<usize> {
        if let Some(merge) =
            self.maybe_merge_hole_with_shared_vertices(hole_node, outer_node, bounds)
        {
            return Some(merge);
        }

        let bridge = self.fetch_hole_bridge(hole_node, outer_node)?;
        let from_polygon = self.is_point_in_line_nodes(bridge, self.nodes[bridge].next, hole_node)
            || self.is_point_in_line_nodes(bridge, self.nodes[bridge].previous, hole_node)
            || self.is_point_in_line_nodes(hole_node, self.nodes[hole_node].next, bridge)
            || self.is_point_in_line_nodes(hole_node, self.nodes[hole_node].previous, bridge);
        self.split_polygon(bridge, hole_node, from_polygon);
        Some(outer_node)
    }

    /// Chooses a shared vertex between the outer ring and the hole and merges
    /// them, Lucene's `maybeMergeHoleWithSharedVertices`.
    ///
    /// Returns `Some(bridge)` for a leftmost shared-vertex merge, `Some(outer)`
    /// for a non-leftmost merge, or `None` when no shared vertex was found.
    fn maybe_merge_hole_with_shared_vertices(
        &mut self,
        hole_node: usize,
        outer_node: usize,
        bounds: HoleBounds,
    ) -> Option<usize> {
        let mut shared_vertex: Option<usize> = None;
        let mut shared_vertex_connection: Option<usize> = None;
        let mut leftmost_shared_vertex_connection: Option<usize> = None;

        let mut next = outer_node;
        loop {
            if Rectangle::contains_point(
                self.nodes[next].y_value,
                self.nodes[next].x_value,
                bounds.min_y,
                bounds.max_y,
                bounds.min_x,
                bounds.max_x,
            ) {
                let new_shared_vertex = self.get_shared_vertex(hole_node, next);
                if let Some(found) = new_shared_vertex {
                    if self.is_vertex_equals(found, hole_node)
                        && leftmost_shared_vertex_connection.is_none()
                    {
                        // For the leftmost vertex, take the first match only.
                        leftmost_shared_vertex_connection = Some(next);
                    }
                    match shared_vertex {
                        None => {
                            shared_vertex = Some(found);
                            shared_vertex_connection = Some(next);
                        }
                        Some(existing) if existing == found => {
                            shared_vertex_connection = Some(self.get_shared_inside_vertex(
                                existing,
                                shared_vertex_connection.expect("a shared vertex has a connection"),
                                next,
                            ));
                        }
                        Some(_) => {}
                    }
                }
            }
            next = self.nodes[next].next;
            if next == outer_node {
                break;
            }
        }

        if let Some(leftmost) = leftmost_shared_vertex_connection {
            let connection =
                shared_vertex_connection.expect("a leftmost connection implies a shared vertex");
            if self.nodes[leftmost].idx >= self.nodes[connection].idx {
                self.split_polygon(leftmost, hole_node, true);
                if leftmost != connection {
                    return Some(leftmost);
                }
                return Some(outer_node);
            }
        }
        if let Some(vertex) = shared_vertex {
            self.split_polygon(
                shared_vertex_connection.expect("a shared vertex has a connection"),
                vertex,
                true,
            );
            return Some(outer_node);
        }
        None
    }

    /// Whether `vertex` is a node of the ring that starts at `polygon`, Lucene's
    /// `getSharedVertex`.
    fn get_shared_vertex(&self, polygon: usize, vertex: usize) -> Option<usize> {
        let mut next = polygon;
        loop {
            if self.is_vertex_equals(next, vertex) {
                return Some(next);
            }
            next = self.nodes[next].next;
            if next == polygon {
                break;
            }
        }
        None
    }

    /// Chooses the vertex making the smaller angle with the hole vertex,
    /// Lucene's `getSharedInsideVertex`.
    fn get_shared_inside_vertex(
        &self,
        hole_vertex: usize,
        candidate_a: usize,
        candidate_b: usize,
    ) -> usize {
        let a1 = area(
            self.nodes[self.nodes[candidate_a].previous].x_value,
            self.nodes[self.nodes[candidate_a].previous].y_value,
            self.nodes[hole_vertex].x_value,
            self.nodes[hole_vertex].y_value,
            self.nodes[self.nodes[hole_vertex].next].x_value,
            self.nodes[self.nodes[hole_vertex].next].y_value,
        );
        let a2 = area(
            self.nodes[self.nodes[candidate_b].previous].x_value,
            self.nodes[self.nodes[candidate_b].previous].y_value,
            self.nodes[hole_vertex].x_value,
            self.nodes[hole_vertex].y_value,
            self.nodes[self.nodes[hole_vertex].next].x_value,
            self.nodes[self.nodes[hole_vertex].next].y_value,
        );

        if (a1 < 0.0) != (a2 < 0.0) {
            // One is convex, the other reflex: take the convex one.
            if a1 < a2 { candidate_a } else { candidate_b }
        } else {
            let angle1 = self.angle(
                self.nodes[candidate_a].previous,
                candidate_a,
                self.nodes[hole_vertex].next,
            );
            let angle2 = self.angle(
                self.nodes[candidate_b].previous,
                candidate_b,
                self.nodes[hole_vertex].next,
            );
            if angle1 < angle2 {
                candidate_a
            } else {
                candidate_b
            }
        }
    }

    /// The angle at `b` between `a` and `c`, Lucene's `angle`.
    fn angle(&self, a: usize, b: usize, c: usize) -> f64 {
        let ax = self.nodes[a].x_value - self.nodes[b].x_value;
        let ay = self.nodes[a].y_value - self.nodes[b].y_value;
        let cx = self.nodes[c].x_value - self.nodes[b].x_value;
        let cy = self.nodes[c].y_value - self.nodes[b].y_value;
        let dot_product = ax * cx + ay * cy;
        let a_length = (ax * ax + ay * ay).sqrt();
        let b_length = (cx * cx + cy * cy).sqrt();
        (dot_product / (a_length * b_length)).acos()
    }
}

impl Mesh {
    /// David Eberly's hole-to-outer-ring bridge search, Lucene's
    /// `fetchHoleBridge`.
    fn fetch_hole_bridge(&self, hole_node: usize, outer_node: usize) -> Option<usize> {
        let mut p = outer_node;
        let mut qx = f64::NEG_INFINITY;
        let hx = self.nodes[hole_node].x_value;
        let hy = self.nodes[hole_node].y_value;
        let mut connection: Option<usize> = None;

        // A ray is cast to the left from the hole's leftmost point; the endpoint
        // of the first segment it hits is the candidate connection.
        loop {
            let pn = self.nodes[p];
            let nx = self.nodes[pn.next];
            if hy <= pn.y_value && hy >= nx.y_value && nx.y_value != pn.y_value {
                let x = pn.x_value
                    + (hy - pn.y_value) * (nx.x_value - pn.x_value) / (nx.y_value - pn.y_value);
                if x <= hx && x > qx {
                    qx = x;
                    if x == hx {
                        if hy == pn.y_value {
                            return Some(p);
                        }
                        if hy == nx.y_value {
                            return Some(pn.next);
                        }
                    }
                    connection = Some(if pn.x_value < nx.x_value { p } else { pn.next });
                }
            }
            p = pn.next;
            if p == outer_node {
                break;
            }
        }

        let mut connection = connection?;
        if hx == qx {
            return Some(self.nodes[connection].previous);
        }

        // Look for points inside the triangle of the hole point, the segment
        // intersection and the endpoint; if any are found, take the one of
        // minimum angle with the ray.
        let stop = connection;
        let mx = self.nodes[connection].x_value;
        let my = self.nodes[connection].y_value;
        let mut tan_min = f64::INFINITY;
        p = connection;
        loop {
            let pn = self.nodes[p];
            if hx >= pn.x_value
                && pn.x_value >= mx
                && hx != pn.x_value
                && point_in_ear(
                    pn.x_value,
                    pn.y_value,
                    if hy < my { hx } else { qx },
                    hy,
                    mx,
                    my,
                    if hy < my { qx } else { hx },
                    hy,
                )
            {
                let tan = (hy - pn.y_value).abs() / (hx - pn.x_value);
                if (tan < tan_min
                    || (tan == tan_min && pn.x_value > self.nodes[connection].x_value))
                    && self.is_locally_inside(p, hole_node)
                {
                    connection = p;
                    tan_min = tan;
                }
            }
            p = pn.next;
            if p == stop {
                break;
            }
        }
        Some(connection)
    }

    /// Whether `point` lies on the segment from `a` to `b`, Lucene's
    /// `isPointInLine(Node, Node, Node)`.
    fn is_point_in_line_nodes(&self, a: usize, b: usize, point: usize) -> bool {
        self.is_point_in_line(a, b, self.nodes[point].x_value, self.nodes[point].y_value)
    }

    /// Whether `(lon, lat)` is collinear with and between `a` and `b`, Lucene's
    /// `isPointInLine(Node, Node, double, double)`.
    fn is_point_in_line(&self, a: usize, b: usize, lon: f64, lat: f64) -> bool {
        let dxc = lon - self.nodes[a].x_value;
        let dyc = lat - self.nodes[a].y_value;
        let dxl = self.nodes[b].x_value - self.nodes[a].x_value;
        let dyl = self.nodes[b].y_value - self.nodes[a].y_value;

        if dxc * dyl - dyc * dxl == 0.0 {
            if dxl.abs() >= dyl.abs() {
                if dxl > 0.0 {
                    self.nodes[a].x_value <= lon && lon <= self.nodes[b].x_value
                } else {
                    self.nodes[b].x_value <= lon && lon <= self.nodes[a].x_value
                }
            } else if dyl > 0.0 {
                self.nodes[a].y_value <= lat && lat <= self.nodes[b].y_value
            } else {
                self.nodes[b].y_value <= lat && lat <= self.nodes[a].y_value
            }
        } else {
            false
        }
    }

    /// Links two ring vertices with a bridge, Lucene's `splitPolygon`.
    fn split_polygon(&mut self, a: usize, b: usize, edge_from_polygon: bool) -> usize {
        let a2 = self.copy_node(a);
        let b2 = self.copy_node(b);
        let an = self.nodes[a].next;
        let bp = self.nodes[b].previous;

        self.nodes[a].next = b;
        self.nodes[a].is_next_edge_from_polygon = edge_from_polygon;
        self.nodes[a].next_z = Some(b);
        self.nodes[b].previous = a;
        self.nodes[b].previous_z = Some(a);
        self.nodes[a2].next = an;
        self.nodes[a2].next_z = Some(an);
        self.nodes[an].previous = a2;
        self.nodes[an].previous_z = Some(a2);
        self.nodes[b2].next = a2;
        self.nodes[b2].is_next_edge_from_polygon = edge_from_polygon;
        self.nodes[b2].next_z = Some(a2);
        self.nodes[a2].previous = b2;
        self.nodes[a2].previous_z = Some(b2);
        self.nodes[bp].next = b2;
        self.nodes[bp].next_z = Some(b2);

        b2
    }

    /// Whether the diagonal between two nodes lies within the polygon interior,
    /// Lucene's `isValidDiagonal`.
    fn is_valid_diagonal(&self, a: usize, b: usize) -> bool {
        if self.nodes[a].next == b
            || self.nodes[a].previous == b
            || !self.is_locally_inside(self.nodes[a].previous, b)
            || !self.is_locally_inside(self.nodes[b].next, a)
            || !self.is_cw_polygon(a, b)
            || !self.is_cw_polygon(b, a)
        {
            return false;
        }
        if self.is_vertex_equals(a, b) {
            return true;
        }
        self.is_locally_inside(a, b)
            && self.is_locally_inside(b, a)
            && self.middle_insert(
                a,
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
            )
            // Make sure no collinear lines are introduced.
            && area(
                self.nodes[self.nodes[a].previous].x_value,
                self.nodes[self.nodes[a].previous].y_value,
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
            ) != 0.0
            && area(
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
                self.nodes[self.nodes[b].next].x_value,
                self.nodes[self.nodes[b].next].y_value,
            ) != 0.0
            && area(
                self.nodes[self.nodes[a].next].x_value,
                self.nodes[self.nodes[a].next].y_value,
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
            ) != 0.0
            && area(
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
                self.nodes[self.nodes[b].previous].x_value,
                self.nodes[self.nodes[b].previous].y_value,
            ) != 0.0
            // Expensive, so it goes last.
            && !self.is_intersecting_polygon(
                a,
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
            )
    }

    /// Whether the ring between `start` and `end` winds clockwise, Lucene's
    /// `isCWPolygon`.
    fn is_cw_polygon(&self, start: usize, end: usize) -> bool {
        self.signed_area(start, end) < 0.0
    }

    /// The signed area of the ring between `start` and `end`, Lucene's
    /// `signedArea`.
    fn signed_area(&self, start: usize, end: usize) -> f64 {
        let mut next = start;
        let mut winding_sum = 0.0;
        loop {
            winding_sum += area(
                self.nodes[next].x_value,
                self.nodes[next].y_value,
                self.nodes[self.nodes[next].next].x_value,
                self.nodes[self.nodes[next].next].y_value,
                self.nodes[end].x_value,
                self.nodes[end].y_value,
            );
            next = self.nodes[next].next;
            if self.nodes[next].next == end {
                break;
            }
        }
        winding_sum
    }

    /// Whether the edge from `a` towards `b` is locally inside the ring,
    /// Lucene's `isLocallyInside`.
    fn is_locally_inside(&self, a: usize, b: usize) -> bool {
        let tri_area = area(
            self.nodes[self.nodes[a].previous].x_value,
            self.nodes[self.nodes[a].previous].y_value,
            self.nodes[a].x_value,
            self.nodes[a].y_value,
            self.nodes[self.nodes[a].next].x_value,
            self.nodes[self.nodes[a].next].y_value,
        );
        if tri_area == 0.0 {
            // Parallel.
            false
        } else if tri_area < 0.0 {
            // `a` is convex.
            area(
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
                self.nodes[self.nodes[a].next].x_value,
                self.nodes[self.nodes[a].next].y_value,
            ) >= 0.0
                && area(
                    self.nodes[a].x_value,
                    self.nodes[a].y_value,
                    self.nodes[self.nodes[a].previous].x_value,
                    self.nodes[self.nodes[a].previous].y_value,
                    self.nodes[b].x_value,
                    self.nodes[b].y_value,
                ) >= 0.0
        } else {
            // `a` is reflex.
            area(
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
                self.nodes[self.nodes[a].previous].x_value,
                self.nodes[self.nodes[a].previous].y_value,
            ) <= 0.0
                || area(
                    self.nodes[a].x_value,
                    self.nodes[a].y_value,
                    self.nodes[self.nodes[a].next].x_value,
                    self.nodes[self.nodes[a].next].y_value,
                    self.nodes[b].x_value,
                    self.nodes[b].y_value,
                ) <= 0.0
        }
    }

    /// Whether the midpoint of the diagonal from `(x0, y0)` to `(x1, y1)` is
    /// inside the ring, Lucene's `middleInsert`.
    fn middle_insert(&self, start: usize, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
        let mut node = start;
        let mut is_inside = false;
        let l_dx = (x0 + x1) / 2.0;
        let l_dy = (y0 + y1) / 2.0;
        loop {
            let next_node = self.nodes[node].next;
            if (self.nodes[node].y_value > l_dy) != (self.nodes[next_node].y_value > l_dy)
                && l_dx
                    < (self.nodes[next_node].x_value - self.nodes[node].x_value)
                        * (l_dy - self.nodes[node].y_value)
                        / (self.nodes[next_node].y_value - self.nodes[node].y_value)
                        + self.nodes[node].x_value
            {
                is_inside = !is_inside;
            }
            node = next_node;
            if node == start {
                break;
            }
        }
        is_inside
    }

    /// Whether the diagonal from `(x0, y0)` to `(x1, y1)` crosses a ring edge,
    /// Lucene's `isIntersectingPolygon`.
    fn is_intersecting_polygon(&self, start: usize, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
        let mut node = start;
        loop {
            let next_node = self.nodes[node].next;
            if !self.is_vertex_at(node, x0, y0)
                && !self.is_vertex_at(node, x1, y1)
                && lines_intersect(
                    self.nodes[node].x_value,
                    self.nodes[node].y_value,
                    self.nodes[next_node].x_value,
                    self.nodes[next_node].y_value,
                    x0,
                    y0,
                    x1,
                    y1,
                )
            {
                return true;
            }
            node = next_node;
            if node == start {
                break;
            }
        }
        false
    }
}

impl Mesh {
    /// Tessellates a latitude/longitude polygon, Lucene's
    /// `tessellate(Polygon, boolean, Monitor)`.
    fn tessellate_geo(
        &mut self,
        polygon: &Polygon,
        check_self_intersections: bool,
        mut monitor: Option<&mut dyn Monitor>,
    ) -> Result<Vec<Triangle>> {
        let lons = polygon.poly_lons();
        let lats = polygon.poly_lats();
        let outer_node = self.create_doubly_linked_list(
            &lons,
            &lats,
            polygon.winding_order(),
            true,
            0,
            WindingOrder::Cw,
        );
        let Some(mut outer_node) = outer_node else {
            return Err(Error::illegal_argument(
                "Malformed shape detected in Tessellator!",
            ));
        };
        if outer_node == self.nodes[outer_node].next
            || outer_node == self.nodes[self.nodes[outer_node].next].next
        {
            return Err(Error::illegal_argument(
                "at least three non-collinear points required",
            ));
        }

        if polygon.num_holes() > 0 {
            outer_node = self.eliminate_holes_geo(polygon, outer_node)?;
        }

        let morton_optimized = {
            let mut threshold = VERTEX_THRESHOLD as i64 - polygon.num_points() as i64;
            let mut i = 0;
            while threshold >= 0 && i < polygon.num_holes() {
                threshold -= polygon.holes()[i].num_points() as i64;
                i += 1;
            }
            let morton = threshold < 0;
            if morton {
                self.sort_by_morton(outer_node);
            }
            morton
        };

        if check_self_intersections {
            self.check_intersection(outer_node, morton_optimized)?;
        }

        let mut tessellation = Vec::new();
        self.earcut_linked_list(
            Some(outer_node),
            &mut tessellation,
            State::Init,
            morton_optimized,
            monitor_mut(&mut monitor),
            0,
        )?;
        if tessellation.is_empty() {
            if let Some(m) = monitor_mut(&mut monitor) {
                m.current_state("FAILED", None, &tessellation);
            }
            return Err(Error::illegal_argument(
                "Unable to Tessellate shape. Possible malformed shape detected.",
            ));
        }
        if let Some(m) = monitor_mut(&mut monitor) {
            m.current_state("COMPLETED", None, &tessellation);
        }
        Ok(tessellation)
    }
}

impl Mesh {
    /// Tessellates a cartesian polygon, Lucene's
    /// `tessellate(XYPolygon, boolean, Monitor)`.
    fn tessellate_xy_impl(
        &mut self,
        polygon: &XYPolygon,
        check_self_intersections: bool,
        mut monitor: Option<&mut dyn Monitor>,
    ) -> Result<Vec<Triangle>> {
        let lons = xy_encoding_utils::float_array_to_double_array(&polygon.poly_x());
        let lats = xy_encoding_utils::float_array_to_double_array(&polygon.poly_y());
        let outer_node = self.create_doubly_linked_list(
            &lons,
            &lats,
            polygon.winding_order(),
            false,
            0,
            WindingOrder::Cw,
        );
        let Some(mut outer_node) = outer_node else {
            return Err(Error::illegal_argument(
                "Malformed shape detected in Tessellator!",
            ));
        };
        if outer_node == self.nodes[outer_node].next
            || outer_node == self.nodes[self.nodes[outer_node].next].next
        {
            return Err(Error::illegal_argument(
                "at least three non-collinear points required",
            ));
        }

        if polygon.num_holes() > 0 {
            outer_node = self.eliminate_holes_xy(polygon, outer_node)?;
        }

        let morton_optimized = {
            let mut threshold = VERTEX_THRESHOLD as i64 - polygon.num_points() as i64;
            let mut i = 0;
            while threshold >= 0 && i < polygon.num_holes() {
                threshold -= polygon.holes()[i].num_points() as i64;
                i += 1;
            }
            let morton = threshold < 0;
            if morton {
                self.sort_by_morton(outer_node);
            }
            morton
        };

        if check_self_intersections {
            self.check_intersection(outer_node, morton_optimized)?;
        }

        let mut tessellation = Vec::new();
        self.earcut_linked_list(
            Some(outer_node),
            &mut tessellation,
            State::Init,
            morton_optimized,
            monitor_mut(&mut monitor),
            0,
        )?;
        if tessellation.is_empty() {
            if let Some(m) = monitor_mut(&mut monitor) {
                m.current_state("FAILED", None, &tessellation);
            }
            return Err(Error::illegal_argument(
                "Unable to Tessellate shape. Possible malformed shape detected.",
            ));
        }
        if let Some(m) = monitor_mut(&mut monitor) {
            m.current_state("COMPLETED", None, &tessellation);
        }
        Ok(tessellation)
    }

    /// The main ear-slicing loop, Lucene's `earcutLinkedList`.
    ///
    /// Lucene threads an unused polygon argument and a return value through the
    /// recursion; both are dropped here, and the tessellation is accumulated in
    /// the caller's vector.
    fn earcut_linked_list(
        &mut self,
        curr_ear: Option<usize>,
        tessellation: &mut Vec<Triangle>,
        mut state: State,
        morton_optimized: bool,
        mut monitor: Option<&mut dyn Monitor>,
        depth: usize,
    ) -> Result<()> {
        let mut curr_ear = curr_ear;
        'earcut: loop {
            let Some(mut curr) = curr_ear else {
                return Ok(());
            };
            if self.nodes[curr].previous == self.nodes[curr].next {
                return Ok(());
            }

            let mut stop = curr;
            loop {
                if let Some(m) = monitor_mut(&mut monitor) {
                    self.notify_state(state, depth, m, Some(curr), tessellation);
                }
                let prev = self.nodes[curr].previous;
                let next = self.nodes[curr].next;
                let is_reflex = area(
                    self.nodes[prev].x_value,
                    self.nodes[prev].y_value,
                    self.nodes[curr].x_value,
                    self.nodes[curr].y_value,
                    self.nodes[next].x_value,
                    self.nodes[next].y_value,
                ) >= 0.0;

                if !is_reflex && self.is_ear(curr, morton_optimized) {
                    let ab_from_polygon = self.nodes[prev].is_next_edge_from_polygon;
                    let bc_from_polygon = self.nodes[curr].is_next_edge_from_polygon;
                    let ca_from_polygon = self.is_edge_from_polygon(prev, next, morton_optimized);
                    tessellation.push(self.make_triangle(
                        prev,
                        ab_from_polygon,
                        curr,
                        bc_from_polygon,
                        next,
                        ca_from_polygon,
                    ));
                    self.remove_node(curr, ca_from_polygon);

                    // Skipping to the next node leaves fewer sliver triangles.
                    curr = self.nodes[next].next;
                    stop = curr;
                } else {
                    curr = next;
                    if curr == stop {
                        match state {
                            State::Init => {
                                // Try filtering points and slicing again.
                                curr_ear = self.filter_points(Some(curr), None);
                                state = State::Cure;
                                continue 'earcut;
                            }
                            State::Cure => {
                                // Try curing all small self-intersections locally.
                                curr_ear = self.cure_local_intersections(
                                    curr,
                                    tessellation,
                                    morton_optimized,
                                );
                                state = State::Split;
                                continue 'earcut;
                            }
                            State::Split => {
                                // As a last resort, try splitting the ring into two.
                                if !self.split_earcut(
                                    curr,
                                    tessellation,
                                    morton_optimized,
                                    monitor_mut(&mut monitor),
                                    depth + 1,
                                )? {
                                    if let Some(m) = monitor_mut(&mut monitor) {
                                        let status = format!("{}[FAILED]", state.name());
                                        self.notify(&status, m, Some(curr), tessellation);
                                    }
                                    return Err(Error::illegal_argument(
                                        "Unable to Tessellate shape. Possible malformed \
                                         shape detected.",
                                    ));
                                }
                            }
                        }
                        break;
                    }
                }

                if self.nodes[curr].previous == self.nodes[curr].next {
                    break;
                }
            }
            break;
        }
        Ok(())
    }

    /// Builds a [`Triangle`] from three nodes and their polygon-edge flags.
    fn make_triangle(
        &self,
        a: usize,
        ab_from_polygon: bool,
        b: usize,
        bc_from_polygon: bool,
        c: usize,
        ca_from_polygon: bool,
    ) -> Triangle {
        Triangle {
            encoded_x: [self.nodes[a].x, self.nodes[b].x, self.nodes[c].x],
            encoded_y: [self.nodes[a].y, self.nodes[b].y, self.nodes[c].y],
            x: [
                self.nodes[a].x_value,
                self.nodes[b].x_value,
                self.nodes[c].x_value,
            ],
            y: [
                self.nodes[a].y_value,
                self.nodes[b].y_value,
                self.nodes[c].y_value,
            ],
            edge_from_polygon: [ab_from_polygon, bc_from_polygon, ca_from_polygon],
        }
    }
}

impl Mesh {
    /// Whether `candidate` lies inside the ear at `ear` and forms a reflex
    /// angle, the test shared by `isEar` and `mortonIsEar`.
    fn ear_contains_reflex(&self, ear: usize, candidate: usize) -> bool {
        let previous = self.nodes[ear].previous;
        let next = self.nodes[ear].next;
        let c = self.nodes[candidate];
        point_in_ear(
            c.x_value,
            c.y_value,
            self.nodes[previous].x_value,
            self.nodes[previous].y_value,
            self.nodes[ear].x_value,
            self.nodes[ear].y_value,
            self.nodes[next].x_value,
            self.nodes[next].y_value,
        ) && area(
            self.nodes[c.previous].x_value,
            self.nodes[c.previous].y_value,
            c.x_value,
            c.y_value,
            self.nodes[c.next].x_value,
            self.nodes[c.next].y_value,
        ) >= 0.0
    }

    /// Whether a node forms a valid ear with its neighbours, Lucene's `isEar`.
    fn is_ear(&self, ear: usize, morton_optimized: bool) -> bool {
        if morton_optimized {
            return self.morton_is_ear(ear);
        }

        // Make sure there are no other points inside the potential ear.
        let previous = self.nodes[ear].previous;
        let next = self.nodes[ear].next;
        let mut node = self.nodes[next].next;
        while node != previous {
            if self.ear_contains_reflex(ear, node) {
                return false;
            }
            node = self.nodes[node].next;
        }
        true
    }

    /// The morton-accelerated ear test, Lucene's `mortonIsEar`.
    fn morton_is_ear(&self, ear: usize) -> bool {
        let previous = self.nodes[ear].previous;
        let next = self.nodes[ear].next;
        // The bits of negative encoded values are flipped so their unsigned
        // order matches numeric order.
        let min_tx = self.nodes[previous]
            .x
            .min(self.nodes[ear].x)
            .min(self.nodes[next].x)
            ^ i32::MIN;
        let min_ty = self.nodes[previous]
            .y
            .min(self.nodes[ear].y)
            .min(self.nodes[next].y)
            ^ i32::MIN;
        let max_tx = self.nodes[previous]
            .x
            .max(self.nodes[ear].x)
            .max(self.nodes[next].x)
            ^ i32::MIN;
        let max_ty = self.nodes[previous]
            .y
            .max(self.nodes[ear].y)
            .max(self.nodes[next].y)
            ^ i32::MIN;

        let min_z = bit_util::interleave(min_tx, min_ty);
        let max_z = bit_util::interleave(max_tx, max_ty);

        let previous_idx = self.nodes[previous].idx;
        let next_idx = self.nodes[next].idx;
        let mut p = self.nodes[ear].previous_z;
        let mut n = self.nodes[ear].next_z;

        // Points inside the triangle, walked in both directions at once.
        while let (Some(pv), Some(nv)) = (p, n) {
            if self.nodes[pv].morton < min_z || self.nodes[nv].morton > max_z {
                break;
            }
            if self.nodes[pv].idx != previous_idx
                && self.nodes[pv].idx != next_idx
                && self.ear_contains_reflex(ear, pv)
            {
                return false;
            }
            p = self.nodes[pv].previous_z;

            if self.nodes[nv].idx != previous_idx
                && self.nodes[nv].idx != next_idx
                && self.ear_contains_reflex(ear, nv)
            {
                return false;
            }
            n = self.nodes[nv].next_z;
        }

        // Then the remaining points in decreasing z-order.
        while let Some(pv) = p {
            if self.nodes[pv].morton < min_z {
                break;
            }
            if self.nodes[pv].idx != previous_idx
                && self.nodes[pv].idx != next_idx
                && self.ear_contains_reflex(ear, pv)
            {
                return false;
            }
            p = self.nodes[pv].previous_z;
        }

        // And in increasing z-order.
        while let Some(nv) = n {
            if self.nodes[nv].morton > max_z {
                break;
            }
            if self.nodes[nv].idx != previous_idx
                && self.nodes[nv].idx != next_idx
                && self.ear_contains_reflex(ear, nv)
            {
                return false;
            }
            n = self.nodes[nv].next_z;
        }

        true
    }
}

impl Mesh {
    /// Removes small local self-intersections, Lucene's
    /// `cureLocalIntersections`.
    ///
    /// Lucene adds the same triangle twice here; the port keeps that.
    fn cure_local_intersections(
        &mut self,
        start_node: usize,
        tessellation: &mut Vec<Triangle>,
        morton_optimized: bool,
    ) -> Option<usize> {
        let mut node = start_node;
        let mut start = start_node;
        loop {
            let next_node = self.nodes[node].next;
            let a = self.nodes[node].previous;
            let b = self.nodes[next_node].next;

            // A self-intersection where `(v[i-1], v[i])` meets `(v[i+1], v[i+2])`.
            if !self.is_vertex_equals(a, b)
                && lines_intersect(
                    self.nodes[a].x_value,
                    self.nodes[a].y_value,
                    self.nodes[node].x_value,
                    self.nodes[node].y_value,
                    self.nodes[next_node].x_value,
                    self.nodes[next_node].y_value,
                    self.nodes[b].x_value,
                    self.nodes[b].y_value,
                )
                && self.is_locally_inside(a, b)
                && self.is_locally_inside(b, a)
                // Expensive, so it goes last.
                && !self.is_intersecting_polygon(
                    a,
                    self.nodes[a].x_value,
                    self.nodes[a].y_value,
                    self.nodes[b].x_value,
                    self.nodes[b].y_value,
                )
            {
                let ab_from_polygon = if self.nodes[a].next == node {
                    self.nodes[a].is_next_edge_from_polygon
                } else {
                    self.is_edge_from_polygon(a, node, morton_optimized)
                };
                let bc_from_polygon = if self.nodes[node].next == b {
                    self.nodes[node].is_next_edge_from_polygon
                } else {
                    self.is_edge_from_polygon(node, b, morton_optimized)
                };
                let ca_from_polygon = if self.nodes[b].next == a {
                    self.nodes[b].is_next_edge_from_polygon
                } else {
                    self.is_edge_from_polygon(a, b, morton_optimized)
                };
                let triangle = self.make_triangle(
                    a,
                    ab_from_polygon,
                    node,
                    bc_from_polygon,
                    b,
                    ca_from_polygon,
                );
                tessellation.push(triangle);
                tessellation.push(triangle);

                self.remove_node(node, ca_from_polygon);
                let following = self.nodes[node].next;
                self.remove_node(following, ca_from_polygon);
                node = b;
                start = b;
            }

            node = self.nodes[node].next;
            if node == start {
                break;
            }
        }
        Some(node)
    }

    /// Splits the ring along a valid diagonal and earcuts both halves,
    /// Lucene's `splitEarcut`.
    ///
    /// Returns `false` when no split was possible and area remains.
    fn split_earcut(
        &mut self,
        start: usize,
        tessellation: &mut Vec<Triangle>,
        morton_optimized: bool,
        mut monitor: Option<&mut dyn Monitor>,
        depth: usize,
    ) -> Result<bool> {
        let mut search_node = start;
        loop {
            let next_node = self.nodes[search_node].next;
            let mut diagonal = self.nodes[next_node].next;
            while diagonal != self.nodes[search_node].previous {
                if self.nodes[search_node].idx != self.nodes[diagonal].idx
                    && self.is_valid_diagonal(search_node, diagonal)
                {
                    let edge = self.is_edge_from_polygon(search_node, diagonal, morton_optimized);
                    let mut split_node = self.split_polygon(search_node, diagonal, edge);
                    search_node = self
                        .filter_points(Some(search_node), Some(self.nodes[search_node].next))
                        .expect("filtering a live ring yields a node");
                    split_node = self
                        .filter_points(Some(split_node), Some(self.nodes[split_node].next))
                        .expect("filtering a live ring yields a node");
                    if morton_optimized {
                        self.sort_by_morton_with_reset(search_node);
                        self.sort_by_morton_with_reset(split_node);
                    }
                    if let Some(m) = monitor_mut(&mut monitor) {
                        let left = self.get_points(search_node);
                        let right = self.get_points(split_node);
                        m.start_split(&format!("SPLIT[{depth}]"), &left, &right);
                    }
                    self.earcut_linked_list(
                        Some(search_node),
                        tessellation,
                        State::Init,
                        morton_optimized,
                        monitor_mut(&mut monitor),
                        depth,
                    )?;
                    self.earcut_linked_list(
                        Some(split_node),
                        tessellation,
                        State::Init,
                        morton_optimized,
                        monitor_mut(&mut monitor),
                        depth,
                    )?;
                    if let Some(m) = monitor_mut(&mut monitor) {
                        m.end_split(&format!("SPLIT[{depth}]"));
                    }
                    return Ok(true);
                }
                diagonal = self.nodes[diagonal].next;
            }
            search_node = self.nodes[search_node].next;
            if search_node == start {
                break;
            }
        }
        // If there is some area left, the split failed.
        Ok(self.signed_area(start, start) == 0.0)
    }
}

impl Mesh {
    /// Verifies that no ring edge overlaps a ring edge, Lucene's
    /// `checkIntersection`.
    fn check_intersection(&self, a: usize, is_morton: bool) -> Result<()> {
        let mut next = self.nodes[a].next;
        loop {
            let inner_next = self.nodes[next].next;
            if is_morton {
                self.morton_check_intersection(next, inner_next)?;
            } else {
                let mut inner = inner_next;
                loop {
                    self.check_intersection_point(next, inner)?;
                    inner = self.nodes[inner].next;
                    if inner == self.nodes[next].previous {
                        break;
                    }
                }
            }
            next = self.nodes[next].next;
            if next == self.nodes[a].previous {
                break;
            }
        }
        Ok(())
    }

    /// The morton-accelerated overlap check, Lucene's
    /// `mortonCheckIntersection`.
    fn morton_check_intersection(&self, a: usize, b: usize) -> Result<()> {
        let a_next = self.nodes[a].next;
        let min_tx = self.nodes[a].x.min(self.nodes[a_next].x) ^ i32::MIN;
        let min_ty = self.nodes[a].y.min(self.nodes[a_next].y) ^ i32::MIN;
        let max_tx = self.nodes[a].x.max(self.nodes[a_next].x) ^ i32::MIN;
        let max_ty = self.nodes[a].y.max(self.nodes[a_next].y) ^ i32::MIN;

        let min_z = bit_util::interleave(min_tx, min_ty);
        let max_z = bit_util::interleave(max_tx, max_ty);

        let mut p = self.nodes[b].previous_z;
        let mut n = self.nodes[b].next_z;
        while let (Some(pv), Some(nv)) = (p, n) {
            if self.nodes[pv].morton < min_z || self.nodes[nv].morton > max_z {
                break;
            }
            self.check_intersection_point(pv, a)?;
            p = self.nodes[pv].previous_z;
            self.check_intersection_point(nv, a)?;
            n = self.nodes[nv].next_z;
        }
        while let Some(pv) = p {
            if self.nodes[pv].morton < min_z {
                break;
            }
            self.check_intersection_point(pv, a)?;
            p = self.nodes[pv].previous_z;
        }
        while let Some(nv) = n {
            if self.nodes[nv].morton > max_z {
                break;
            }
            self.check_intersection_point(nv, a)?;
            n = self.nodes[nv].next_z;
        }
        Ok(())
    }

    /// Rejects a crossing or, for two polygon edges, an overlapping pair,
    /// Lucene's `checkIntersectionPoint`.
    fn check_intersection_point(&self, a: usize, b: usize) -> Result<()> {
        if a == b {
            return Ok(());
        }
        let a_next = self.nodes[a].next;
        let b_next = self.nodes[b].next;

        if self.nodes[a].y_value.max(self.nodes[a_next].y_value)
            <= self.nodes[b].y_value.min(self.nodes[b_next].y_value)
            || self.nodes[a].y_value.min(self.nodes[a_next].y_value)
                >= self.nodes[b].y_value.max(self.nodes[b_next].y_value)
            || self.nodes[a].x_value.max(self.nodes[a_next].x_value)
                <= self.nodes[b].x_value.min(self.nodes[b_next].x_value)
            || self.nodes[a].x_value.min(self.nodes[a_next].x_value)
                >= self.nodes[b].x_value.max(self.nodes[b_next].x_value)
        {
            return Ok(());
        }

        if line_crosses_line(
            self.nodes[a].x_value,
            self.nodes[a].y_value,
            self.nodes[a_next].x_value,
            self.nodes[a_next].y_value,
            self.nodes[b].x_value,
            self.nodes[b].y_value,
            self.nodes[b_next].x_value,
            self.nodes[b_next].y_value,
        ) {
            // Line AB as a1x + b1y = c1, line CD as a2x + b2y = c2.
            let a1 = self.nodes[a_next].y_value - self.nodes[a].y_value;
            let b1 = self.nodes[a].x_value - self.nodes[a_next].x_value;
            let c1 = a1 * self.nodes[a].x_value + b1 * self.nodes[a].y_value;
            let a2 = self.nodes[b_next].y_value - self.nodes[b].y_value;
            let b2 = self.nodes[b].x_value - self.nodes[b_next].x_value;
            let c2 = a2 * self.nodes[b].x_value + b2 * self.nodes[b].y_value;
            let determinant = a1 * b2 - a2 * b1;
            let x = (b2 * c1 - b1 * c2) / determinant;
            let y = (a1 * c2 - a2 * c1) / determinant;
            return Err(Error::illegal_argument(format!(
                "Polygon self-intersection at lat={y} lon={x}"
            )));
        }

        if self.nodes[a].is_next_edge_from_polygon
            && self.nodes[b].is_next_edge_from_polygon
            && line_overlap_line(
                self.nodes[a].x_value,
                self.nodes[a].y_value,
                self.nodes[a_next].x_value,
                self.nodes[a_next].y_value,
                self.nodes[b].x_value,
                self.nodes[b].y_value,
                self.nodes[b_next].x_value,
                self.nodes[b_next].y_value,
            )
        {
            return Err(Error::illegal_argument(format!(
                "Polygon ring self-intersection at lat={} lon={}",
                self.nodes[a].y_value, self.nodes[a].x_value
            )));
        }
        Ok(())
    }
}

impl Mesh {
    /// Whether the edge from `a` to `b` lies on the ring, Lucene's
    /// `isEdgeFromPolygon`.
    fn is_edge_from_polygon(&self, a: usize, b: usize, is_morton: bool) -> bool {
        if is_morton {
            return self.is_morton_edge_from_polygon(a, b);
        }
        let mut next = a;
        loop {
            let n = self.nodes[next];
            if self.is_point_in_line_nodes(next, n.next, a)
                && self.is_point_in_line_nodes(next, n.next, b)
            {
                return n.is_next_edge_from_polygon;
            }
            let previous = n.previous;
            if self.is_point_in_line_nodes(next, previous, a)
                && self.is_point_in_line_nodes(next, previous, b)
            {
                return self.nodes[previous].is_next_edge_from_polygon;
            }
            next = n.next;
            if next == a {
                break;
            }
        }
        false
    }

    /// The morton-accelerated `isEdgeFromPolygon`, Lucene's
    /// `isMortonEdgeFromPolygon`.
    fn is_morton_edge_from_polygon(&self, a: usize, b: usize) -> bool {
        // Edge bounding box, with the bits of negative encoded values flipped.
        let min_tx = self.nodes[a].x.min(self.nodes[b].x) ^ i32::MIN;
        let min_ty = self.nodes[a].y.min(self.nodes[b].y) ^ i32::MIN;
        let max_tx = self.nodes[a].x.max(self.nodes[b].x) ^ i32::MIN;
        let max_ty = self.nodes[a].y.max(self.nodes[b].y) ^ i32::MIN;

        let min_z = bit_util::interleave(min_tx, min_ty);
        let max_z = bit_util::interleave(max_tx, max_ty);

        let mut p = self.nodes[a].previous_z;
        let mut n = self.nodes[a].next_z;
        while let (Some(pv), Some(nv)) = (p, n) {
            if self.nodes[pv].morton < min_z || self.nodes[nv].morton > max_z {
                break;
            }
            if let Some(found) = self.morton_edge_from_polygon_node(pv, a, b) {
                return found;
            }
            p = self.nodes[pv].previous_z;
            if let Some(found) = self.morton_edge_from_polygon_node(nv, a, b) {
                return found;
            }
            n = self.nodes[nv].next_z;
        }
        while let Some(pv) = p {
            if self.nodes[pv].morton < min_z {
                break;
            }
            if let Some(found) = self.morton_edge_from_polygon_node(pv, a, b) {
                return found;
            }
            p = self.nodes[pv].previous_z;
        }
        while let Some(nv) = n {
            if self.nodes[nv].morton > max_z {
                break;
            }
            if let Some(found) = self.morton_edge_from_polygon_node(nv, a, b) {
                return found;
            }
            n = self.nodes[nv].next_z;
        }
        false
    }

    /// Runs the edge test at one node for [`Self::is_morton_edge_from_polygon`].
    fn morton_edge_from_polygon_node(&self, node: usize, a: usize, b: usize) -> Option<bool> {
        let next = self.nodes[node].next;
        if self.is_point_in_line_nodes(node, next, a) && self.is_point_in_line_nodes(node, next, b)
        {
            return Some(self.nodes[node].is_next_edge_from_polygon);
        }
        let previous = self.nodes[node].previous;
        if self.is_point_in_line_nodes(node, previous, a)
            && self.is_point_in_line_nodes(node, previous, b)
        {
            return Some(self.nodes[previous].is_next_edge_from_polygon);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of a polygon ring, by the shoelace formula.
    fn ring_area(lats: &[f64], lons: &[f64]) -> f64 {
        let n = lats.len() - 1;
        let mut sum = 0.0;
        for i in 0..n {
            sum += lons[i] * lats[i + 1] - lons[i + 1] * lats[i];
        }
        (sum / 2.0).abs()
    }

    /// The total area of a tessellation, as the sum of its triangles.
    fn mesh_area(triangles: &[Triangle]) -> f64 {
        triangles
            .iter()
            .map(|t| {
                (t.x(0) * (t.y(1) - t.y(2))
                    + t.x(1) * (t.y(2) - t.y(0))
                    + t.x(2) * (t.y(0) - t.y(1)))
                .abs()
                    / 2.0
            })
            .sum()
    }

    fn square() -> Polygon {
        Polygon::new(
            vec![0.0, 0.0, 10.0, 10.0, 0.0],
            vec![0.0, 10.0, 10.0, 0.0, 0.0],
            Vec::new(),
        )
        .unwrap()
    }

    #[test]
    fn a_square_triangulates_into_two_triangles() {
        let triangles = tessellate(&square(), false).unwrap();
        assert_eq!(triangles.len(), 2);
        assert!((mesh_area(&triangles) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn a_polygon_with_a_hole_is_triangulated() {
        let hole = Polygon::new(
            vec![1.0, 1.0, 8.0, 8.0, 1.0],
            vec![1.0, 8.0, 8.0, 1.0, 1.0],
            Vec::new(),
        )
        .unwrap();
        let polygon = Polygon::new(
            vec![0.0, 0.0, 10.0, 10.0, 0.0],
            vec![0.0, 10.0, 10.0, 0.0, 0.0],
            vec![hole],
        )
        .unwrap();
        let triangles = tessellate(&polygon, true).unwrap();
        assert_eq!(triangles.len(), 8);
        // The shell minus the hole.
        assert!((mesh_area(&triangles) - (100.0 - 49.0)).abs() < 1e-9);
    }

    #[test]
    fn a_hole_outside_the_shell_is_rejected() {
        let hole = Polygon::new(
            vec![20.0, 20.0, 25.0, 25.0, 20.0],
            vec![20.0, 25.0, 25.0, 20.0, 20.0],
            Vec::new(),
        )
        .unwrap();
        let polygon = Polygon::new(
            vec![0.0, 0.0, 10.0, 10.0, 0.0],
            vec![0.0, 10.0, 10.0, 0.0, 0.0],
            vec![hole],
        )
        .unwrap();
        assert!(tessellate(&polygon, false).is_err());
    }

    #[test]
    fn a_self_intersecting_ring_is_rejected() {
        let bowtie = Polygon::new(
            vec![0.0, 0.0, 10.0, 10.0, 0.0],
            vec![0.0, 10.0, 0.0, 10.0, 0.0],
            Vec::new(),
        )
        .unwrap();
        assert!(tessellate(&bowtie, true).is_err());
    }

    #[test]
    fn a_cartesian_square_triangulates() {
        let polygon = XYPolygon::new(
            vec![0.0, 10.0, 10.0, 0.0, 0.0],
            vec![0.0, 0.0, 10.0, 10.0, 0.0],
            Vec::new(),
        )
        .unwrap();
        let triangles = tessellate_xy(&polygon, true).unwrap();
        assert_eq!(triangles.len(), 2);
    }

    #[test]
    fn a_large_ring_uses_the_z_order_path() {
        let points = 200usize;
        let mut lats = Vec::new();
        let mut lons = Vec::new();
        for i in 0..points {
            let theta = std::f64::consts::TAU * i as f64 / points as f64;
            lats.push(10.0 * theta.sin());
            lons.push(20.0 * theta.cos());
        }
        lats.push(lats[0]);
        lons.push(lons[0]);
        let polygon = Polygon::new(lats.clone(), lons.clone(), Vec::new()).unwrap();
        // Above the threshold, so the morton code path runs.
        assert!(polygon.num_points() > VERTEX_THRESHOLD);

        let triangles = tessellate(&polygon, true).unwrap();
        assert_eq!(triangles.len(), points - 2);
        assert!((mesh_area(&triangles) - ring_area(&lats, &lons)).abs() < 1e-6);
    }

    #[test]
    fn the_line_helpers_agree_with_orientation() {
        assert!(lines_intersect(0.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 0.0));
        assert!(!lines_intersect(0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0));
    }
}
