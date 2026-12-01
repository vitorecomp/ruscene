//! Reusable geopoint encoding methods, Lucene's `GeoEncodingUtils`.
//!
//! A latitude or longitude is quantized into a 32-bit integer so that the
//! lexicographic order of the bytes matches the numeric order of the
//! coordinates, which is what lets the BKD tree treat a geometric range as an
//! ordinary numeric range. [`create_distance_predicate`] then splits a
//! distance query's bounding box into a grid of cells whose relation to the
//! query is precomputed, so that a point usually needs no distance computation
//! at all.

use crate::error::{Error, Result};
use crate::index::Relation;
use crate::util::numeric::sortable_bytes_to_int;
use crate::util::sloppy_math::haversin_sort_key;

use super::component_2d::Component2D;
use super::geo_utils::{check_latitude, check_longitude, distance_query_sort_key, relate};
use super::rectangle::Rectangle;

/// The number of bits used for quantizing latitude and longitude values.
pub const BITS: i16 = 32;

const LAT_SCALE: f64 = ((1_i64 << BITS) as f64) / 180.0;
const LAT_DECODE: f64 = 1.0 / LAT_SCALE;
const LON_SCALE: f64 = ((1_i64 << BITS) as f64) / 360.0;
const LON_DECODE: f64 = 1.0 / LON_SCALE;

/// The encoding of [`MIN_LON_INCL`](crate::geo::geo_utils::MIN_LON_INCL),
/// Lucene's `GeoEncodingUtils.MIN_LON_ENCODED`.
pub const MIN_LON_ENCODED: i32 = i32::MIN;
/// The encoding of [`MAX_LON_INCL`](crate::geo::geo_utils::MAX_LON_INCL),
/// Lucene's `GeoEncodingUtils.MAX_LON_ENCODED`.
pub const MAX_LON_ENCODED: i32 = i32::MAX;

/// Quantizes a latitude into 32 bits, rounding towards `-90`, Lucene's
/// `GeoEncodingUtils.encodeLatitude`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `latitude` is out of bounds.
pub fn encode_latitude(latitude: f64) -> Result<i32> {
    check_latitude(latitude)?;
    // The maximum value cannot be encoded without overflow.
    let latitude = if latitude == 90.0 {
        latitude.next_down()
    } else {
        latitude
    };
    Ok((latitude / LAT_DECODE).floor() as i32)
}

/// Quantizes a latitude into 32 bits, rounding towards `+90`, Lucene's
/// `GeoEncodingUtils.encodeLatitudeCeil`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `latitude` is out of bounds.
pub fn encode_latitude_ceil(latitude: f64) -> Result<i32> {
    check_latitude(latitude)?;
    let latitude = if latitude == 90.0 {
        latitude.next_down()
    } else {
        latitude
    };
    Ok((latitude / LAT_DECODE).ceil() as i32)
}

/// Quantizes a longitude into 32 bits, rounding towards `-180`, Lucene's
/// `GeoEncodingUtils.encodeLongitude`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `longitude` is out of bounds.
pub fn encode_longitude(longitude: f64) -> Result<i32> {
    check_longitude(longitude)?;
    let longitude = if longitude == 180.0 {
        longitude.next_down()
    } else {
        longitude
    };
    Ok((longitude / LON_DECODE).floor() as i32)
}

/// Quantizes a longitude into 32 bits, rounding towards `+180`, Lucene's
/// `GeoEncodingUtils.encodeLongitudeCeil`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `longitude` is out of bounds.
pub fn encode_longitude_ceil(longitude: f64) -> Result<i32> {
    check_longitude(longitude)?;
    let longitude = if longitude == 180.0 {
        longitude.next_down()
    } else {
        longitude
    };
    Ok((longitude / LON_DECODE).ceil() as i32)
}

/// Turns a value from [`encode_latitude`] back into a double, Lucene's
/// `GeoEncodingUtils.decodeLatitude(int)`.
pub fn decode_latitude(encoded: i32) -> f64 {
    f64::from(encoded) * LAT_DECODE
}

/// Turns a quantized latitude from a byte array back into a double, Lucene's
/// `GeoEncodingUtils.decodeLatitude(byte[], int)`.
pub fn decode_latitude_bytes(src: &[u8], offset: usize) -> f64 {
    decode_latitude(sortable_bytes_to_int(&src[offset..]))
}

/// Turns a value from [`encode_longitude`] back into a double, Lucene's
/// `GeoEncodingUtils.decodeLongitude(int)`.
pub fn decode_longitude(encoded: i32) -> f64 {
    f64::from(encoded) * LON_DECODE
}

