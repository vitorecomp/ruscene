//! Per-document latitude/longitude values, Lucene's `LatLonDocValuesField`.
//!
//! A [`lat_lon_doc_values_field`] stores an encoded latitude/longitude pair in
//! a sorted-numeric doc values column: the upper 32 bits are
//! [`encode_latitude`](crate::geo::encode_latitude) and the lower 32 bits are
//! [`encode_longitude`](crate::geo::encode_longitude), so the packed `i64`
//! orders by latitude first and longitude second.
//!
//! Unlike [`lat_lon_point`](super::lat_lon_point), which builds a BKD tree, this
//! field has no index structure of its own. The queries here therefore verify
//! documents one by one, which is why Lucene names them "slow" and recommends
//! wrapping them in an `IndexOrDocValuesQuery` beside a points query. They are
//! the doc-values half of that pair.
//!
//! * [`new_slow_box_query`] ports `LatLonDocValuesField.newSlowBoxQuery`, and
//!   [`LatLonDocValuesBoxQuery`] its query, which compares the encoded integers
//!   directly and so is exact against the stored values.
//! * [`new_slow_distance_query`], [`new_slow_polygon_query`] and
//!   [`new_slow_geometry_query`] port the corresponding factories, whose
//!   [`LatLonDocValuesQuery`] decodes each value and asks a
//!   [`Component2D`](crate::geo::Component2D) about it.
//! * [`new_distance_sort`] ports `LatLonDocValuesField.newDistanceSort` into a
//!   [`SortField::Distance`](crate::search::SortField::Distance).

use super::field::Field;
use super::lat_lon_shape::GeometryRef;
use crate::error::{Error, Result};
use crate::geo::{
    Circle, Component2D, Component2DPredicate, check_latitude, check_longitude,
    create_component_predicate, decode_latitude, decode_longitude, encode_latitude,
    encode_latitude_ceil, encode_longitude, encode_longitude_ceil, lat_lon_geometry,
};
use crate::search::{IndexSearcher, MatchNoDocsQuery, Query, SortField};

use super::shape_field::QueryRelation;

/// Packs an encoded latitude and longitude into the `i64` a doc values column
/// stores, Lucene's `LatLonDocValuesField.setLocationValue`.
///
/// The high 32 bits are the latitude and the low 32 bits the longitude.
pub fn pack_location(latitude_encoded: i32, longitude_encoded: i32) -> i64 {
    ((latitude_encoded as i64) << 32) | ((longitude_encoded as u32) as i64)
}

/// The encoded latitude in a packed location, Lucene's `value >>> 32`.
pub fn encoded_latitude(value: i64) -> i32 {
    (value >> 32) as i32
}

/// The encoded longitude in a packed location, Lucene's `value & 0xFFFFFFFF`.
pub fn encoded_longitude(value: i64) -> i32 {
    value as i32
}

/// Creates a latitude/longitude doc values field, Lucene's
/// `LatLonDocValuesField`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the latitude is outside `+/-90` or
/// the longitude outside `+/-180`.
pub fn lat_lon_doc_values_field(
    name: impl Into<String>,
    latitude: f64,
    longitude: f64,
) -> Result<Field> {
    check_latitude(latitude)?;
    check_longitude(longitude)?;
    let packed = pack_location(encode_latitude(latitude)?, encode_longitude(longitude)?);
    Ok(Field::sorted_numeric(name, packed))
}

/// A query matching doc-values locations inside a bounding box,
/// Lucene's `LatLonDocValuesBoxQuery`.
///
/// The bounds are compared against the *encoded* lat/lon integers, so the min
/// latitude and min longitude are rounded up and the max ones rounded down.
/// A box whose minimum longitude is greater than its maximum crosses the
/// dateline, and then the box is the union of the two ranges either side of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatLonDocValuesBoxQuery {
    field: String,
    crosses_dateline: bool,
    min_latitude: i32,
    max_latitude: i32,
    min_longitude: i32,
    max_longitude: i32,
}

