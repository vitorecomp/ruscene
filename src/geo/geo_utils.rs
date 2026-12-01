//! Utility methods for geo-spatial calculations and coordinate validation,
//! Lucene's `GeoUtils`.
//!
//! Everything here works on a spherical Earth of
//! [`EARTH_MEAN_RADIUS_METERS`]; the distances come from
//! [`crate::util::sloppy_math`].

use std::f64::consts::PI;

use crate::error::{Error, Result};
use crate::index::Relation;
use crate::util::sloppy_math::{haversin_meters_from_sort_key, haversin_sort_key};

/// Minimum longitude value.
pub const MIN_LON_INCL: f64 = -180.0;
/// Maximum longitude value.
pub const MAX_LON_INCL: f64 = 180.0;
/// Minimum latitude value.
pub const MIN_LAT_INCL: f64 = -90.0;
/// Maximum latitude value.
pub const MAX_LAT_INCL: f64 = 90.0;

/// The minimum longitude in radians.
pub const MIN_LON_RADIANS: f64 = degrees_to_radians(MIN_LON_INCL);
/// The minimum latitude in radians.
pub const MIN_LAT_RADIANS: f64 = degrees_to_radians(MIN_LAT_INCL);
/// The maximum longitude in radians.
pub const MAX_LON_RADIANS: f64 = degrees_to_radians(MAX_LON_INCL);
/// The maximum latitude in radians.
pub const MAX_LAT_RADIANS: f64 = degrees_to_radians(MAX_LAT_INCL);

/// The mean Earth radius in meters (WGS84).
pub const EARTH_MEAN_RADIUS_METERS: f64 = 6_371_008.771_4;

/// Converts degrees to radians at compile time, Java's `Math.toRadians`.
const fn degrees_to_radians(degrees: f64) -> f64 {
    degrees / 180.0 * PI
}

/// Validates that `latitude` is within the standard `+/-90` bounds, Lucene's
/// `GeoUtils.checkLatitude`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] for `NaN` and for values outside the
/// bounds.
pub fn check_latitude(latitude: f64) -> Result<()> {
    if latitude.is_nan() || !(MIN_LAT_INCL..=MAX_LAT_INCL).contains(&latitude) {
        return Err(Error::illegal_argument(format!(
            "invalid latitude {latitude}; must be between {MIN_LAT_INCL} and {MAX_LAT_INCL}"
        )));
    }
    Ok(())
}

/// Validates that `longitude` is within the standard `+/-180` bounds, Lucene's
/// `GeoUtils.checkLongitude`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] for `NaN` and for values outside the
/// bounds.
pub fn check_longitude(longitude: f64) -> Result<()> {
    if longitude.is_nan() || !(MIN_LON_INCL..=MAX_LON_INCL).contains(&longitude) {
        return Err(Error::illegal_argument(format!(
            "invalid longitude {longitude}; must be between {MIN_LON_INCL} and {MAX_LON_INCL}"
        )));
    }
    Ok(())
}

