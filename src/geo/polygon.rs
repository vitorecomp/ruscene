//! A closed polygon on the Earth's surface or in cartesian space, Lucene's
//! `Polygon` and `XYPolygon`.

use crate::error::{Error, Result};

use super::component_2d::Component2D;
use super::geo_utils::{WindingOrder, check_latitude, check_longitude};
use super::geometry::{Geometry, LatLonGeometry, XYGeometry};
use super::polygon_2d::Polygon2D;
use super::xy_encoding_utils::check_val;

/// A latitude/longitude polygon, Lucene's `Polygon`.
///
/// The shell must be closed — the first and last coordinates are equal — and its
/// vertices must run clockwise, with any holes running counter-clockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Polygon {
    poly_lats: Vec<f64>,
    poly_lons: Vec<f64>,
    holes: Vec<Polygon>,
    /// Minimum latitude of the bounding box.
    pub min_lat: f64,
    /// Maximum latitude of the bounding box.
    pub max_lat: f64,
    /// Minimum longitude of the bounding box.
    pub min_lon: f64,
    /// Maximum longitude of the bounding box.
    pub max_lon: f64,
    winding_order: WindingOrder,
}

impl Polygon {
    /// Builds a polygon, optionally with holes, Lucene's
    /// `Polygon(double[], double[], Polygon...)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the arrays differ in length, hold
    /// fewer than four points, do not close, hold out-of-bounds coordinates, or
    /// when a hole itself has holes.
    pub fn new(poly_lats: Vec<f64>, poly_lons: Vec<f64>, holes: Vec<Polygon>) -> Result<Polygon> {
        if poly_lats.len() != poly_lons.len() {
            return Err(Error::illegal_argument(
                "polyLats and polyLons must be equal length",
            ));
        }
        if poly_lats.len() < 4 {
            return Err(Error::illegal_argument(
                "at least 4 polygon points required",
            ));
        }
        let last = poly_lats.len() - 1;
        if poly_lats[0] != poly_lats[last] {
            return Err(Error::illegal_argument(format!(
                "first and last points of the polygon must be the same (it must close itself): \
                 polyLats[0]={} polyLats[{last}]={}",
                poly_lats[0], poly_lats[last]
            )));
        }
        if poly_lons[0] != poly_lons[last] {
            return Err(Error::illegal_argument(format!(
                "first and last points of the polygon must be the same (it must close itself): \
                 polyLons[0]={} polyLons[{last}]={}",
                poly_lons[0], poly_lons[last]
            )));
        }
        for i in 0..poly_lats.len() {
            check_latitude(poly_lats[i])?;
            check_longitude(poly_lons[i])?;
        }
        for hole in &holes {
            if !hole.holes.is_empty() {
                return Err(Error::illegal_argument(
                    "holes may not contain holes: polygons may not nest.",
                ));
            }
        }

        let (min_lat, max_lat, min_lon, max_lon, winding_order) =
            bounds_and_winding(&poly_lats, &poly_lons)?;

        Ok(Polygon {
            poly_lats,
            poly_lons,
            holes,
            min_lat,
            max_lat,
            min_lon,
            max_lon,
            winding_order,
        })
    }

    /// The number of vertices.
    pub fn num_points(&self) -> usize {
        self.poly_lats.len()
    }

    /// A copy of the latitudes.
    pub fn poly_lats(&self) -> Vec<f64> {
        self.poly_lats.clone()
    }

    /// The latitude at `vertex`.
    pub fn poly_lat(&self, vertex: usize) -> f64 {
        self.poly_lats[vertex]
    }

    /// A copy of the longitudes.
    pub fn poly_lons(&self) -> Vec<f64> {
        self.poly_lons.clone()
    }

    /// The longitude at `vertex`.
    pub fn poly_lon(&self, vertex: usize) -> f64 {
        self.poly_lons[vertex]
    }

    /// The holes, Lucene's `Polygon.getHoles`.
    pub fn holes(&self) -> &[Polygon] {
        &self.holes
    }

    /// The winding order of the shell.
    pub fn winding_order(&self) -> WindingOrder {
        self.winding_order
    }

    /// The number of holes.
    pub fn num_holes(&self) -> usize {
        self.holes.len()
    }
}

impl Geometry for Polygon {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Polygon2D::from_polygon(self)
    }
}

impl LatLonGeometry for Polygon {}

impl std::fmt::Display for Polygon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Polygon")?;
        for i in 0..self.poly_lats.len() {
            write!(f, "[{}, {}] ", self.poly_lats[i], self.poly_lons[i])?;
        }
        if !self.holes.is_empty() {
            write!(f, ", holes={:?}", self.holes)?;
        }
        Ok(())
    }
}