impl LatLonDocValuesBoxQuery {
    /// Creates a box query, Lucene's `LatLonDocValuesBoxQuery`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when a coordinate is out of bounds.
    pub fn new(
        field: impl Into<String>,
        min_latitude: f64,
        max_latitude: f64,
        min_longitude: f64,
        max_longitude: f64,
    ) -> Result<Self> {
        check_latitude(min_latitude)?;
        check_latitude(max_latitude)?;
        check_longitude(min_longitude)?;
        check_longitude(max_longitude)?;
        // Computed before rounding, as Lucene does.
        let crosses_dateline = min_longitude > max_longitude;
        Ok(LatLonDocValuesBoxQuery {
            field: field.into(),
            crosses_dateline,
            min_latitude: encode_latitude_ceil(min_latitude)?,
            max_latitude: encode_latitude(max_latitude)?,
            min_longitude: encode_longitude_ceil(min_longitude)?,
            max_longitude: encode_longitude(max_longitude)?,
        })
    }

    /// The field the locations are stored in.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// Whether one packed location is inside the box.
    fn matches_value(&self, value: i64) -> bool {
        let latitude = encoded_latitude(value);
        if latitude < self.min_latitude || latitude > self.max_latitude {
            return false;
        }
        let longitude = encoded_longitude(value);
        if self.crosses_dateline {
            !(longitude > self.max_longitude && longitude < self.min_longitude)
        } else {
            longitude >= self.min_longitude && longitude <= self.max_longitude
        }
    }
}

impl Query for LatLonDocValuesBoxQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            if reader
                .sorted_numeric_doc_values(doc, &self.field)
                .iter()
                .any(|&value| self.matches_value(value))
            {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "{}:box(minLat={}, maxLat={}, minLon={}, maxLon={})",
            self.field,
            decode_latitude(self.min_latitude),
            decode_latitude(self.max_latitude),
            decode_longitude(self.min_longitude),
            decode_longitude(self.max_longitude),
        )
    }
}

/// A query matching doc-values locations by their relation to a geometry,
/// Lucene's `LatLonDocValuesQuery`.
///
/// * `INTERSECTS` and `DISJOINT` are decided by a quantized
///   [`Component2DPredicate`], which is exact against the encoded integers.
/// * `WITHIN` holds when **every** value of the document is inside.
/// * `CONTAINS` needs the individual geometries rather than their union, since
///   it asks each one for its [`within_point`](Component2D::within_point)
///   relation to the value.
///
/// A document with no value for the field never matches.
pub struct LatLonDocValuesQuery {
    field: String,
    relation: QueryRelation,
    /// One component per geometry, used by `CONTAINS`.
    components: Vec<Box<dyn Component2D>>,
    /// The quantized union region, used by the other relations.
    predicate: Option<Component2DPredicate>,
}

