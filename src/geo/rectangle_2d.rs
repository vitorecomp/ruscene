//! A bounding box as a geometry component, Lucene's `Rectangle2D`.

#![allow(clippy::too_many_arguments)]

use std::sync::LazyLock;

use crate::error::Result;
use crate::index::Relation;

use super::component_2d::{
    Component2D, WithinRelation, contains_point, disjoint, point_in_triangle, within,
};
use super::component_tree;
use super::geo_encoding_utils::{
    MAX_LON_ENCODED, MIN_LON_ENCODED, decode_latitude, decode_longitude, encode_latitude,
    encode_latitude_ceil, encode_longitude, encode_longitude_ceil,
};
use super::geo_utils::line_crosses_line_with_boundary;
use super::rectangle::Rectangle;
use super::xy_rectangle::XYRectangle;

/// The lowest longitude, at full quantization precision.
static MIN_LON_INCL_QUANTIZE: LazyLock<f64> = LazyLock::new(|| decode_longitude(MIN_LON_ENCODED));
/// The highest longitude, at full quantization precision.
static MAX_LON_INCL_QUANTIZE: LazyLock<f64> = LazyLock::new(|| decode_longitude(MAX_LON_ENCODED));

/// A bounding box as a [`Component2D`], Lucene's `Rectangle2D`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rectangle2D {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Rectangle2D {
    fn new(min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Rectangle2D {
        Rectangle2D {
            min_x,
            max_x,
            min_y,
            max_y,
        }
    }

    /// Builds a component from a cartesian rectangle, Lucene's
    /// `Rectangle2D.create(XYRectangle)`.
    pub fn from_xy_rectangle(rectangle: XYRectangle) -> Rectangle2D {
        Rectangle2D::new(
            f64::from(rectangle.min_x),
            f64::from(rectangle.max_x),
            f64::from(rectangle.min_y),
            f64::from(rectangle.max_y),
        )
    }

    /// Builds a component from a lat/lon rectangle, Lucene's
    /// `Rectangle2D.create(Rectangle)`.
    ///
    /// The box is quantized so it covers every coordinate that rounds into it. A
    /// box crossing the dateline becomes two components under a component tree.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when a coordinate cannot be
    /// quantized; a rectangle built through [`Rectangle::new`] never triggers
    /// this.
    pub fn from_rectangle(rectangle: Rectangle) -> Result<Box<dyn Component2D>> {
        // The behaviour of `LatLonPoint.newBoxQuery()`.
        let mut min_longitude = rectangle.min_lon;
        let mut crosses_dateline = rectangle.min_lon > rectangle.max_lon;
        if min_longitude == 180.0 && crosses_dateline {
            min_longitude = -180.0;
            crosses_dateline = false;
        }
        let q_min_lat = decode_latitude(encode_latitude_ceil(rectangle.min_lat)?);
        let q_max_lat = decode_latitude(encode_latitude(rectangle.max_lat)?);
        let q_min_lon = decode_longitude(encode_longitude_ceil(min_longitude)?);
        let q_max_lon = decode_longitude(encode_longitude(rectangle.max_lon)?);

        if crosses_dateline {
            // A dateline-crossing box needs two components, one on each side.
            let components: Vec<Box<dyn Component2D>> = vec![
                Box::new(Rectangle2D::new(
                    *MIN_LON_INCL_QUANTIZE,
                    q_max_lon,
                    q_min_lat,
                    q_max_lat,
                )),
                Box::new(Rectangle2D::new(
                    q_min_lon,
                    *MAX_LON_INCL_QUANTIZE,
                    q_min_lat,
                    q_max_lat,
                )),
            ];
            Ok(component_tree::create(components))
        } else {
            Ok(Box::new(Rectangle2D::new(
                q_min_lon, q_max_lon, q_min_lat, q_max_lat,
            )))
        }
    }

    /// Whether the edge `a`-`b` crosses one of this box's four edges.
    fn edges_intersect(&self, a_x: f64, a_y: f64, b_x: f64, b_y: f64) -> bool {
        // Skip the box edges when the edge's own bounding box is disjoint.
        if a_x.max(b_x) < self.min_x
            || a_x.min(b_x) > self.max_x
            || a_y.min(b_y) > self.max_y
            || a_y.max(b_y) < self.min_y
        {
            return false;
        }
        line_crosses_line_with_boundary(
            a_x, a_y, b_x, b_y, self.min_x, self.max_y, self.max_x, self.max_y,
        ) || line_crosses_line_with_boundary(
            a_x, a_y, b_x, b_y, self.max_x, self.max_y, self.max_x, self.min_y,
        ) || line_crosses_line_with_boundary(
            a_x, a_y, b_x, b_y, self.max_x, self.min_y, self.min_x, self.min_y,
        ) || line_crosses_line_with_boundary(
            a_x, a_y, b_x, b_y, self.min_x, self.min_y, self.min_x, self.max_y,
        )
    }
}