/// The bounding box and winding order of a closed ring, Lucene's `Polygon`
/// constructor body.
fn bounds_and_winding(lats: &[f64], lons: &[f64]) -> Result<(f64, f64, f64, f64, WindingOrder)> {
    let mut min_lat = lats[0];
    let mut max_lat = lats[0];
    let mut min_lon = lons[0];
    let mut max_lon = lons[0];

    let mut winding_sum = 0.0_f64;
    let num_pts = lats.len() - 1;
    let mut j = 0;
    let mut i = 1;
    while i < num_pts {
        min_lat = min_lat.min(lats[i]);
        max_lat = max_lat.max(lats[i]);
        min_lon = min_lon.min(lons[i]);
        max_lon = max_lon.max(lons[i]);
        // The signed area of the ring, taken about the shared closing vertex.
        winding_sum += (lons[j] - lons[num_pts]) * (lats[i] - lats[num_pts])
            - (lats[j] - lats[num_pts]) * (lons[i] - lons[num_pts]);
        j = i;
        i += 1;
    }

    let winding_order = if winding_sum < 0.0 {
        WindingOrder::Ccw
    } else {
        WindingOrder::Cw
    };
    Ok((min_lat, max_lat, min_lon, max_lon, winding_order))
}

/// A cartesian polygon, Lucene's `XYPolygon`.
#[derive(Clone, Debug, PartialEq)]
pub struct XYPolygon {
    x: Vec<f32>,
    y: Vec<f32>,
    holes: Vec<XYPolygon>,
    /// Minimum x of the bounding box.
    pub min_x: f32,
    /// Maximum x of the bounding box.
    pub max_x: f32,
    /// Minimum y of the bounding box.
    pub min_y: f32,
    /// Maximum y of the bounding box.
    pub max_y: f32,
    winding_order: WindingOrder,
}

impl XYPolygon {
    /// Builds a polygon, optionally with holes, Lucene's
    /// `XYPolygon(float[], float[], XYPolygon...)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the arrays differ in length, hold
    /// fewer than four points, do not close, hold non-finite coordinates, or when
    /// a hole itself has holes.
    pub fn new(x: Vec<f32>, y: Vec<f32>, holes: Vec<XYPolygon>) -> Result<XYPolygon> {
        if x.len() != y.len() {
            return Err(Error::illegal_argument("x and y must be equal length"));
        }
        if x.len() < 4 {
            return Err(Error::illegal_argument(
                "at least 4 polygon points required",
            ));
        }
        let last = x.len() - 1;
        if x[0] != x[last] {
            return Err(Error::illegal_argument(format!(
                "first and last points of the polygon must be the same (it must close itself): \
                 x[0]={} x[{last}]={}",
                x[0], x[last]
            )));
        }
        if y[0] != y[last] {
            return Err(Error::illegal_argument(format!(
                "first and last points of the polygon must be the same (it must close itself): \
                 y[0]={} y[{last}]={}",
                y[0], y[last]
            )));
        }
        for hole in &holes {
            if !hole.holes.is_empty() {
                return Err(Error::illegal_argument(
                    "holes may not contain holes: polygons may not nest.",
                ));
            }
        }

        let mut min_x = check_val(x[0])?;
        let mut max_x = x[0];
        let mut min_y = check_val(y[0])?;
        let mut max_y = y[0];

        let mut winding_sum = 0.0_f64;
        let num_pts = x.len() - 1;
        let mut j = 0;
        let mut i = 1;
        while i < num_pts {
            min_x = min_x.min(check_val(x[i])?);
            max_x = max_x.max(x[i]);
            min_y = min_y.min(check_val(y[i])?);
            max_y = max_y.max(y[i]);
            winding_sum += (f64::from(x[j]) - f64::from(x[num_pts]))
                * (f64::from(y[i]) - f64::from(y[num_pts]))
                - (f64::from(y[j]) - f64::from(y[num_pts]))
                    * (f64::from(x[i]) - f64::from(x[num_pts]));
            j = i;
            i += 1;
        }

        let winding_order = if winding_sum < 0.0 {
            WindingOrder::Ccw
        } else {
            WindingOrder::Cw
        };

        Ok(XYPolygon {
            x,
            y,
            holes,
            min_x,
            max_x,
            min_y,
            max_y,
            winding_order,
        })
    }

    /// The number of vertices.
    pub fn num_points(&self) -> usize {
        self.x.len()
    }

    /// A copy of the x coordinates.
    pub fn poly_x(&self) -> Vec<f32> {
        self.x.clone()
    }

    /// The x coordinate at `vertex`.
    pub fn poly_x_at(&self, vertex: usize) -> f32 {
        self.x[vertex]
    }

    /// A copy of the y coordinates.
    pub fn poly_y(&self) -> Vec<f32> {
        self.y.clone()
    }

    /// The y coordinate at `vertex`.
    pub fn poly_y_at(&self, vertex: usize) -> f32 {
        self.y[vertex]
    }

    /// The holes, Lucene's `XYPolygon.getHoles`.
    pub fn holes(&self) -> &[XYPolygon] {
        &self.holes
    }

    /// The winding order of the shell.
    pub fn winding_order(&self) -> WindingOrder {
        self.winding_order
    }

    /// The number of holes.
    pub fn num_holes(&self) -> usize {
        self.holes.len()
    }
}

impl Geometry for XYPolygon {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Polygon2D::from_xy_polygon(self)
    }
}

impl XYGeometry for XYPolygon {}

impl std::fmt::Display for XYPolygon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "XYPolygon")?;
        for i in 0..self.x.len() {
            write!(f, "[{}, {}] ", self.x[i], self.y[i])?;
        }
        if !self.holes.is_empty() {
            write!(f, ", holes={:?}", self.holes)?;
        }
        Ok(())
    }
}