impl LatLonDocValuesQuery {
    /// Creates a query from the geometries it is measured against, Lucene's
    /// `LatLonDocValuesQuery`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when no geometry is given, when a
    /// `WITHIN` query is given a linestring, or when a `CONTAINS` query is given
    /// a geometry that is not a point.
    pub fn new(
        field: impl Into<String>,
        relation: QueryRelation,
        geometries: &[GeometryRef<'_>],
    ) -> Result<Self> {
        if geometries.is_empty() {
            return Err(Error::illegal_argument("geometries must not be empty"));
        }
        if relation == QueryRelation::Within {
            for geometry in geometries {
                if matches!(geometry, GeometryRef::Line(_)) {
                    return Err(Error::illegal_argument(format!(
                        "LatLonDocValuesQuery does not support {relation:?} queries with line \
                         geometries"
                    )));
                }
            }
        }
        if relation == QueryRelation::Contains {
            for geometry in geometries {
                if !matches!(geometry, GeometryRef::Point(_)) {
                    return Err(Error::illegal_argument(format!(
                        "LatLonDocValuesQuery does not support {relation:?} queries with \
                         non-points geometries"
                    )));
                }
            }
        }

        let components: Vec<Box<dyn Component2D>> = geometries
            .iter()
            .map(|geometry| geometry.as_geometry().to_component_2d())
            .collect::<Result<_>>()?;
        let predicate = if relation == QueryRelation::Contains {
            None
        } else {
            let refs: Vec<&dyn crate::geo::LatLonGeometry> = geometries
                .iter()
                .map(|geometry| geometry.as_geometry())
                .collect();
            Some(create_component_predicate(lat_lon_geometry(&refs)?)?)
        };

        Ok(LatLonDocValuesQuery {
            field: field.into(),
            relation,
            components,
            predicate,
        })
    }

    /// The field the locations are stored in.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The relation the locations must satisfy.
    pub fn relation(&self) -> QueryRelation {
        self.relation
    }

    /// Whether one document's values satisfy the relation.
    fn matches_values(&self, values: &[i64]) -> bool {
        // A document with no value for the field never matches; in Lucene its
        // doc values iterator skips it entirely.
        if values.is_empty() {
            return false;
        }
        match self.relation {
            QueryRelation::Intersects => {
                let predicate = self.predicate.as_ref().expect("intersects predicate");
                values
                    .iter()
                    .any(|&value| predicate.test(encoded_latitude(value), encoded_longitude(value)))
            }
            QueryRelation::Within => {
                let predicate = self.predicate.as_ref().expect("within predicate");
                values
                    .iter()
                    .all(|&value| predicate.test(encoded_latitude(value), encoded_longitude(value)))
            }
            QueryRelation::Disjoint => {
                let predicate = self.predicate.as_ref().expect("disjoint predicate");
                !values
                    .iter()
                    .any(|&value| predicate.test(encoded_latitude(value), encoded_longitude(value)))
            }
            QueryRelation::Contains => {
                let mut answer: Option<crate::geo::WithinRelation> = None;
                for &value in values {
                    let latitude = decode_latitude(encoded_latitude(value));
                    let longitude = decode_longitude(encoded_longitude(value));
                    for component in &self.components {
                        match component.within_point(longitude, latitude) {
                            crate::geo::WithinRelation::NotWithin => return false,
                            crate::geo::WithinRelation::Disjoint => {}
                            other => answer = Some(other),
                        }
                    }
                }
                answer == Some(crate::geo::WithinRelation::Candidate)
            }
        }
    }
}

impl Query for LatLonDocValuesQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let mut results = Vec::new();
        for doc in 0..reader.max_doc() {
            let values = reader.sorted_numeric_doc_values(doc, &self.field);
            if self.matches_values(&values) {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "{}:{}:geometries({} geometries)",
            self.field,
            relation_name(self.relation),
            self.components.len()
        )
    }
}

impl std::fmt::Debug for LatLonDocValuesQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LatLonDocValuesQuery")
            .field("field", &self.field)
            .field("relation", &self.relation)
            .field("geometry_count", &self.components.len())
            .finish()
    }
}

/// The relation's name, for query descriptions.
fn relation_name(relation: QueryRelation) -> &'static str {
    match relation {
        QueryRelation::Intersects => "Intersects",
        QueryRelation::Within => "Within",
        QueryRelation::Disjoint => "Disjoint",
        QueryRelation::Contains => "Contains",
    }
}

/// Creates a doc-values box query, Lucene's
/// `LatLonDocValuesField.newSlowBoxQuery`.
///
/// Exact `90.0` latitude and `180.0` longitude bounds are rejected as
/// [`MatchNoDocsQuery`], because those values are not representable in the
/// encoding and can therefore never be present.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when a coordinate is out of bounds.
pub fn new_slow_box_query(
    field: impl Into<String>,
    min_latitude: f64,
    max_latitude: f64,
    min_longitude: f64,
    max_longitude: f64,
) -> Result<Box<dyn Query>> {
    if min_latitude == 90.0 {
        return Ok(Box::new(MatchNoDocsQuery));
    }
    let mut min_longitude = min_longitude;
    if min_longitude == 180.0 {
        if max_longitude == 180.0 {
            return Ok(Box::new(MatchNoDocsQuery));
        } else if max_longitude < min_longitude {
            // A dateline-wrapping `encodeLongitudeCeil`.
            min_longitude = -180.0;
        }
    }
    Ok(Box::new(LatLonDocValuesBoxQuery::new(
        field,
        min_latitude,
        max_latitude,
        min_longitude,
        max_longitude,
    )?))
}

