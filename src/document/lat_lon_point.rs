//! Queries and indexable fields for a latitude/longitude point.
//!
//! Mirrors the query half of `org.apache.lucene.document.LatLonPoint`. A point
//! is indexed as a two-dimensional points field holding the quantized latitude
//! and longitude, and is found either by intersecting that points tree with a
//! packed box or by walking it with a geometry or distance predicate.
//!
//! The doc-value variants of Lucene's field — `LatLonDocValuesField` and the
//! distance sort it drives — are not ported yet.

use std::collections::HashSet;
use std::fmt;

use super::lat_lon_shape::GeometryRef;
use super::shape_field::QueryRelation;
use super::spatial_query::{LatLonPointQuery, POINT_DIMS, SpatialVisitor, collect_matches};
use crate::error::{Error, Result};
use crate::geo::geo_encoding_utils::{
    DistancePredicate, create_distance_predicate, decode_latitude, decode_longitude,
    encode_latitude, encode_latitude_ceil, encode_longitude, encode_longitude_ceil,
};
use crate::geo::geo_utils::{distance_query_sort_key, relate};
use crate::geo::geometry::LatLonGeometry;
use crate::geo::{Component2D, Polygon, Rectangle, WithinRelation, lat_lon_geometry};
use crate::index::Relation;
use crate::search::{
    BooleanQuery, ConstantScoreQuery, IndexSearcher, MatchNoDocsQuery, Occur, Query,
};
use crate::util::numeric::{int_to_sortable_bytes, sortable_bytes_to_int};

/// The number of bytes each of a point's two dimensions takes up,
/// Lucene's `LatLonPoint.BYTES`.
pub const BYTES: usize = 4;

/// Indexable fields for a point, Lucene's
/// `LatLonPoint.createIndexableFields(String, double, double)`.
///
/// The result is a single two-dimensional points field; it is the same field
/// [`Field::lat_lon_point`](super::Field::lat_lon_point) builds.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when either coordinate is out of bounds.
pub fn point_indexable_fields(
    name: impl Into<String>,
    latitude: f64,
    longitude: f64,
) -> Result<Vec<super::Field>> {
    Ok(vec![super::Field::lat_lon_point(
        name, latitude, longitude,
    )?])
}

/// Packs an encoded latitude and longitude into a two-dimension point value.
fn encode(latitude: f64, longitude: f64) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(2 * BYTES);
    bytes.extend_from_slice(&int_to_sortable_bytes(encode_latitude(latitude)?));
    bytes.extend_from_slice(&int_to_sortable_bytes(encode_longitude(longitude)?));
    Ok(bytes)
}

/// Packs an encoded latitude and longitude, rounding both up, Lucene's
/// `LatLonPoint.encodeCeil`.
fn encode_ceil(latitude: f64, longitude: f64) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(2 * BYTES);
    bytes.extend_from_slice(&int_to_sortable_bytes(encode_latitude_ceil(latitude)?));
    bytes.extend_from_slice(&int_to_sortable_bytes(encode_longitude_ceil(longitude)?));
    Ok(bytes)
}

/// Creates a query matching points inside a bounding box,
/// Lucene's `LatLonPoint.newBoxQuery`.
///
/// The box may cross the dateline, in which case it becomes a disjunction of the
/// two boxes it is the union of, with an open longitude on the side that wraps.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when a coordinate is out of bounds.
pub fn new_box_query(
    field: impl Into<String>,
    min_latitude: f64,
    max_latitude: f64,
    min_longitude: f64,
    max_longitude: f64,
) -> Result<Box<dyn Query>> {
    let field = field.into();
    // Exactly 90.0 latitude and 180.0 longitude are not representable in the
    // encoding, so they must not drag in the value they would round to.
    if min_latitude == 90.0 {
        return Ok(Box::new(MatchNoDocsQuery));
    }
    let mut min_longitude = min_longitude;
    if min_longitude == 180.0 {
        if max_longitude == 180.0 {
            return Ok(Box::new(MatchNoDocsQuery));
        }
        if max_longitude < min_longitude {
            // `encode_ceil` would wrap the dateline.
            min_longitude = -180.0;
        }
    }
    let lower = encode_ceil(min_latitude, min_longitude)?;
    let upper = encode(max_latitude, max_longitude)?;

    if max_longitude < min_longitude {
        // Two boxes, each with the longitude on its far side left open.
        let mut left_open = lower.clone();
        left_open[BYTES..2 * BYTES].copy_from_slice(&int_to_sortable_bytes(i32::MIN));
        let mut right_open = upper.clone();
        right_open[BYTES..2 * BYTES].copy_from_slice(&int_to_sortable_bytes(i32::MAX));
        let mut builder = BooleanQuery::new();
        builder.add(
            Occur::Should,
            Box::new(PackedPointQuery::new(field.clone(), left_open, upper)),
        );
        builder.add(
            Occur::Should,
            Box::new(PackedPointQuery::new(field, lower, right_open)),
        );
        Ok(Box::new(ConstantScoreQuery::new(Box::new(builder))))
    } else {
        Ok(Box::new(PackedPointQuery::new(field, lower, upper)))
    }
}