impl Component2D for Rectangle2D {
    fn min_x(&self) -> f64 {
        self.min_x
    }

    fn max_x(&self) -> f64 {
        self.max_x
    }

    fn min_y(&self) -> f64 {
        self.min_y
    }

    fn max_y(&self) -> f64 {
        self.max_y
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        contains_point(x, y, self.min_x, self.max_x, self.min_y, self.max_y)
    }

    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return Relation::CellOutsideQuery;
        }
        if within(
            min_x, max_x, min_y, max_y, self.min_x, self.max_x, self.min_y, self.max_y,
        ) {
            return Relation::CellInsideQuery;
        }
        Relation::CellCrossesQuery
    }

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
    ) -> bool {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return false;
        }
        self.contains(a_x, a_y)
            || self.contains(b_x, b_y)
            || self.edges_intersect(a_x, a_y, b_x, b_y)
    }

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
    ) -> bool {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return false;
        }
        self.contains(a_x, a_y)
            || self.contains(b_x, b_y)
            || self.contains(c_x, c_y)
            || point_in_triangle(
                min_x, max_x, min_y, max_y, self.min_x, self.min_y, a_x, a_y, b_x, b_y, c_x, c_y,
            )
            || self.edges_intersect(a_x, a_y, b_x, b_y)
            || self.edges_intersect(b_x, b_y, c_x, c_y)
            || self.edges_intersect(c_x, c_y, a_x, a_y)
    }

    fn contains_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        _a_x: f64,
        _a_y: f64,
        _b_x: f64,
        _b_y: f64,
    ) -> bool {
        within(
            min_x, max_x, min_y, max_y, self.min_x, self.max_x, self.min_y, self.max_y,
        )
    }

    fn contains_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        _a_x: f64,
        _a_y: f64,
        _b_x: f64,
        _b_y: f64,
        _c_x: f64,
        _c_y: f64,
    ) -> bool {
        within(
            min_x, max_x, min_y, max_y, self.min_x, self.max_x, self.min_y, self.max_y,
        )
    }

    fn within_point(&self, x: f64, y: f64) -> WithinRelation {
        if self.contains(x, y) {
            WithinRelation::NotWithin
        } else {
            WithinRelation::Disjoint
        }
    }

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
    ) -> WithinRelation {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return WithinRelation::Disjoint;
        }
        if self.contains(a_x, a_y) || self.contains(b_x, b_y) {
            return WithinRelation::NotWithin;
        }
        if ab && self.edges_intersect(a_x, a_y, b_x, b_y) {
            return WithinRelation::NotWithin;
        }
        WithinRelation::Disjoint
    }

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
    ) -> WithinRelation {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return WithinRelation::Disjoint;
        }
        // The points belong to the shape, so a point inside the box means the
        // shape cannot be within.
        if self.contains(a_x, a_y) || self.contains(b_x, b_y) || self.contains(c_x, c_y) {
            return WithinRelation::NotWithin;
        }
        // An edge crossing an edge that belongs to the shape also means it
        // cannot be within.
        let mut relation = WithinRelation::Disjoint;
        if self.edges_intersect(a_x, a_y, b_x, b_y) {
            if ab {
                return WithinRelation::NotWithin;
            }
            relation = WithinRelation::Candidate;
        }
        if self.edges_intersect(b_x, b_y, c_x, c_y) {
            if bc {
                return WithinRelation::NotWithin;
            }
            relation = WithinRelation::Candidate;
        }
        if self.edges_intersect(c_x, c_y, a_x, a_y) {
            if ca {
                return WithinRelation::NotWithin;
            }
            relation = WithinRelation::Candidate;
        }
        if relation == WithinRelation::Candidate {
            return WithinRelation::Candidate;
        }
        // Finally, the shape may be wholly inside the triangle.
        if point_in_triangle(
            min_x, max_x, min_y, max_y, self.min_x, self.min_y, a_x, a_y, b_x, b_y, c_x, c_y,
        ) {
            return WithinRelation::Candidate;
        }
        relation
    }
}
