//! A circle on the Earth's surface or in cartesian space, Lucene's `Circle` and
//! `XYCircle`.

use crate::error::{Error, Result};

use super::circle_2d::Circle2D;
use super::component_2d::Component2D;
use super::geo_utils::{check_latitude, check_longitude};
use super::geometry::{Geometry, LatLonGeometry, XYGeometry};
use super::xy_encoding_utils::check_val;

/// A circle on the Earth's surface, Lucene's `Circle`.
///
/// The circle is a centre point plus a radius in metres, approximated on the
/// spherical Earth model. Dateline crossings are handled automatically.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    lat: f64,
    lon: f64,
    radius_meters: f64,
}

impl Circle {
    /// Builds a circle from a centre and a radius in metres, Lucene's
    /// `Circle(double, double, double)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the centre is out of bounds or the
    /// radius is negative or not finite.
    pub fn new(lat: f64, lon: f64, radius_meters: f64) -> Result<Circle> {
        check_latitude(lat)?;
        check_longitude(lon)?;
        if !radius_meters.is_finite() || radius_meters < 0.0 {
            return Err(Error::illegal_argument(format!(
                "radiusMeters: '{radius_meters}' is invalid"
            )));
        }
        Ok(Circle {
            lat,
            lon,
            radius_meters,
        })
    }

    /// The centre's latitude.
    pub fn lat(&self) -> f64 {
        self.lat
    }

    /// The centre's longitude.
    pub fn lon(&self) -> f64 {
        self.lon
    }

    /// The radius in metres.
    pub fn radius(&self) -> f64 {
        self.radius_meters
    }
}

impl Geometry for Circle {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Ok(Box::new(Circle2D::from_circle(self)?))
    }
}

impl LatLonGeometry for Circle {}

impl std::fmt::Display for Circle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Circle([{},{}] radius = {} meters)",
            self.lat, self.lon, self.radius_meters
        )
    }
}

/// A circle in cartesian space, Lucene's `XYCircle`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XYCircle {
    x: f32,
    y: f32,
    radius: f32,
}

impl XYCircle {
    /// Builds a circle from a centre and a radius, Lucene's
    /// `XYCircle(float, float, float)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the radius is not positive or not
    /// finite, or when a centre coordinate is not finite.
    pub fn new(x: f32, y: f32, radius: f32) -> Result<XYCircle> {
        if radius <= 0.0 {
            return Err(Error::illegal_argument(format!(
                "radius must be bigger than 0, got {radius}"
            )));
        }
        if !radius.is_finite() {
            return Err(Error::illegal_argument(format!(
                "radius must be finite, got {radius}"
            )));
        }
        Ok(XYCircle {
            x: check_val(x)?,
            y: check_val(y)?,
            radius,
        })
    }

    /// The centre's x.
    pub fn x(&self) -> f32 {
        self.x
    }

    /// The centre's y.
    pub fn y(&self) -> f32 {
        self.y
    }

    /// The radius.
    pub fn radius(&self) -> f32 {
        self.radius
    }
}

impl Geometry for XYCircle {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Ok(Box::new(Circle2D::from_xy_circle(self)?))
    }
}

impl XYGeometry for XYCircle {}

impl std::fmt::Display for XYCircle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "XYCircle([{},{}] radius = {})",
            self.x, self.y, self.radius
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_is_validated() {
        assert!(Circle::new(0.0, 0.0, 1000.0).is_ok());
        assert!(Circle::new(91.0, 0.0, 1000.0).is_err());
        assert!(Circle::new(0.0, 0.0, -1.0).is_err());
        assert!(Circle::new(0.0, 0.0, f64::NAN).is_err());

        assert!(XYCircle::new(0.0, 0.0, 1.0).is_ok());
        assert!(XYCircle::new(0.0, 0.0, 0.0).is_err());
        assert!(XYCircle::new(f32::NAN, 0.0, 1.0).is_err());
    }

    #[test]
    fn a_circle_contains_its_centre() {
        let circle = Circle::new(0.0, 0.0, 10_000.0).unwrap();
        let component = circle.to_component_2d().unwrap();
        assert!(component.contains(0.0, 0.0));
        assert!(!component.contains(10.0, 10.0));

        let circle = XYCircle::new(0.0, 0.0, 1.0).unwrap();
        let component = circle.to_component_2d().unwrap();
        assert!(component.contains(0.5, 0.5));
        assert!(!component.contains(2.0, 0.0));
    }
}