/// Turns a quantized longitude from a byte array back into a double, Lucene's
/// `GeoEncodingUtils.decodeLongitude(byte[], int)`.
pub fn decode_longitude_bytes(src: &[u8], offset: usize) -> f64 {
    decode_longitude(sortable_bytes_to_int(&src[offset..]))
}

/// The number of cells a grid spans along one axis, Lucene's `Grid.ARITY`.
const GRID_ARITY: u64 = 64;

/// A coarse grid of relations between cells and a query, Lucene's
/// `GeoEncodingUtils.Grid`.
#[derive(Debug)]
struct Grid {
    lat_shift: u32,
    lon_shift: u32,
    lat_base: i32,
    lon_base: i32,
    max_lat_delta: i32,
    max_lon_delta: i32,
    relations: Vec<u8>,
}

impl Grid {
    /// Builds a grid, Lucene's `Grid(...)` constructor.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when a shift is outside `1..=31`.
    fn new(
        lat_shift: u32,
        lon_shift: u32,
        lat_base: i32,
        lon_base: i32,
        max_lat_delta: i32,
        max_lon_delta: i32,
        relations: Vec<u8>,
    ) -> Result<Grid> {
        if !(1..=31).contains(&lat_shift) || !(1..=31).contains(&lon_shift) {
            return Err(Error::illegal_argument("grid shift out of range"));
        }
        Ok(Grid {
            lat_shift,
            lon_shift,
            lat_base,
            lon_base,
            max_lat_delta,
            max_lon_delta,
            relations,
        })
    }

    /// Returns the relation stored for the encoded point, or `None` when the
    /// point falls outside the grid.
    fn relation(&self, lat: i32, lon: i32) -> Option<Relation> {
        let lat2 = ((lat.wrapping_sub(i32::MIN) as u32) >> self.lat_shift) as i32;
        if lat2 < self.lat_base || lat2 - self.lat_base >= self.max_lat_delta {
            return None;
        }
        let mut lon2 = ((lon.wrapping_sub(i32::MIN) as u32) >> self.lon_shift) as i32;
        if lon2 < self.lon_base {
            // Wrap around the dateline.
            lon2 = lon2.wrapping_add(1_i32 << (32 - self.lon_shift));
        }
        let lon_offset = lon2.wrapping_sub(self.lon_base);
        if lon_offset >= self.max_lon_delta {
            return None;
        }
        // Java's `int` arithmetic wraps, so the index is computed the same way.
        let index = (lat2 - self.lat_base)
            .wrapping_mul(self.max_lon_delta)
            .wrapping_add(lon_offset);
        Relation::from_ordinal(self.relations[index as usize])
    }
}

/// Computes whether points lie within a distance of a point, Lucene's
/// `GeoEncodingUtils.DistancePredicate`.
#[derive(Debug)]
pub struct DistancePredicate {
    grid: Grid,
    lat: f64,
    lon: f64,
    distance_key: f64,
}

impl DistancePredicate {
    /// Whether the encoded point is within the query distance, Lucene's
    /// `DistancePredicate.test`.
    ///
    /// The arguments are encoded values from [`encode_latitude`] and
    /// [`encode_longitude`].
    pub fn test(&self, lat: i32, lon: i32) -> bool {
        match self.grid.relation(lat, lon) {
            Some(Relation::CellCrossesQuery) => {
                haversin_sort_key(
                    decode_latitude(lat),
                    decode_longitude(lon),
                    self.lat,
                    self.lon,
                ) <= self.distance_key
            }
            Some(Relation::CellInsideQuery) => true,
            _ => false,
        }
    }
}

/// Creates a predicate that checks whether points lie within `radius_meters` of
/// `lat`/`lon`, Lucene's `GeoEncodingUtils.createDistancePredicate`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the centre or radius is invalid.
pub fn create_distance_predicate(
    lat: f64,
    lon: f64,
    radius_meters: f64,
) -> Result<DistancePredicate> {
    let bounding_box = Rectangle::from_point_distance(lat, lon, radius_meters)?;
    let axis_lat = Rectangle::axis_lat(lat, radius_meters);
    let distance_key = distance_query_sort_key(radius_meters);
    let grid = create_sub_boxes(
        bounding_box.min_lat,
        bounding_box.max_lat,
        bounding_box.min_lon,
        bounding_box.max_lon,
        |box_| {
            relate(
                box_.min_lat,
                box_.max_lat,
                box_.min_lon,
                box_.max_lon,
                lat,
                lon,
                distance_key,
                axis_lat,
            )
        },
    )?;
    Ok(DistancePredicate {
        grid,
        lat,
        lon,
        distance_key,
    })
}

