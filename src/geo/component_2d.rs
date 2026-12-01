//! Two-dimensional geometry objects, Lucene's `Component2D`.
//!
//! A [`Component2D`] knows how it relates to a bounding box, a line, a triangle
//! and a point, which is everything the points query layer needs to decide
//! whether the points inside a cell can match. The leaf shapes are rectangles,
//! points, lines and polygons; [`ComponentTree`](super::component_tree) combines
//! several of them into one.
//!
//! Lucene overloads each method with a variant that computes the bounding box of
//! the line or triangle first. Rust has no overloading, so those are the
//! `*_segment`, `*_points` and `*_xy` methods here.

#![allow(clippy::too_many_arguments)]

use crate::index::Relation;

use super::geo_utils::orient;

/// How a query shape relates to a triangle, Lucene's
/// `Component2D.WithinRelation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithinRelation {
    /// The shape is a candidate for being within: it is fully inside the
    /// triangle, or it only touches edges that do not belong to the shape.
    Candidate,
    /// The shape touches an edge that belongs to it, or a triangle point is
    /// inside the shape.
    NotWithin,
    /// The shape is disjoint from the triangle.
    Disjoint,
}

impl WithinRelation {
    /// The name Lucene gives this relation.
    pub const fn name(self) -> &'static str {
        match self {
            WithinRelation::Candidate => "CANDIDATE",
            WithinRelation::NotWithin => "NOTWITHIN",
            WithinRelation::Disjoint => "DISJOINT",
        }
    }
}

/// A 2D geometry object that supports spatial relationships with bounding boxes,
/// triangles and points, Lucene's `Component2D`.
///
/// The `Send + Sync` supertraits let a query own a component behind a
/// `Box<dyn Component2D>` and still satisfy the [`Query`](crate::search::Query)
/// trait.
pub trait Component2D: Send + Sync {
    /// Minimum X value.
    fn min_x(&self) -> f64;
    /// Maximum X value.
    fn max_x(&self) -> f64;
    /// Minimum Y value.
    fn min_y(&self) -> f64;
    /// Maximum Y value.
    fn max_y(&self) -> f64;

    /// Whether this component contains the point `x`/`y`.
    fn contains(&self, x: f64, y: f64) -> bool;

    /// How this component relates to a bounding box.
    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation;

