//! Geo-spatial geometry and coordinate encoding, Lucene's `org.apache.lucene.geo`.
//!
//! Latitude and longitude are quantized into 32-bit integers whose byte order
//! matches their numeric order ([`geo_encoding_utils`]), so a geometric query
//! becomes a numeric range over a BKD tree. [`geo_utils`] holds the coordinate
//! validation and the spherical-Earth calculations, and [`Rectangle`] the
//! bounding boxes they work with.
//!
//! The cartesian counterparts, used by the two-dimensional shape fields, are
//! [`xy_encoding_utils`].

pub mod geo_encoding_utils;
pub mod geo_utils;
pub mod rectangle;
pub mod xy_encoding_utils;

pub use geo_encoding_utils::{
    BITS, DistancePredicate, MAX_LON_ENCODED, MIN_LON_ENCODED, create_distance_predicate,
    decode_latitude, decode_latitude_bytes, decode_longitude, decode_longitude_bytes,
    encode_latitude, encode_latitude_ceil, encode_longitude, encode_longitude_ceil,
};
pub use geo_utils::{
    EARTH_MEAN_RADIUS_METERS, MAX_LAT_INCL, MAX_LAT_RADIANS, MAX_LON_INCL, MAX_LON_RADIANS,
    MIN_LAT_INCL, MIN_LAT_RADIANS, MIN_LON_INCL, MIN_LON_RADIANS, WindingOrder, check_latitude,
    check_longitude, distance_query_sort_key, line_crosses_line, line_crosses_line_with_boundary,
    line_overlap_line, orient, relate,
};
pub use rectangle::Rectangle;
pub use xy_encoding_utils::{MAX_VAL_INCL, MIN_VAL_INCL};
