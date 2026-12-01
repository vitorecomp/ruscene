//! A rectangular bounding box on the Earth's surface, Lucene's `Rectangle`.
//!
//! A rectangle is defined by its minimum and maximum latitude and longitude. It
//! may cross the dateline, in which case `min_lon > max_lon`.

use std::f64::consts::PI;

use crate::error::Result;
use crate::util::sloppy_math::{asin, cos, sin, to_degrees, to_radians};

use super::component_2d::Component2D;
use super::geo_utils::{
    EARTH_MEAN_RADIUS_METERS, MAX_LAT_INCL, MAX_LAT_RADIANS, MAX_LON_RADIANS, MIN_LAT_INCL,
    MIN_LAT_RADIANS, MIN_LON_RADIANS, check_latitude, check_longitude,
};
use super::geometry::{Geometry, LatLonGeometry};
use super::rectangle_2d::Rectangle2D;

/// A rectangular bounding box on Earth's surface, Lucene's `Rectangle`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rectangle {
    /// Minimum latitude in degrees, `-90..=90`.
    pub min_lat: f64,
    /// Maximum latitude in degrees, `-90..=90`.
    pub max_lat: f64,
    /// Minimum longitude in degrees, `-180..=180`. Greater than `max_lon` when
    /// the rectangle crosses the dateline.
    pub min_lon: f64,
    /// Maximum longitude in degrees, `-180..=180`.
    pub max_lon: f64,
}

impl Rectangle {
    /// The maximum error of [`axis_lat`](Rectangle::axis_lat), Lucene's
    /// `Rectangle.AXISLAT_ERROR`.
    ///
    /// Logic that uses `axis_lat` must be prepared to handle this much error.
    pub const AXISLAT_ERROR: f64 = (0.1 / EARTH_MEAN_RADIUS_METERS) * 180.0 / PI;

    /// Builds a bounding box, validating the coordinates, Lucene's
    /// `Rectangle(double, double, double, double)`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when any coordinate is out of bounds.
    pub fn new(min_lat: f64, max_lat: f64, min_lon: f64, max_lon: f64) -> Result<Rectangle> {
        check_latitude(min_lat)?;
        check_latitude(max_lat)?;
        check_longitude(min_lon)?;
        check_longitude(max_lon)?;
        Ok(Rectangle {
            min_lat,
            max_lat,
            min_lon,
            max_lon,
        })
    }

    /// Whether this bounding box crosses the dateline.
    pub fn crosses_dateline(&self) -> bool {
        self.max_lon < self.min_lon
    }

    /// Whether the point `lat`/`lon` is inside the rectangle defined by the
    /// four coordinates, Lucene's `Rectangle.containsPoint`.
    pub fn contains_point(
        lat: f64,
        lon: f64,
        min_lat: f64,
        max_lat: f64,
        min_lon: f64,
        max_lon: f64,
    ) -> bool {
        lat >= min_lat && lat <= max_lat && lon >= min_lon && lon <= max_lon
    }

    /// The bounding box around a circle, using WGS-84 parameters, Lucene's
    /// `Rectangle.fromPointDistance`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when the centre is out of bounds.
    pub fn from_point_distance(
        center_lat: f64,
        center_lon: f64,
        radius_meters: f64,
    ) -> Result<Rectangle> {
        check_latitude(center_lat)?;
        check_longitude(center_lon)?;
        let rad_lat = to_radians(center_lat);
        let rad_lon = to_radians(center_lon);
        // The 7cm nudge is Lucene's LUCENE-7143 allowance.
        let rad_distance = (radius_meters + 7e-2) / EARTH_MEAN_RADIUS_METERS;
        let min_lat = rad_lat - rad_distance;
        let max_lat = rad_lat + rad_distance;
        let (min_lat, max_lat, min_lon, max_lon) =
            if min_lat > MIN_LAT_RADIANS && max_lat < MAX_LAT_RADIANS {
                let delta_lon = asin(sin(rad_distance) / cos(rad_lat));
                let mut min_lon = rad_lon - delta_lon;
                if min_lon < MIN_LON_RADIANS {
                    min_lon += 2.0 * PI;
                }
                let mut max_lon = rad_lon + delta_lon;
                if max_lon > MAX_LON_RADIANS {
                    max_lon -= 2.0 * PI;
                }
                (min_lat, max_lat, min_lon, max_lon)
            } else {
                // A pole is within the distance.
                (
                    min_lat.max(MIN_LAT_RADIANS),
                    max_lat.min(MAX_LAT_RADIANS),
                    MIN_LON_RADIANS,
                    MAX_LON_RADIANS,
                )
            };

        Rectangle::new(
            to_degrees(min_lat),
            to_degrees(max_lat),
            to_degrees(min_lon),
            to_degrees(max_lon),
        )
    }

