//! A point as a geometry component, Lucene's `Point2D`.

#![allow(clippy::too_many_arguments)]

use crate::error::Result;
use crate::index::Relation;

use super::component_2d::{Component2D, WithinRelation, contains_point, point_in_triangle};
use super::geo_encoding_utils::{
    decode_latitude, decode_longitude, encode_latitude_ceil, encode_longitude_ceil,
};
use super::geo_utils::{MAX_LAT_INCL, MAX_LON_INCL, orient};
use super::point::{Point, XYPoint};

/// A point as a [`Component2D`], Lucene's `Point2D`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point2D {
    x: f64,
    y: f64,
}

impl Point2D {
    /// Builds a component from a lat/lon point, Lucene's `Point2D.create(Point)`.
    ///
    /// The point is moved to the upper corner of its quantization cell, so that
    /// the component covers every coordinate that rounds to it.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when the coordinate cannot be
    /// quantized; a point built through [`Point::new`] never triggers this.
    pub fn from_point(point: Point) -> Result<Point2D> {
        let lat = point.lat();
        let lon = point.lon();
        let q_lat = if lat == MAX_LAT_INCL {
            lat
        } else {
            decode_latitude(encode_latitude_ceil(lat)?)
        };
        let q_lon = if lon == MAX_LON_INCL {
            lon
        } else {
            decode_longitude(encode_longitude_ceil(lon)?)
        };
        Ok(Point2D { x: q_lon, y: q_lat })
    }

    /// Builds a component from a cartesian point, Lucene's
    /// `Point2D.create(XYPoint)`.
    pub fn from_xy_point(point: XYPoint) -> Point2D {
        Point2D {
            x: f64::from(point.x()),
            y: f64::from(point.y()),
        }
    }
}

impl Component2D for Point2D {
    fn min_x(&self) -> f64 {
        self.x
    }

    fn max_x(&self) -> f64 {
        self.x
    }

    fn min_y(&self) -> f64 {
        self.y
    }

    fn max_y(&self) -> f64 {
        self.y
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        x == self.x && y == self.y
    }

    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation {
        if contains_point(self.x, self.y, min_x, max_x, min_y, max_y) {
            return Relation::CellCrossesQuery;
        }
        Relation::CellOutsideQuery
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
        contains_point(self.x, self.y, min_x, max_x, min_y, max_y)
            && orient(a_x, a_y, b_x, b_y, self.x, self.y) == 0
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
        point_in_triangle(
            min_x, max_x, min_y, max_y, self.x, self.y, a_x, a_y, b_x, b_y, c_x, c_y,
        )
    }

    fn contains_line(
        &self,
        _min_x: f64,
        _max_x: f64,
        _min_y: f64,
        _max_y: f64,
        _a_x: f64,
        _a_y: f64,
        _b_x: f64,
        _b_y: f64,
    ) -> bool {
        false
    }

    fn contains_triangle(
        &self,
        _min_x: f64,
        _max_x: f64,
        _min_y: f64,
        _max_y: f64,
        _a_x: f64,
        _a_y: f64,
        _b_x: f64,
        _b_y: f64,
        _c_x: f64,
        _c_y: f64,
    ) -> bool {
        false
    }

    fn within_point(&self, x: f64, y: f64) -> WithinRelation {
        if self.contains(x, y) {
            WithinRelation::Candidate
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
        _ab: bool,
        b_x: f64,
        b_y: f64,
    ) -> WithinRelation {
        if self.intersects_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y) {
            WithinRelation::Candidate
        } else {
            WithinRelation::Disjoint
        }
    }

    fn within_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        _ab: bool,
        b_x: f64,
        b_y: f64,
        _bc: bool,
        c_x: f64,
        c_y: f64,
        _ca: bool,
    ) -> WithinRelation {
        if point_in_triangle(
            min_x, max_x, min_y, max_y, self.x, self.y, a_x, a_y, b_x, b_y, c_x, c_y,
        ) {
            WithinRelation::Candidate
        } else {
            WithinRelation::Disjoint
        }
    }
}
