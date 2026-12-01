//! A polyline on the Earth's surface or in cartesian space, Lucene's `Line` and
//! `XYLine`.

use crate::error::{Error, Result};

use super::component_2d::Component2D;
use super::geo_utils::{check_latitude, check_longitude};
use super::geometry::{Geometry, LatLonGeometry, XYGeometry};
use super::line_2d::Line2D;
use super::xy_encoding_utils::check_val;

/// A latitude/longitude polyline, Lucene's `Line`.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    lats: Vec<f64>,
    lons: Vec<f64>,
    /// Minimum latitude of the bounding box.
    pub min_lat: f64,
    /// Maximum latitude of the bounding box.
    pub max_lat: f64,
    /// Minimum longitude of the bounding box.
    pub min_lon: f64,
    /// Maximum longitude of the bounding box.
    pub max_lon: f64,
}

impl Line {
    /// Builds a polyline from parallel latitude and longitude arrays, Lucene's
    /// `Line(double[], double[])`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the arrays differ in length, hold
    /// fewer than two points, or contain out-of-bounds coordinates.
    pub fn new(lats: Vec<f64>, lons: Vec<f64>) -> Result<Line> {
        if lats.len() != lons.len() {
            return Err(Error::illegal_argument(
                "lats and lons must be equal length",
            ));
        }
        if lats.len() < 2 {
            return Err(Error::illegal_argument("at least 2 line points required"));
        }

        let (mut min_lat, mut max_lat) = (lats[0], lats[0]);
        let (mut min_lon, mut max_lon) = (lons[0], lons[0]);
        for i in 0..lats.len() {
            check_latitude(lats[i])?;
            check_longitude(lons[i])?;
            min_lat = min_lat.min(lats[i]);
            min_lon = min_lon.min(lons[i]);
            max_lat = max_lat.max(lats[i]);
            max_lon = max_lon.max(lons[i]);
        }

        Ok(Line {
            lats,
            lons,
            min_lat,
            max_lat,
            min_lon,
            max_lon,
        })
    }

    /// The number of vertices.
    pub fn num_points(&self) -> usize {
        self.lats.len()
    }

    /// The latitude at `vertex`.
    pub fn lat(&self, vertex: usize) -> f64 {
        self.lats[vertex]
    }

    /// The longitude at `vertex`.
    pub fn lon(&self, vertex: usize) -> f64 {
        self.lons[vertex]
    }

    /// A copy of the latitudes.
    pub fn lats(&self) -> Vec<f64> {
        self.lats.clone()
    }

    /// A copy of the longitudes.
    pub fn lons(&self) -> Vec<f64> {
        self.lons.clone()
    }
}

impl Geometry for Line {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Ok(Box::new(Line2D::from_line(self)))
    }
}

impl LatLonGeometry for Line {}

impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Line(")?;
        for i in 0..self.lats.len() {
            write!(f, "[{}, {}]", self.lons[i], self.lats[i])?;
        }
        write!(f, ")")
    }
}

/// A cartesian polyline, Lucene's `XYLine`.
#[derive(Clone, Debug, PartialEq)]
pub struct XYLine {
    x: Vec<f32>,
    y: Vec<f32>,
    /// Minimum x of the bounding box.
    pub min_x: f32,
    /// Maximum x of the bounding box.
    pub max_x: f32,
    /// Minimum y of the bounding box.
    pub min_y: f32,
    /// Maximum y of the bounding box.
    pub max_y: f32,
}

impl XYLine {
    /// Builds a polyline from parallel x and y arrays, Lucene's
    /// `XYLine(float[], float[])`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the arrays differ in length, hold
    /// fewer than two points, or contain non-finite coordinates.
    pub fn new(x: Vec<f32>, y: Vec<f32>) -> Result<XYLine> {
        if x.len() != y.len() {
            return Err(Error::illegal_argument("x and y must be equal length"));
        }
        if x.len() < 2 {
            return Err(Error::illegal_argument("at least 2 line points required"));
        }

        let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
        let (mut max_x, mut max_y) = (-f32::MAX, -f32::MAX);
        for i in 0..x.len() {
            min_x = min_x.min(check_val(x[i])?);
            min_y = min_y.min(check_val(y[i])?);
            max_x = max_x.max(x[i]);
            max_y = max_y.max(y[i]);
        }

        Ok(XYLine {
            x,
            y,
            min_x,
            max_x,
            min_y,
            max_y,
        })
    }

    /// The number of vertices.
    pub fn num_points(&self) -> usize {
        self.x.len()
    }

    /// The x coordinate at `vertex`.
    pub fn x(&self, vertex: usize) -> f32 {
        self.x[vertex]
    }

    /// The y coordinate at `vertex`.
    pub fn y(&self, vertex: usize) -> f32 {
        self.y[vertex]
    }

    /// A copy of the x coordinates.
    pub fn xs(&self) -> Vec<f32> {
        self.x.clone()
    }

    /// A copy of the y coordinates.
    pub fn ys(&self) -> Vec<f32> {
        self.y.clone()
    }
}

impl Geometry for XYLine {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Ok(Box::new(Line2D::from_xy_line(self)))
    }
}

impl XYGeometry for XYLine {}

impl std::fmt::Display for XYLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "XYLine(")?;
        for i in 0..self.x.len() {
            write!(f, "[{}, {}]", self.x[i], self.y[i])?;
        }
        write!(f, ")")
    }
}