/// Computes whether points lie within a geometry, Lucene's
/// `GeoEncodingUtils.Component2DPredicate`.
pub struct Component2DPredicate {
    grid: Grid,
    tree: Box<dyn Component2D>,
}

impl Component2DPredicate {
    /// Whether the encoded point is inside the geometry, Lucene's
    /// `Component2DPredicate.test`.
    ///
    /// The arguments are encoded values from [`encode_latitude`] and
    /// [`encode_longitude`].
    pub fn test(&self, lat: i32, lon: i32) -> bool {
        match self.grid.relation(lat, lon) {
            Some(Relation::CellCrossesQuery) => self
                .tree
                .contains(decode_longitude(lon), decode_latitude(lat)),
            Some(Relation::CellInsideQuery) => true,
            _ => false,
        }
    }
}

/// Creates a predicate that checks whether points lie within the geometry,
/// Lucene's `GeoEncodingUtils.createComponentPredicate`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the geometry's bounding box
/// cannot be quantized.
pub fn create_component_predicate(tree: Box<dyn Component2D>) -> Result<Component2DPredicate> {
    let grid = create_sub_boxes(
        tree.min_y(),
        tree.max_y(),
        tree.min_x(),
        tree.max_x(),
        |box_| Ok(tree.relate(box_.min_lon, box_.max_lon, box_.min_lat, box_.max_lat)),
    )?;
    Ok(Component2DPredicate { grid, tree })
}

/// Splits a shape's bounding box into a grid, recording each cell's relation to
/// the shape, Lucene's `GeoEncodingUtils.createSubBoxes`.
fn create_sub_boxes(
    shape_min_lat: f64,
    shape_max_lat: f64,
    shape_min_lon: f64,
    shape_max_lon: f64,
    box_to_relation: impl Fn(Rectangle) -> Result<Relation>,
) -> Result<Grid> {
    let min_lat = encode_latitude_ceil(shape_min_lat)?;
    let max_lat = encode_latitude(shape_max_lat)?;
    let min_lon = encode_longitude_ceil(shape_min_lon)?;
    let max_lon = encode_longitude(shape_max_lon)?;

    if max_lat < min_lat || (shape_max_lon >= shape_min_lon && max_lon < min_lon) {
        // The box cannot match any quantized point.
        return Grid::new(1, 1, 0, 0, 0, 0, Vec::new());
    }

    let min_lat2 = i64::from(min_lat) - i64::from(i32::MIN);
    let max_lat2 = i64::from(max_lat) - i64::from(i32::MIN);
    let lat_shift = compute_shift(min_lat2, max_lat2);
    let lat_base = (min_lat2 as u64 >> lat_shift) as i32;
    let max_lat_delta = (max_lat2 as u64 >> lat_shift) as i32 - lat_base + 1;

    let min_lon2 = i64::from(min_lon) - i64::from(i32::MIN);
    let mut max_lon2 = i64::from(max_lon) - i64::from(i32::MIN);
    if shape_max_lon < shape_min_lon {
        // The box crosses the dateline, so its longitude range wraps.
        max_lon2 += 1_i64 << 32;
    }
    let lon_shift = compute_shift(min_lon2, max_lon2);
    let lon_base = (min_lon2 as u64 >> lon_shift) as i32;
    let max_lon_delta = (max_lon2 as u64 >> lon_shift) as i32 - lon_base + 1;

    let lat_span = (1_i32 << lat_shift) - 1;
    let lon_span = (1_i32 << lon_shift) - 1;
    let mut relations = vec![0_u8; (max_lat_delta * max_lon_delta) as usize];
    for i in 0..max_lat_delta {
        for j in 0..max_lon_delta {
            let box_min_lat = (lat_base + i)
                .wrapping_shl(lat_shift)
                .wrapping_add(i32::MIN);
            let box_min_lon = (lon_base + j)
                .wrapping_shl(lon_shift)
                .wrapping_add(i32::MIN);
            let box_max_lat = box_min_lat.wrapping_add(lat_span);
            let box_max_lon = box_min_lon.wrapping_add(lon_span);

            let cell = Rectangle::new(
                decode_latitude(box_min_lat),
                decode_latitude(box_max_lat),
                decode_longitude(box_min_lon),
                decode_longitude(box_max_lon),
            )?;
            relations[(i * max_lon_delta + j) as usize] = box_to_relation(cell)?.ordinal();
        }
    }

    Grid::new(
        lat_shift,
        lon_shift,
        lat_base,
        lon_base,
        max_lat_delta,
        max_lon_delta,
        relations,
    )
}