    /// The latitude at which a circle intersects its bounding box's meridians,
    /// Lucene's `Rectangle.axisLat`.
    ///
    /// The result is within [`AXISLAT_ERROR`](Rectangle::AXISLAT_ERROR) of the
    /// true value.
    pub fn axis_lat(center_lat: f64, radius_meters: f64) -> f64 {
        // A spherical triangle: the circle's radius `r` in radians, the centre's
        // latitude `l1`, and the intersection latitude `l2`, with a right angle
        // at the intersection. From the law of cosines, `cos(l1) = cos(r) *
        // cos(l2)`, so `l2 = acos(cos(l1) / cos(r))`.
        let pio2 = PI / 2.0;
        let mut l1 = to_radians(center_lat);
        let r = (radius_meters + 7e-2) / EARTH_MEAN_RADIUS_METERS;

        // Within `r` of a pole, the latitude is the pole itself.
        if l1.abs() + r >= MAX_LAT_RADIANS {
            return if center_lat >= 0.0 {
                MAX_LAT_INCL
            } else {
                MIN_LAT_INCL
            };
        }

        // Measure `l1` from the nearest pole so it lands in `(0, pi/2]`.
        l1 = if center_lat >= 0.0 {
            pio2 - l1
        } else {
            l1 + pio2
        };

        let l2 = (l1.cos() / r.cos()).acos();

        // Convert back to a latitude in `-pi/2..pi/2`.
        let l2 = if center_lat >= 0.0 {
            pio2 - l2
        } else {
            l2 - pio2
        };

        to_degrees(l2)
    }
}

impl Geometry for Rectangle {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Rectangle2D::from_rectangle(*self)
    }
}

impl LatLonGeometry for Rectangle {}

impl std::fmt::Display for Rectangle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Rectangle(lat={} TO {} lon={} TO {}",
            self.min_lat, self.max_lat, self.min_lon, self.max_lon
        )?;
        if self.crosses_dateline() {
            write!(f, " [crosses dateline!]")?;
        }
        write!(f, ")")
    }
}

#[cfg(test)]
mod tests {
    use super::super::geo_utils::{MAX_LON_INCL, MIN_LON_INCL};
    use super::*;

    #[test]
    fn coordinates_are_validated() {
        assert!(Rectangle::new(0.0, 1.0, 0.0, 1.0).is_ok());
        assert!(Rectangle::new(-91.0, 1.0, 0.0, 1.0).is_err());
        assert!(Rectangle::new(0.0, 1.0, 0.0, 181.0).is_err());
    }

    #[test]
    fn a_dateline_rectangle_is_recognised() {
        let box_ = Rectangle::new(0.0, 10.0, 170.0, -170.0).unwrap();
        assert!(box_.crosses_dateline());
        assert!(
            !Rectangle::new(0.0, 10.0, 170.0, 175.0)
                .unwrap()
                .crosses_dateline()
        );
    }

    #[test]
    fn a_point_is_inside_when_within_the_bounds() {
        assert!(Rectangle::contains_point(5.0, 5.0, 0.0, 10.0, 0.0, 10.0));
        assert!(!Rectangle::contains_point(11.0, 5.0, 0.0, 10.0, 0.0, 10.0));
    }

    #[test]
    fn a_circle_becomes_a_bounding_box() {
        // One degree of latitude is about 111km, so a ~111km circle around the
        // origin should span roughly a degree either way.
        let box_ = Rectangle::from_point_distance(0.0, 0.0, 111_000.0).unwrap();
        assert!((box_.min_lat + 1.0).abs() < 0.1, "{}", box_.min_lat);
        assert!((box_.max_lat - 1.0).abs() < 0.1, "{}", box_.max_lat);
        assert!(box_.min_lon < 0.0 && box_.max_lon > 0.0);
    }

    #[test]
    fn a_circle_confined_to_a_pole_spans_every_longitude() {
        let box_ = Rectangle::from_point_distance(89.0, 0.0, 500_000.0).unwrap();
        assert_eq!(box_.min_lon, MIN_LON_INCL);
        assert_eq!(box_.max_lon, MAX_LON_INCL);
    }

    #[test]
    fn the_axis_latitude_is_where_the_circle_crosses_its_meridians() {
        // At the equator the bounding-box meridians are crossed on the equator
        // itself, because that is where the circle is widest.
        assert!(Rectangle::axis_lat(0.0, 111_000.0).abs() < 1e-6);
        // Away from the equator the crossing is close to the centre.
        let lat = Rectangle::axis_lat(40.0, 111_000.0);
        assert!((lat - 40.0).abs() < 0.1, "{lat}");
        // Near a pole the latitude is the pole.
        assert_eq!(Rectangle::axis_lat(89.9, 2_000_000.0), MAX_LAT_INCL);
        assert_eq!(Rectangle::axis_lat(-89.9, 2_000_000.0), MIN_LAT_INCL);
    }

    #[test]
    fn display_notes_a_dateline_crossing() {
        let box_ = Rectangle::new(0.0, 10.0, 170.0, -170.0).unwrap();
        assert!(box_.to_string().contains("crosses dateline!"));
    }
}