/// Creates a doc-values query matching locations within `radius_meters` of a
/// point, Lucene's `LatLonDocValuesField.newSlowDistanceQuery`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the centre is out of bounds or the
/// radius is negative or not finite.
pub fn new_slow_distance_query(
    field: impl Into<String>,
    latitude: f64,
    longitude: f64,
    radius_meters: f64,
) -> Result<Box<dyn Query>> {
    let circle = Circle::new(latitude, longitude, radius_meters)?;
    new_slow_geometry_query(
        field,
        QueryRelation::Intersects,
        &[GeometryRef::Circle(&circle)],
    )
}

/// Creates a doc-values query matching locations inside any of the polygons,
/// Lucene's `LatLonDocValuesField.newSlowPolygonQuery`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when no polygon is given.
pub fn new_slow_polygon_query(
    field: impl Into<String>,
    polygons: &[&crate::geo::Polygon],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<GeometryRef<'_>> = polygons
        .iter()
        .map(|polygon| GeometryRef::Polygon(polygon))
        .collect();
    new_slow_geometry_query(field, QueryRelation::Intersects, &geometries)
}

/// Creates a doc-values query matching locations by their relation to the
/// geometries, Lucene's `LatLonDocValuesField.newSlowGeometryQuery`.
///
/// A single bounding box asked for `INTERSECTS` becomes the cheaper encoded box
/// query, and a `CONTAINS` query over anything but points cannot match and
/// becomes a [`MatchNoDocsQuery`], as in Lucene.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when no geometry is given or the
/// relation/geometry pair is unsupported.
pub fn new_slow_geometry_query(
    field: impl Into<String>,
    relation: QueryRelation,
    geometries: &[GeometryRef<'_>],
) -> Result<Box<dyn Query>> {
    if let [GeometryRef::Rectangle(rectangle)] = geometries
        && relation == QueryRelation::Intersects
    {
        return new_slow_box_query(
            field,
            rectangle.min_lat,
            rectangle.max_lat,
            rectangle.min_lon,
            rectangle.max_lon,
        );
    }
    if relation == QueryRelation::Contains {
        for geometry in geometries {
            if !matches!(geometry, GeometryRef::Point(_)) {
                return Ok(Box::new(MatchNoDocsQuery));
            }
        }
    }
    Ok(Box::new(LatLonDocValuesQuery::new(
        field, relation, geometries,
    )?))
}

/// A sort by distance from a fixed point, Lucene's
/// `LatLonDocValuesField.newDistanceSort`.
///
/// Documents are ordered by the distance from `(latitude, longitude)` to their
/// *closest* stored location; a document without a location sorts last.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the centre is out of bounds.
pub fn new_distance_sort(
    field: impl Into<String>,
    latitude: f64,
    longitude: f64,
) -> Result<SortField> {
    check_latitude(latitude)?;
    check_longitude(longitude)?;
    Ok(SortField::distance(field, latitude, longitude))
}

/// The distance in metres from `(latitude, longitude)` to the closest location
/// a document stores, or `None` when it stores none.
pub(crate) fn closest_distance(
    reader: &crate::index::IndexReader,
    doc: i32,
    field: &str,
    latitude: f64,
    longitude: f64,
) -> Option<f64> {
    let values = reader.sorted_numeric_doc_values(doc, field);
    if values.is_empty() {
        return None;
    }
    let mut best = f64::INFINITY;
    for value in values {
        let doc_latitude = decode_latitude(encoded_latitude(value));
        let doc_longitude = decode_longitude(encoded_longitude(value));
        let key = crate::util::sloppy_math::haversin_sort_key(
            latitude,
            longitude,
            doc_latitude,
            doc_longitude,
        );
        best = best.min(key);
    }
    Some(crate::util::sloppy_math::haversin_meters_from_sort_key(
        best,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_location_round_trips_through_its_packed_value() {
        let value = pack_location(
            encode_latitude(45.0).unwrap(),
            encode_longitude(90.0).unwrap(),
        );
        assert!((decode_latitude(encoded_latitude(value)) - 45.0).abs() < 1e-6);
        assert!((decode_longitude(encoded_longitude(value)) - 90.0).abs() < 1e-6);
    }

    #[test]
    fn the_packed_value_orders_by_latitude_then_longitude() {
        let north = pack_location(
            encode_latitude(10.0).unwrap(),
            encode_longitude(-170.0).unwrap(),
        );
        let south = pack_location(
            encode_latitude(-10.0).unwrap(),
            encode_longitude(170.0).unwrap(),
        );
        assert!(south < north, "south {south} north {north}");
    }

    #[test]
    fn a_box_query_rejects_out_of_bounds_coordinates() {
        assert!(LatLonDocValuesBoxQuery::new("loc", -91.0, 10.0, 0.0, 10.0).is_err());
        assert!(LatLonDocValuesBoxQuery::new("loc", -10.0, 10.0, -181.0, 10.0).is_err());
        assert!(LatLonDocValuesBoxQuery::new("loc", -10.0, 10.0, 0.0, 10.0).is_ok());
    }

    #[test]
    fn the_box_matches_its_encoded_bounds() {
        let query = LatLonDocValuesBoxQuery::new("loc", 0.0, 10.0, 0.0, 10.0).unwrap();
        let inside = pack_location(
            encode_latitude(5.0).unwrap(),
            encode_longitude(5.0).unwrap(),
        );
        let outside = pack_location(
            encode_latitude(20.0).unwrap(),
            encode_longitude(5.0).unwrap(),
        );
        assert!(query.matches_value(inside));
        assert!(!query.matches_value(outside));
    }

    #[test]
    fn a_dateline_box_matches_both_sides() {
        // minLongitude > maxLongitude crosses the dateline.
        let query = LatLonDocValuesBoxQuery::new("loc", -10.0, 10.0, 170.0, -170.0).unwrap();
        let east = pack_location(
            encode_latitude(0.0).unwrap(),
            encode_longitude(175.0).unwrap(),
        );
        let west = pack_location(
            encode_latitude(0.0).unwrap(),
            encode_longitude(-175.0).unwrap(),
        );
        let middle = pack_location(
            encode_latitude(0.0).unwrap(),
            encode_longitude(0.0).unwrap(),
        );
        assert!(query.matches_value(east));
        assert!(query.matches_value(west));
        assert!(!query.matches_value(middle));
    }

    #[test]
    fn a_slow_box_query_rejects_unrepresentable_bounds() {
        assert_eq!(
            new_slow_box_query("loc", 90.0, 90.0, 0.0, 10.0)
                .unwrap()
                .describe(),
            "<no docs>"
        );
        assert_eq!(
            new_slow_box_query("loc", 0.0, 10.0, 180.0, 180.0)
                .unwrap()
                .describe(),
            "<no docs>"
        );
        assert!(new_slow_box_query("loc", 0.0, 10.0, 170.0, -170.0).is_ok());
    }

    #[test]
    fn a_contains_query_over_a_polygon_cannot_match() {
        let polygon = crate::geo::Polygon::new(
            vec![0.0, 0.0, 1.0, 0.0],
            vec![0.0, 1.0, 1.0, 0.0],
            Vec::new(),
        )
        .unwrap();
        let query = new_slow_geometry_query(
            "loc",
            QueryRelation::Contains,
            &[GeometryRef::Polygon(&polygon)],
        )
        .unwrap();
        assert_eq!(query.describe(), "<no docs>");
    }

    #[test]
    fn a_within_query_rejects_lines() {
        let line = crate::geo::Line::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
        assert!(
            new_slow_geometry_query("loc", QueryRelation::Within, &[GeometryRef::Line(&line)])
                .is_err()
        );
    }

    #[test]
    fn a_distance_sort_validates_its_centre() {
        assert!(new_distance_sort("loc", 91.0, 0.0).is_err());
        assert!(new_distance_sort("loc", 0.0, 181.0).is_err());
        assert!(new_distance_sort("loc", 0.0, 0.0).is_ok());
    }

    #[test]
    fn a_distance_query_validates_its_radius() {
        assert!(new_slow_distance_query("loc", 0.0, 0.0, -1.0).is_err());
        assert!(new_slow_distance_query("loc", 0.0, 0.0, f64::INFINITY).is_err());
        assert!(new_slow_distance_query("loc", 0.0, 0.0, 1000.0).is_ok());
    }
}
