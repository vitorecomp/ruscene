//! A balanced interval tree of edges, Lucene's `EdgeTree`.
//!
//! Each node holds one edge of a line or polygon, and the maximum Y of itself
//! and all its children, which lets a query skip whole subtrees. Construction
//! takes `O(n log n)`; the queries are `O(n)` but usually far faster than brute
//! force.

#![allow(clippy::too_many_arguments)]

use super::component_2d::contains_point;
use super::geo_utils::{line_crosses_line, line_crosses_line_with_boundary, orient};

/// The point is not on an edge and crosses the subtree an even number of times.
const FALSE: u8 = 0x00;
/// The point crosses the subtree an odd number of times.
const TRUE: u8 = 0x01;
/// The point is on one of the edges.
const ON_EDGE: u8 = 0x02;

/// One edge of a line or polygon, and its subtree, Lucene's `EdgeTree`.
pub(crate) struct EdgeTree {
    /// X of the first vertex, in the original order.
    pub(crate) x1: f64,
    /// Y of the first vertex, in the original order.
    pub(crate) y1: f64,
    /// X of the second vertex, in the original order.
    pub(crate) x2: f64,
    /// Y of the second vertex, in the original order.
    pub(crate) y2: f64,
    /// Minimum Y of this edge.
    pub(crate) low: f64,
    /// Maximum Y of this edge or any of its children.
    pub(crate) max: f64,
    /// Left child, or `None`.
    left: Option<Box<EdgeTree>>,
    /// Right child, or `None`.
    right: Option<Box<EdgeTree>>,
}

impl Default for EdgeTree {
    fn default() -> EdgeTree {
        EdgeTree {
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: 0.0,
            low: 0.0,
            max: 0.0,
            left: None,
            right: None,
        }
    }
}

impl EdgeTree {
    fn new(x1: f64, y1: f64, x2: f64, y2: f64, low: f64, max: f64) -> EdgeTree {
        EdgeTree {
            x1,
            y1,
            x2,
            y2,
            low,
            max,
            left: None,
            right: None,
        }
    }

    /// Whether the point is on an edge or crosses the subtree an odd number of
    /// times, Lucene's `EdgeTree.contains`.
    pub(crate) fn contains(&self, x: f64, y: f64) -> bool {
        self.contains_pn_poly(x, y) > FALSE
    }

    /// `0x00` when the point crosses the subtree an even number of times, `0x01`
    /// when it crosses an odd number of times, `0x02` when it is on an edge,
    /// Lucene's `EdgeTree.containsPnPoly`.
    ///
    /// Ported from <https://www.ecse.rpi.edu/~wrf/Research/Short_Notes/pnpoly.html>.
    fn contains_pn_poly(&self, x: f64, y: f64) -> u8 {
        let mut res = FALSE;
        if y <= self.max {
            if (y == self.y1 && y == self.y2)
                || ((y <= self.y1 && y >= self.y2) != (y >= self.y1 && y <= self.y2))
            {
                if (x == self.x1 && x == self.x2)
                    || (((x <= self.x1 && x >= self.x2) != (x >= self.x1 && x <= self.x2))
                        && orient(self.x1, self.y1, self.x2, self.y2, x, y) == 0)
                {
                    return ON_EDGE;
                } else if (self.y1 > y) != (self.y2 > y) {
                    res = if x < (self.x2 - self.x1) * (y - self.y1) / (self.y2 - self.y1) + self.x1
                    {
                        TRUE
                    } else {
                        FALSE
                    };
                }
            }
            if let Some(left) = &self.left {
                res ^= left.contains_pn_poly(x, y);
                if res & ON_EDGE == ON_EDGE {
                    return ON_EDGE;
                }
            }
            if let Some(right) = &self.right
                && y >= self.low
            {
                res ^= right.contains_pn_poly(x, y);
                if res & ON_EDGE == ON_EDGE {
                    return ON_EDGE;
                }
            }
        }
        res
    }