/// Creates a query matching points within a distance of a location,
/// Lucene's `LatLonPoint.newDistanceQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the field is empty, the
/// centre is out of bounds, or the radius is negative or not finite.
pub fn new_distance_query(
    field: impl Into<String>,
    latitude: f64,
    longitude: f64,
    radius_meters: f64,
) -> Result<Box<dyn Query>> {
    Ok(Box::new(LatLonPointDistanceQuery::new(
        field,
        latitude,
        longitude,
        radius_meters,
    )?))
}

/// Creates a query matching points inside the polygons,
/// Lucene's `LatLonPoint.newPolygonQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the polygon list is empty or
/// a polygon is invalid.
pub fn new_polygon_query(
    field: impl Into<String>,
    polygons: &[&Polygon],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<GeometryRef<'_>> = polygons
        .iter()
        .map(|polygon| GeometryRef::Polygon(polygon))
        .collect();
    new_geometry_query(field, QueryRelation::Intersects, &geometries)
}

/// Creates a query matching points that have `relation` with the geometries,
/// Lucene's `LatLonPoint.newGeometryQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the geometry list is empty,
/// or when the relation and geometry types are incompatible.
pub fn new_geometry_query(
    field: impl Into<String>,
    relation: QueryRelation,
    geometries: &[GeometryRef<'_>],
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if geometries.is_empty() {
        return Err(Error::illegal_argument("geometries must not be empty"));
    }

    if relation == QueryRelation::Intersects
        && let [geometry] = geometries
    {
        match geometry {
            GeometryRef::Rectangle(rectangle) => {
                return new_box_query(
                    field,
                    rectangle.min_lat,
                    rectangle.max_lat,
                    rectangle.min_lon,
                    rectangle.max_lon,
                );
            }
            GeometryRef::Circle(circle) => {
                return new_distance_query(field, circle.lat(), circle.lon(), circle.radius());
            }
            _ => {}
        }
    }
    if relation == QueryRelation::Contains {
        return contains_geometry_query(&field, geometries);
    }
    Ok(Box::new(lat_lon_point_query(field, relation, geometries)?))
}

/// Builds a `LatLonPointQuery` over the geometries, validating them first.
fn lat_lon_point_query(
    field: impl Into<String>,
    relation: QueryRelation,
    geometries: &[GeometryRef<'_>],
) -> Result<LatLonPointQuery> {
    validate_geometries(relation, geometries)?;
    LatLonPointQuery::from_component(field, relation, geometry_ref_component(geometries)?)
}

/// Intersects the `CONTAINS` query of each point, Lucene's
/// `LatLonPoint.makeContainsGeometryQuery`.
///
/// A point can only "contain" the query region when the region is itself a
/// point, so a non-point geometry makes the whole query match nothing.
fn contains_geometry_query(field: &str, geometries: &[GeometryRef<'_>]) -> Result<Box<dyn Query>> {
    let mut builder = BooleanQuery::new();
    for geometry in geometries {
        let GeometryRef::Point(point) = geometry else {
            return Ok(Box::new(MatchNoDocsQuery));
        };
        builder.add(
            Occur::Must,
            Box::new(lat_lon_point_query(
                field,
                QueryRelation::Contains,
                &[GeometryRef::Point(point)],
            )?),
        );
    }
    Ok(Box::new(ConstantScoreQuery::new(Box::new(builder))))
}

/// Rejects the geometry/relation pairs Lucene's `LatLonPointQuery` cannot
/// answer.
///
/// A `WITHIN` query has no meaning for a linestring, and a point can only
/// contain another point, so only `CONTAINS` over points is defined.
fn validate_geometries(relation: QueryRelation, geometries: &[GeometryRef<'_>]) -> Result<()> {
    if relation == QueryRelation::Within {
        for geometry in geometries {
            if matches!(geometry, GeometryRef::Line(_)) {
                return Err(Error::illegal_argument(format!(
                    "LatLonPointQuery does not support {relation:?} queries with line geometries"
                )));
            }
        }
    }
    if relation == QueryRelation::Contains {
        for geometry in geometries {
            if !matches!(geometry, GeometryRef::Point(_)) {
                return Err(Error::illegal_argument(format!(
                    "LatLonPointQuery does not support {relation:?} queries with non-point geometries"
                )));
            }
        }
    }
    Ok(())
}

/// Builds the query region a point query tests against.
fn geometry_ref_component(geometries: &[GeometryRef<'_>]) -> Result<Box<dyn Component2D>> {
    let refs: Vec<&dyn LatLonGeometry> = geometries
        .iter()
        .map(|geometry| geometry.as_geometry())
        .collect();
    lat_lon_geometry(&refs)
}

/// A points field intersected with a packed box, Lucene's `PointRangeQuery` as
/// `LatLonPoint.newBoxInternal` builds it.
///
/// Any value inside the inclusive `[min, max]` box matches its document, and a
/// document matches when *any* of its values does. Multi-valued documents are
/// deduplicated, and every match scores a constant `1.0`.
struct PackedPointQuery {
    field: String,
    min: Vec<u8>,
    max: Vec<u8>,
}

impl PackedPointQuery {
    fn new(field: String, min: Vec<u8>, max: Vec<u8>) -> PackedPointQuery {
        PackedPointQuery { field, min, max }
    }
}

impl Query for PackedPointQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let config = searcher.reader().points_config(&self.field);
        // A box is only meaningful over a two-dimensional latitude/longitude
        // field; anything else is not the field this query was built for.
        if config.map(|config| config.num_dims) != Some(POINT_DIMS) {
            return Ok(Vec::new());
        }
        let mut seen: HashSet<i32> = HashSet::new();
        let mut docs: Vec<(i32, f32)> = Vec::new();
        searcher
            .reader()
            .points_intersect(&self.field, &self.min, &self.max, &mut |doc, _| {
                if seen.insert(doc) {
                    docs.push((doc, 1.0));
                }
                true
            });
        docs.sort_unstable_by_key(|(doc, _)| *doc);
        Ok(docs)
    }

    fn describe(&self) -> String {
        format!(
            "LatLonPoint: field={}: box=[{:?}..{:?}]",
            self.field, self.min, self.max
        )
    }
}

impl fmt::Debug for PackedPointQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackedPointQuery")
            .field("field", &self.field)
            .finish()
    }
}

/// Matches points within a distance of a location,
/// Lucene's `LatLonPointDistanceQuery`.
///
/// The walk prunes with the circle's bounding box in the encoded space, then
/// with `GeoUtils.relate`, and every value that survives both is tested exactly
/// with the distance predicate.
pub struct LatLonPointDistanceQuery {
    field: String,
    latitude: f64,
    longitude: f64,
    radius_meters: f64,
}

impl LatLonPointDistanceQuery {
    /// Validates the arguments.
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::Error::IllegalArgument`] when the field is empty, the
    /// centre is out of bounds, or the radius is negative or not finite.
    pub fn new(
        field: impl Into<String>,
        latitude: f64,
        longitude: f64,
        radius_meters: f64,
    ) -> Result<LatLonPointDistanceQuery> {
        let field = field.into();
        if field.is_empty() {
            return Err(Error::illegal_argument("field must not be null"));
        }
        if !radius_meters.is_finite() || radius_meters < 0.0 {
            return Err(Error::illegal_argument(format!(
                "radiusMeters: '{radius_meters}' is invalid"
            )));
        }
        // Both checks validate their argument, Lucene's `GeoUtils`.
        crate::geo::check_latitude(latitude)?;
        crate::geo::check_longitude(longitude)?;
        Ok(LatLonPointDistanceQuery {
            field,
            latitude,
            longitude,
            radius_meters,
        })
    }

    /// The field name.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The centre latitude.
    pub fn latitude(&self) -> f64 {
        self.latitude
    }

    /// The centre longitude.
    pub fn longitude(&self) -> f64 {
        self.longitude
    }

    /// The radius in meters.
    pub fn radius_meters(&self) -> f64 {
        self.radius_meters
    }
}

impl Query for LatLonPointDistanceQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let bounds = DistanceBounds::new(self.latitude, self.longitude, self.radius_meters)?;
        let visitor = DistanceSpatialVisitor {
            bounds,
            sort_key: distance_query_sort_key(self.radius_meters),
            axis_lat: Rectangle::axis_lat(self.latitude, self.radius_meters),
            predicate: create_distance_predicate(
                self.latitude,
                self.longitude,
                self.radius_meters,
            )?,
        };
        Ok(collect_matches(
            searcher.reader(),
            &self.field,
            QueryRelation::Intersects,
            &visitor,
            POINT_DIMS,
        ))
    }

    fn describe(&self) -> String {
        format!(
            "{}:{},{} +/- {} meters",
            self.field, self.latitude, self.longitude, self.radius_meters
        )
    }
}

impl fmt::Debug for LatLonPointDistanceQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LatLonPointDistanceQuery")
            .field("field", &self.field)
            .field("latitude", &self.latitude)
            .field("longitude", &self.longitude)
            .field("radius_meters", &self.radius_meters)
            .finish()
    }
}

/// A distance query's circle as an encoded bounding box.
///
/// A circle that crosses the dateline is split into two longitude ranges; the
/// second is disabled with a `min_lon2` no value can reach, so the same
/// longitude test covers both cases, Lucene's
/// `LatLonPointDistanceQuery.createWeight`.
#[derive(Clone, Copy, Debug)]
struct DistanceBounds {
    min_lat: i32,
    max_lat: i32,
    min_lon: i32,
    max_lon: i32,
    min_lon2: i32,
    latitude: f64,
    longitude: f64,
}

impl DistanceBounds {
    fn new(latitude: f64, longitude: f64, radius_meters: f64) -> Result<DistanceBounds> {
        let box_ = Rectangle::from_point_distance(latitude, longitude, radius_meters)?;
        let min_lat = encode_latitude(box_.min_lat)?;
        let max_lat = encode_latitude(box_.max_lat)?;
        let (min_lon, max_lon, min_lon2) = if box_.crosses_dateline() {
            (
                i32::MIN,
                encode_longitude(box_.max_lon)?,
                encode_longitude(box_.min_lon)?,
            )
        } else {
            (
                encode_longitude(box_.min_lon)?,
                encode_longitude(box_.max_lon)?,
                i32::MAX,
            )
        };
        Ok(DistanceBounds {
            min_lat,
            max_lat,
            min_lon,
            max_lon,
            min_lon2,
            latitude,
            longitude,
        })
    }

    /// Whether an encoded point is inside the two candidate longitude ranges.
    fn longitude_in_range(&self, lon: i32) -> bool {
        (lon <= self.max_lon && lon >= self.min_lon) || lon >= self.min_lon2
    }
}

/// Decides a distance query's cells and values, Lucene's
/// `LatLonPointDistanceQuery` visitor.
struct DistanceSpatialVisitor {
    bounds: DistanceBounds,
    sort_key: f64,
    axis_lat: f64,
    predicate: DistancePredicate,
}

impl DistanceSpatialVisitor {
    /// Whether an encoded point is within the distance, Lucene's
    /// `LatLonPointDistanceQuery.matches`.
    fn matches(&self, packed: &[u8]) -> bool {
        let lat = sortable_bytes_to_int(&packed[..BYTES]);
        if lat > self.bounds.max_lat || lat < self.bounds.min_lat {
            return false;
        }
        let lon = sortable_bytes_to_int(&packed[BYTES..2 * BYTES]);
        if !self.bounds.longitude_in_range(lon) {
            return false;
        }
        self.predicate.test(lat, lon)
    }
}

impl SpatialVisitor for DistanceSpatialVisitor {
    fn relate(&self, min: &[u8], max: &[u8]) -> Relation {
        let lat_lower = sortable_bytes_to_int(&min[..BYTES]);
        let lat_upper = sortable_bytes_to_int(&max[..BYTES]);
        if lat_lower > self.bounds.max_lat || lat_upper < self.bounds.min_lat {
            return Relation::CellOutsideQuery;
        }
        let lon_lower = sortable_bytes_to_int(&min[BYTES..2 * BYTES]);
        let lon_upper = sortable_bytes_to_int(&max[BYTES..2 * BYTES]);
        if (lon_lower > self.bounds.max_lon || lon_upper < self.bounds.min_lon)
            && lon_upper < self.bounds.min_lon2
        {
            return Relation::CellOutsideQuery;
        }
        // A decoded cell's longitudes are always ordered, so `relate` cannot
        // fail; falling back to a crossing cell is still safe, since it only
        // costs an extra per-value test.
        relate(
            decode_latitude(lat_lower),
            decode_latitude(lat_upper),
            decode_longitude(lon_lower),
            decode_longitude(lon_upper),
            self.bounds.latitude,
            self.bounds.longitude,
            self.sort_key,
            self.axis_lat,
        )
        .unwrap_or(Relation::CellCrossesQuery)
    }

    fn intersects(&self, packed: &[u8]) -> bool {
        self.matches(packed)
    }

    fn within(&self, packed: &[u8]) -> bool {
        self.matches(packed)
    }

    fn contains(&self, _packed: &[u8]) -> WithinRelation {
        WithinRelation::Disjoint
    }
}