    /// Whether this component intersects the line `a`-`b`, whose bounding box is
    /// `min_x..max_x`/`min_y..max_y`.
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
    ) -> bool;

    /// Whether this component intersects the triangle `a`-`b`-`c`, whose
    /// bounding box is `min_x..max_x`/`min_y..max_y`.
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
    ) -> bool;

    /// Whether this component contains the line `a`-`b`, whose bounding box is
    /// `min_x..max_x`/`min_y..max_y`.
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
    ) -> bool;

    /// Whether this component contains the triangle `a`-`b`-`c`, whose bounding
    /// box is `min_x..max_x`/`min_y..max_y`.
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
    ) -> bool;

    /// The within relation of this component with a point.
    fn within_point(&self, x: f64, y: f64) -> WithinRelation;

    /// The within relation of this component with the line `a`-`b`, whose
    /// bounding box is `min_x..max_x`/`min_y..max_y`. `ab` says whether the
    /// segment `a`-`b` belongs to the original shape.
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
    ) -> WithinRelation;

    /// The within relation of this component with the triangle `a`-`b`-`c`,
    /// whose bounding box is `min_x..max_x`/`min_y..max_y`. `ab`, `bc` and `ca`
    /// say whether the matching edge belongs to the original shape.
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
    ) -> WithinRelation;

    /// [`intersects_line`](Component2D::intersects_line) over a line given by its
    /// two endpoints.
    fn intersects_line_segment(&self, a_x: f64, a_y: f64, b_x: f64, b_y: f64) -> bool {
        let (min_x, max_x) = (a_x.min(b_x), a_x.max(b_x));
        let (min_y, max_y) = (a_y.min(b_y), a_y.max(b_y));
        self.intersects_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y)
    }

    /// [`intersects_triangle`](Component2D::intersects_triangle) over a triangle
    /// given by its three vertices.
    fn intersects_triangle_points(
        &self,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
    ) -> bool {
        let (min_x, max_x) = (a_x.min(b_x).min(c_x), a_x.max(b_x).max(c_x));
        let (min_y, max_y) = (a_y.min(b_y).min(c_y), a_y.max(b_y).max(c_y));
        self.intersects_triangle(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y)
    }

    /// [`contains_line`](Component2D::contains_line) over a line given by its two
    /// endpoints.
    fn contains_line_segment(&self, a_x: f64, a_y: f64, b_x: f64, b_y: f64) -> bool {
        let (min_x, max_x) = (a_x.min(b_x), a_x.max(b_x));
        let (min_y, max_y) = (a_y.min(b_y), a_y.max(b_y));
        self.contains_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y)
    }

    /// [`contains_triangle`](Component2D::contains_triangle) over a triangle
    /// given by its three vertices.
    fn contains_triangle_points(
        &self,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
    ) -> bool {
        let (min_x, max_x) = (a_x.min(b_x).min(c_x), a_x.max(b_x).max(c_x));
        let (min_y, max_y) = (a_y.min(b_y).min(c_y), a_y.max(b_y).max(c_y));
        self.contains_triangle(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y)
    }

    /// [`within_line`](Component2D::within_line) over a line given by its two
    /// endpoints.
    fn within_line_segment(
        &self,
        a_x: f64,
        a_y: f64,
        ab: bool,
        b_x: f64,
        b_y: f64,
    ) -> WithinRelation {
        let (min_x, max_x) = (a_x.min(b_x), a_x.max(b_x));
        let (min_y, max_y) = (a_y.min(b_y), a_y.max(b_y));
        self.within_line(min_x, max_x, min_y, max_y, a_x, a_y, ab, b_x, b_y)
    }

    /// [`within_triangle`](Component2D::within_triangle) over a triangle given by
    /// its three vertices.
    fn within_triangle_points(
        &self,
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
        let (min_x, max_x) = (a_x.min(b_x).min(c_x), a_x.max(b_x).max(c_x));
        let (min_y, max_y) = (a_y.min(b_y).min(c_y), a_y.max(b_y).max(c_y));
        self.within_triangle(
            min_x, max_x, min_y, max_y, a_x, a_y, ab, b_x, b_y, bc, c_x, c_y, ca,
        )
    }
}

/// Whether the bounding boxes `1` and `2` are disjoint, Lucene's
/// `Component2D.disjoint`.
pub fn disjoint(
    min_x1: f64,
    max_x1: f64,
    min_y1: f64,
    max_y1: f64,
    min_x2: f64,
    max_x2: f64,
    min_y2: f64,
    max_y2: f64,
) -> bool {
    max_y1 < min_y2 || min_y1 > max_y2 || max_x1 < min_x2 || min_x1 > max_x2
}

/// Whether bounding box `1` is within bounding box `2`, Lucene's
/// `Component2D.within`.
pub fn within(
    min_x1: f64,
    max_x1: f64,
    min_y1: f64,
    max_y1: f64,
    min_x2: f64,
    max_x2: f64,
    min_y2: f64,
    max_y2: f64,
) -> bool {
    min_y2 <= min_y1 && max_y2 >= max_y1 && min_x2 <= min_x1 && max_x2 >= max_x1
}

/// Whether the box `min_x..max_x`/`min_y..max_y` contains `x`/`y`, Lucene's
/// `Component2D.containsPoint`.
pub fn contains_point(x: f64, y: f64, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> bool {
    x >= min_x && x <= max_x && y >= min_y && y <= max_y
}

/// Whether `x`/`y` lies inside the triangle, using the winding order method,
/// Lucene's `Component2D.pointInTriangle`.
pub fn point_in_triangle(
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    x: f64,
    y: f64,
    a_x: f64,
    a_y: f64,
    b_x: f64,
    b_y: f64,
    c_x: f64,
    c_y: f64,
) -> bool {
    // The bounding box check filters out coplanar points that are not part of a
    // degenerate triangle (a point or a line).
    if x >= min_x && x <= max_x && y >= min_y && y <= max_y {
        let a = orient(x, y, a_x, a_y, b_x, b_y);
        let b = orient(x, y, b_x, b_y, c_x, c_y);
        if a == 0 || b == 0 || (a < 0) == (b < 0) {
            let c = orient(x, y, c_x, c_y, a_x, a_y);
            return c == 0 || (c < 0) == (b < 0 || a < 0);
        }
        return false;
    }
    false
}