    /// Whether the point lies on the line, Lucene's `EdgeTree.isPointOnLine`.
    pub(crate) fn is_point_on_line(&self, x: f64, y: f64) -> bool {
        if y <= self.max {
            let outside = (self.y1 < y && self.y2 < y)
                || (self.y1 > y && self.y2 > y)
                || (self.x1 < x && self.x2 < x)
                || (self.x1 > x && self.x2 > x);
            if !outside && orient(self.x1, self.y1, self.x2, self.y2, x, y) == 0 {
                return true;
            }
            if let Some(left) = &self.left
                && left.is_point_on_line(x, y)
            {
                return true;
            }
            if let Some(right) = &self.right
                && y >= self.low
                && right.is_point_on_line(x, y)
            {
                return true;
            }
        }
        false
    }

    /// Whether the triangle crosses any edge in this subtree, Lucene's
    /// `EdgeTree.crossesTriangle`.
    pub(crate) fn crosses_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        ax: f64,
        ay: f64,
        bx: f64,
        by: f64,
        cx: f64,
        cy: f64,
        include_boundary: bool,
    ) -> bool {
        if min_y <= self.max {
            // Skip the subtree when the box is outside the edge's own box.
            let outside = (self.y1 < min_y && self.y2 < min_y)
                || (self.y1 > max_y && self.y2 > max_y)
                || (self.x1 < min_x && self.x2 < min_x)
                || (self.x1 > max_x && self.x2 > max_x);

            if !outside {
                let crosses = if include_boundary {
                    line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, ax, ay, bx, by,
                    ) || line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, bx, by, cx, cy,
                    ) || line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, cx, cy, ax, ay,
                    )
                } else {
                    line_crosses_line(self.x1, self.y1, self.x2, self.y2, ax, ay, bx, by)
                        || line_crosses_line(self.x1, self.y1, self.x2, self.y2, bx, by, cx, cy)
                        || line_crosses_line(self.x1, self.y1, self.x2, self.y2, cx, cy, ax, ay)
                };
                if crosses {
                    return true;
                }
            }

            if let Some(left) = &self.left
                && left.crosses_triangle(
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    ax,
                    ay,
                    bx,
                    by,
                    cx,
                    cy,
                    include_boundary,
                )
            {
                return true;
            }
            if let Some(right) = &self.right
                && max_y >= self.low
                && right.crosses_triangle(
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    ax,
                    ay,
                    bx,
                    by,
                    cx,
                    cy,
                    include_boundary,
                )
            {
                return true;
            }
        }
        false
    }

    /// Whether the box crosses any edge in this subtree, Lucene's
    /// `EdgeTree.crossesBox`.
    pub(crate) fn crosses_box(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        include_boundary: bool,
    ) -> bool {
        if min_y <= self.max {
            // If either end of the edge is inside the box, we are done.
            if contains_point(self.y1, self.x1, min_y, max_y, min_x, max_x)
                || contains_point(self.y2, self.x2, min_y, max_y, min_x, max_x)
            {
                return true;
            }

            let outside = (self.y1 < min_y && self.y2 < min_y)
                || (self.y1 > max_y && self.y2 > max_y)
                || (self.x1 < min_x && self.x2 < min_x)
                || (self.x1 > max_x && self.x2 > max_x);

            if !outside {
                let crosses = if include_boundary {
                    line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, min_x, min_y, max_x, min_y,
                    ) || line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, max_x, min_y, max_x, max_y,
                    ) || line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, max_x, max_y, min_x, max_y,
                    ) || line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, min_x, max_y, min_x, min_y,
                    )
                } else {
                    line_crosses_line(
                        self.x1, self.y1, self.x2, self.y2, min_x, min_y, max_x, min_y,
                    ) || line_crosses_line(
                        self.x1, self.y1, self.x2, self.y2, max_x, min_y, max_x, max_y,
                    ) || line_crosses_line(
                        self.x1, self.y1, self.x2, self.y2, max_x, max_y, min_x, max_y,
                    ) || line_crosses_line(
                        self.x1, self.y1, self.x2, self.y2, min_x, max_y, min_x, min_y,
                    )
                };
                if crosses {
                    return true;
                }
            }

            if let Some(left) = &self.left
                && left.crosses_box(min_x, max_x, min_y, max_y, include_boundary)
            {
                return true;
            }
            if let Some(right) = &self.right
                && max_y >= self.low
                && right.crosses_box(min_x, max_x, min_y, max_y, include_boundary)
            {
                return true;
            }
        }
        false
    }

    /// Whether the line `a2`-`b2` crosses any edge in this subtree, Lucene's
    /// `EdgeTree.crossesLine`.
    pub(crate) fn crosses_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a2x: f64,
        a2y: f64,
        b2x: f64,
        b2y: f64,
        include_boundary: bool,
    ) -> bool {
        if min_y <= self.max {
            let outside = (self.y1 < min_y && self.y2 < min_y)
                || (self.y1 > max_y && self.y2 > max_y)
                || (self.x1 < min_x && self.x2 < min_x)
                || (self.x1 > max_x && self.x2 > max_x);
            if !outside {
                let crosses = if include_boundary {
                    line_crosses_line_with_boundary(
                        self.x1, self.y1, self.x2, self.y2, a2x, a2y, b2x, b2y,
                    )
                } else {
                    line_crosses_line(self.x1, self.y1, self.x2, self.y2, a2x, a2y, b2x, b2y)
                };
                if crosses {
                    return true;
                }
            }
            if let Some(left) = &self.left
                && left.crosses_line(
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    a2x,
                    a2y,
                    b2x,
                    b2y,
                    include_boundary,
                )
            {
                return true;
            }
            if let Some(right) = &self.right
                && max_y >= self.low
                && right.crosses_line(
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                    a2x,
                    a2y,
                    b2x,
                    b2y,
                    include_boundary,
                )
            {
                return true;
            }
        }
        false
    }
}