/// The smallest shift for which `(b >>> shift) - (a >>> shift)` is below
/// [`GRID_ARITY`], Lucene's `GeoEncodingUtils.computeShift`.
///
/// The shift is always at least one, so that after subtracting `i32::MIN` from
/// a coordinate the sign bit is clear and signed and unsigned comparisons agree.
fn compute_shift(a: i64, b: i64) -> u32 {
    let mut shift = 1;
    loop {
        let delta = (b as u64 >> shift).wrapping_sub(a as u64 >> shift);
        if delta < GRID_ARITY {
            return shift;
        }
        shift += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::super::geo_utils::{MAX_LON_INCL, MIN_LAT_INCL, MIN_LON_INCL};
    use super::*;

    #[test]
    fn encoding_round_trips_within_a_quantum() {
        for &(lat, lon) in &[(0.0, 0.0), (45.5, -122.25), (-33.0, 151.0), (89.9, 179.9)] {
            let encoded_lat = encode_latitude(lat).unwrap();
            let encoded_lon = encode_longitude(lon).unwrap();
            // Decoding rounds down, so the value is within one quantum.
            assert!(decode_latitude(encoded_lat) <= lat);
            assert!(lat - decode_latitude(encoded_lat) < 1e-7);
            assert!(decode_longitude(encoded_lon) <= lon);
            assert!(lon - decode_longitude(encoded_lon) < 1e-7);
        }
    }

    #[test]
    fn the_extremes_are_encodable() {
        assert_eq!(encode_latitude(90.0).unwrap(), i32::MAX);
        assert_eq!(encode_latitude(-90.0).unwrap(), i32::MIN);
        assert_eq!(encode_longitude(180.0).unwrap(), MAX_LON_ENCODED);
        assert_eq!(encode_longitude(-180.0).unwrap(), MIN_LON_ENCODED);
        assert_eq!(encode_latitude(MIN_LAT_INCL).unwrap(), i32::MIN);
        assert_eq!(encode_longitude(MIN_LON_INCL).unwrap(), i32::MIN);
        assert_eq!(encode_longitude(MAX_LON_INCL).unwrap(), i32::MAX);
    }

    #[test]
    fn ceiling_encoding_rounds_up() {
        // A latitude that is not exactly representable rounds up past the
        // flooring encoding.
        let lat = 37.7749;
        assert!(encode_latitude_ceil(lat).unwrap() >= encode_latitude(lat).unwrap());
        assert_eq!(encode_latitude_ceil(-90.0).unwrap(), i32::MIN);
    }

    #[test]
    fn out_of_bounds_coordinates_are_rejected() {
        assert!(encode_latitude(90.1).is_err());
        assert!(encode_longitude(180.1).is_err());
    }

    #[test]
    fn decoding_from_bytes_matches_the_integer_form() {
        let bytes = crate::util::numeric::int_to_sortable_bytes(encode_latitude(12.5).unwrap());
        assert_eq!(
            decode_latitude_bytes(&bytes, 0),
            decode_latitude(encode_latitude(12.5).unwrap())
        );
    }

    #[test]
    fn a_distance_predicate_accepts_near_points_and_rejects_far_ones() {
        let predicate = create_distance_predicate(0.0, 0.0, 1000.0).unwrap();
        let origin = (
            encode_latitude(0.0).unwrap(),
            encode_longitude(0.0).unwrap(),
        );
        assert!(predicate.test(origin.0, origin.1));

        let nearby = encode_longitude(0.001).unwrap();
        assert!(predicate.test(origin.0, nearby));

        let far = (
            encode_latitude(10.0).unwrap(),
            encode_longitude(10.0).unwrap(),
        );
        assert!(!predicate.test(far.0, far.1));
    }

    #[test]
    fn a_grid_relation_is_none_outside_the_grid() {
        let predicate = create_distance_predicate(0.0, 0.0, 50_000.0).unwrap();
        assert!(predicate.grid.relation(i32::MIN, i32::MIN).is_none());
    }

    #[test]
    fn the_shift_grows_with_the_delta() {
        assert_eq!(compute_shift(0, 10), 1);
        assert!(compute_shift(0, 1_000_000) > 1);
    }
}
