//! A point on the Earth's surface or in cartesian space, Lucene's `Point` and
//! `XYPoint`.

use crate::error::Result;

use super::component_2d::Component2D;
use super::geo_utils::{check_latitude, check_longitude};
use super::geometry::{Geometry, LatLonGeometry, XYGeometry};
use super::point_2d::Point2D;
use super::xy_encoding_utils::check_val;

/// A latitude/longitude point, Lucene's `Point`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Latitude in decimal degrees, `-90..=90`.
    lat: f64,
    /// Longitude in decimal degrees, `-180..=180`.
    lon: f64,
}

impl Point {
    /// Builds a point, validating the coordinates, Lucene's
    /// `Point(double, double)`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when a coordinate is out
    /// of bounds.
    pub fn new(lat: f64, lon: f64) -> Result<Point> {
        check_latitude(lat)?;
        check_longitude(lon)?;
        Ok(Point { lat, lon })
    }

    /// The latitude.
    pub fn lat(&self) -> f64 {
        self.lat
    }

    /// The longitude.
    pub fn lon(&self) -> f64 {
        self.lon
    }
}

impl Geometry for Point {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Ok(Box::new(Point2D::from_point(*self)?))
    }
}

impl LatLonGeometry for Point {}

impl std::fmt::Display for Point {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Point({},{})", self.lon, self.lat)
    }
}

/// A cartesian point, Lucene's `XYPoint`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XYPoint {
    /// X coordinate.
    x: f32,
    /// Y coordinate.
    y: f32,
}

impl XYPoint {
    /// Builds a point from finite coordinates, Lucene's `XYPoint(float, float)`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when a coordinate is not
    /// finite.
    pub fn new(x: f32, y: f32) -> Result<XYPoint> {
        Ok(XYPoint {
            x: check_val(x)?,
            y: check_val(y)?,
        })
    }

    /// The x coordinate.
    pub fn x(&self) -> f32 {
        self.x
    }

    /// The y coordinate.
    pub fn y(&self) -> f32 {
        self.y
    }
}

impl Geometry for XYPoint {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Ok(Box::new(Point2D::from_xy_point(*self)))
    }
}

impl XYGeometry for XYPoint {}

impl std::fmt::Display for XYPoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "XYPoint({},{})", self.x, self.y)
    }
}