/// Builds an edge interval tree from a set of geometry vertices, Lucene's
/// `EdgeTree.createTree`.
///
/// The two slices hold the coordinates of one polyline; a line with fewer than
/// two vertices yields no tree.
pub(crate) fn create_tree(x: &[f64], y: &[f64]) -> Option<Box<EdgeTree>> {
    if x.len() < 2 {
        return None;
    }
    let mut edges: Vec<EdgeTree> = Vec::with_capacity(x.len() - 1);
    for i in 1..x.len() {
        let (x1, y1, x2, y2) = (x[i - 1], y[i - 1], x[i], y[i]);
        edges.push(EdgeTree::new(x1, y1, x2, y2, y1.min(y2), y1.max(y2)));
    }
    edges.sort_by(|a, b| {
        a.low
            .total_cmp(&b.low)
            .then_with(|| a.max.total_cmp(&b.max))
    });
    // `isize` mirrors Java's inclusive `low`/`high` bounds.
    let high = edges.len() as isize - 1;
    create_from(&mut edges, 0, high)
}

/// Builds a balanced tree from sorted edges over the inclusive range
/// `low..=high`.
fn create_from(edges: &mut [EdgeTree], low: isize, high: isize) -> Option<Box<EdgeTree>> {
    if low > high {
        return None;
    }
    let mid = ((low + high) >> 1) as usize;
    let mut node = Box::new(std::mem::take(&mut edges[mid]));
    node.left = create_from(edges, low, mid as isize - 1);
    node.right = create_from(edges, mid as isize + 1, high);
    if let Some(left) = &node.left {
        node.max = node.max.max(left.max);
    }
    if let Some(right) = &node.right {
        node.max = node.max.max(right.max);
    }
    Some(node)
}