/// Returns the exact sort key needed to match `radius`, Lucene's
/// `GeoUtils.distanceQuerySortKey`.
///
/// Any sort key less than or equal to the result is a query match. The radius
/// is searched for by binary-searching the non-negative `f64` bit space, so the
/// returned key may be very slightly larger than the requested radius — a user
/// can supply a radius the haversine formula never produces exactly.
pub fn distance_query_sort_key(radius: f64) -> f64 {
    let infinite = haversin_meters_from_sort_key(f64::MAX);
    if radius >= infinite {
        return infinite;
    }

    let mut lo: i64 = 0;
    let mut hi: i64 = f64::MAX.to_bits() as i64;
    while lo <= hi {
        let mid = ((lo as u64).wrapping_add(hi as u64) >> 1) as i64;
        let sort_key = f64::from_bits(mid as u64);
        let mid_radius = haversin_meters_from_sort_key(sort_key);
        if mid_radius == radius {
            return sort_key;
        } else if mid_radius > radius {
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }

    f64::from_bits(lo as u64)
}

/// Computes the relation between `min_lat..max_lat x min_lon..max_lon` and a
/// distance query, Lucene's `GeoUtils.relate`.
///
/// Only boxes that do not cross the dateline are accepted.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `min_lon > max_lon`.
#[allow(clippy::too_many_arguments)]
pub fn relate(
    min_lat: f64,
    max_lat: f64,
    min_lon: f64,
    max_lon: f64,
    lat: f64,
    lon: f64,
    distance_sort_key: f64,
    axis_lat: f64,
) -> Result<Relation> {
    if min_lon > max_lon {
        return Err(Error::illegal_argument("Box crosses the dateline"));
    }

    if (lon < min_lon || lon > max_lon)
        && (axis_lat + crate::geo::Rectangle::AXISLAT_ERROR < min_lat
            || axis_lat - crate::geo::Rectangle::AXISLAT_ERROR > max_lat)
    {
        // The circle is not fully inside and not crossing the axis.
        if haversin_sort_key(lat, lon, min_lat, min_lon) > distance_sort_key
            && haversin_sort_key(lat, lon, min_lat, max_lon) > distance_sort_key
            && haversin_sort_key(lat, lon, max_lat, min_lon) > distance_sort_key
            && haversin_sort_key(lat, lon, max_lat, max_lon) > distance_sort_key
        {
            return Ok(Relation::CellOutsideQuery);
        }
    }

    if within90_lon_degrees(lon, min_lon, max_lon)
        && haversin_sort_key(lat, lon, min_lat, min_lon) <= distance_sort_key
        && haversin_sort_key(lat, lon, min_lat, max_lon) <= distance_sort_key
        && haversin_sort_key(lat, lon, max_lat, min_lon) <= distance_sort_key
        && haversin_sort_key(lat, lon, max_lat, max_lon) <= distance_sort_key
    {
        // Fully enclosed: every point in this subtree matches.
        return Ok(Relation::CellInsideQuery);
    }

    Ok(Relation::CellCrossesQuery)
}

/// Whether every point of `min_lon..max_lon` is within 90 degrees of `lon`,
/// Lucene's `GeoUtils.within90LonDegrees`.
fn within90_lon_degrees(lon: f64, min_lon: f64, max_lon: f64) -> bool {
    let lon = if max_lon <= lon - 180.0 {
        lon - 360.0
    } else if min_lon >= lon + 180.0 {
        lon + 360.0
    } else {
        lon
    };
    max_lon - lon < 90.0 && lon - min_lon < 90.0
}

/// Returns a positive value when `a`, `b`, `c` run counter-clockwise, a
/// negative one when clockwise and zero when collinear, Lucene's
/// `GeoUtils.orient`.
///
/// This has none of the floating-point tricks that would make it exact.
pub fn orient(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> i32 {
    let v1 = (bx - ax) * (cy - ay);
    let v2 = (cx - ax) * (by - ay);
    if v1 > v2 {
        1
    } else if v1 < v2 {
        -1
    } else {
        0
    }
}

/// Whether the line segments `a1-b1` and `a2-b2` cross, Lucene's
/// `GeoUtils.lineCrossesLine`.
///
/// Segments that merely terminate on each other do not count; see
/// [`line_crosses_line_with_boundary`].
#[allow(clippy::too_many_arguments)]
pub fn line_crosses_line(
    a1x: f64,
    a1y: f64,
    b1x: f64,
    b1y: f64,
    a2x: f64,
    a2y: f64,
    b2x: f64,
    b2y: f64,
) -> bool {
    orient(a2x, a2y, b2x, b2y, a1x, a1y) * orient(a2x, a2y, b2x, b2y, b1x, b1y) < 0
        && orient(a1x, a1y, b1x, b1y, a2x, a2y) * orient(a1x, a1y, b1x, b1y, b2x, b2y) < 0
}

/// Whether the line segments `a1-b1` and `a2-b2` overlap, Lucene's
/// `GeoUtils.lineOverlapLine`.
#[allow(clippy::too_many_arguments)]
pub fn line_overlap_line(
    a1x: f64,
    a1y: f64,
    b1x: f64,
    b1y: f64,
    a2x: f64,
    a2y: f64,
    b2x: f64,
    b2y: f64,
) -> bool {
    orient(a2x, a2y, b2x, b2y, a1x, a1y) == 0
        && orient(a2x, a2y, b2x, b2y, b1x, b1y) == 0
        && orient(a1x, a1y, b1x, b1y, a2x, a2y) == 0
        && orient(a1x, a1y, b1x, b1y, b2x, b2y) == 0
}

/// Whether the line segments `a1-b1` and `a2-b2` cross, counting segments that
/// terminate on each other, Lucene's `GeoUtils.lineCrossesLineWithBoundary`.
///
/// A plus sign and a capital `T` both count as crossing.
#[allow(clippy::too_many_arguments)]
pub fn line_crosses_line_with_boundary(
    a1x: f64,
    a1y: f64,
    b1x: f64,
    b1y: f64,
    a2x: f64,
    a2y: f64,
    b2x: f64,
    b2y: f64,
) -> bool {
    orient(a2x, a2y, b2x, b2y, a1x, a1y) * orient(a2x, a2y, b2x, b2y, b1x, b1y) <= 0
        && orient(a1x, a1y, b1x, b1y, a2x, a2y) * orient(a1x, a1y, b1x, b1y, b2x, b2y) <= 0
}

/// The orientation of three points, Lucene's `GeoUtils.WindingOrder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindingOrder {
    /// Clockwise.
    Cw = -1,
    /// Collinear.
    Colinear = 0,
    /// Counter-clockwise.
    Ccw = 1,
}

impl WindingOrder {
    /// The sign of the orientation: `-1`, `0` or `1`.
    pub const fn sign(self) -> i32 {
        self as i32
    }

    /// The winding order for a sign produced by [`orient`], or `None` when the
    /// sign is not `-1`, `0` or `1`.
    pub const fn from_sign(sign: i32) -> Option<WindingOrder> {
        match sign {
            -1 => Some(WindingOrder::Cw),
            0 => Some(WindingOrder::Colinear),
            1 => Some(WindingOrder::Ccw),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_are_bounds_checked() {
        assert!(check_latitude(0.0).is_ok());
        assert!(check_latitude(90.0).is_ok());
        assert!(check_latitude(90.1).is_err());
        assert!(check_latitude(f64::NAN).is_err());
        assert!(check_longitude(-180.0).is_ok());
        assert!(check_longitude(180.1).is_err());
        assert!(check_longitude(f64::NAN).is_err());
    }

    #[test]
    fn a_radius_becomes_a_sort_key() {
        let key = distance_query_sort_key(100.0);
        // Anything the same distance or closer sorts at or before the key.
        assert!(haversin_sort_key(0.0, 0.0, 0.0, 0.0) <= key);
        assert!(haversin_sort_key(0.0, 0.0, 0.0, 1.0) > key);
        // An effectively infinite radius is clamped rather than searched.
        assert_eq!(
            distance_query_sort_key(f64::MAX),
            haversin_meters_from_sort_key(f64::MAX)
        );
    }

    #[test]
    fn orientation_is_signed_area() {
        // Counter-clockwise unit triangle.
        assert_eq!(orient(0.0, 0.0, 1.0, 0.0, 0.0, 1.0), 1);
        assert_eq!(orient(0.0, 0.0, 0.0, 1.0, 1.0, 0.0), -1);
        assert_eq!(orient(0.0, 0.0, 1.0, 1.0, 2.0, 2.0), 0);
        assert_eq!(WindingOrder::from_sign(1), Some(WindingOrder::Ccw));
        assert_eq!(WindingOrder::Ccw.sign(), 1);
        assert_eq!(WindingOrder::from_sign(2), None);
    }

    #[test]
    fn crossing_lines_are_detected() {
        // A plus sign.
        assert!(line_crosses_line(0.0, 0.0, 2.0, 2.0, 0.0, 2.0, 2.0, 0.0));
        assert!(!line_crosses_line(0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0));
        // A T shape crosses only with boundaries counted.
        assert!(line_crosses_line_with_boundary(
            0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 1.0, 2.0
        ));
        assert!(!line_crosses_line(0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 1.0, 2.0));
    }

    #[test]
    fn a_box_inside_a_radius_is_inside_the_query() {
        // A tiny box at the centre of a one-kilometre circle.
        let key = distance_query_sort_key(1000.0);
        assert_eq!(
            relate(-0.0001, 0.0001, -0.0001, 0.0001, 0.0, 0.0, key, 0.0).unwrap(),
            Relation::CellInsideQuery
        );
    }

    #[test]
    fn a_box_far_from_a_radius_is_outside_the_query() {
        let key = distance_query_sort_key(100.0);
        assert_eq!(
            relate(10.0, 10.1, 10.0, 10.1, 0.0, 0.0, key, 0.0).unwrap(),
            Relation::CellOutsideQuery
        );
    }

    #[test]
    fn a_dateline_box_is_rejected() {
        assert!(relate(0.0, 1.0, 170.0, -170.0, 0.0, 0.0, 0.0, 0.0).is_err());
    }
}
