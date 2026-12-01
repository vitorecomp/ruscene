//! Per-document cartesian values, Lucene's `XYDocValuesField`.
//!
//! A [`xy_doc_values_field`] stores an encoded x/y pair in a sorted-numeric doc
//! values column: the upper 32 bits are [`encode`](crate::geo::xy_encoding_utils::encode)
//! of the x and the lower 32 bits the y, so the packed `i64` orders by x first
//! and y second.
//!
//! It is the cartesian sibling of
//! [`lat_lon_doc_values`](super::lat_lon_doc_values), and the differences are
//! the ones the coordinate system forces: there is no dateline to wrap, the
//! distances are euclidean rather than spherical, and the geometry query has no
//! relations — a point is either inside the query region or not, so
//! [`XYDocValuesPointInGeometryQuery`] only asks
//! [`contains`](crate::geo::Component2D::contains).
//!
//! Like the latitude/longitude version these queries verify documents one by
//! one, so Lucene names them "slow" and recommends pairing them with a
//! [`xy_point`](super::xy_point) query in an `IndexOrDocValuesQuery`.

use super::field::Field;
use super::xy_shape::XyGeometryRef;
use crate::error::{Error, Result};
use crate::geo::xy_encoding_utils::{decode, encode};
use crate::geo::{Component2D, XYCircle, XYGeometry, XYPolygon, XYRectangle, xy_geometry};
use crate::search::{IndexSearcher, Query, SortField};

/// Packs an encoded x and y into the `i64` a doc values column stores,
/// Lucene's `XYDocValuesField.setLocationValue`.
///
/// The high 32 bits are the x and the low 32 bits the y.
pub fn pack_location(x_encoded: i32, y_encoded: i32) -> i64 {
    ((x_encoded as i64) << 32) | ((y_encoded as u32) as i64)
}

/// The encoded x in a packed location, Lucene's `value >>> 32`.
pub fn encoded_x(value: i64) -> i32 {
    (value >> 32) as i32
}

/// The encoded y in a packed location, Lucene's `value & 0xFFFFFFFF`.
pub fn encoded_y(value: i64) -> i32 {
    value as i32
}

/// Creates a cartesian doc values field, Lucene's `XYDocValuesField`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when either coordinate is not finite.
pub fn xy_doc_values_field(name: impl Into<String>, x: f32, y: f32) -> Result<Field> {
    let packed = pack_location(encode(x)?, encode(y)?);
    Ok(Field::sorted_numeric(name, packed))
}

/// The euclidean distance from `(x, y)` to the closest location a document
/// stores, or `None` when it stores none.
pub(crate) fn closest_distance(
    reader: &crate::index::IndexReader,
    doc: i32,
    field: &str,
    x: f32,
    y: f32,
) -> Option<f64> {
    let values = reader.sorted_numeric_doc_values(doc, field);
    if values.is_empty() {
        return None;
    }
    let x = f64::from(x);
    let y = f64::from(y);
    let mut best = f64::INFINITY;
    for value in values {
        let doc_x = f64::from(decode(encoded_x(value)));
        let doc_y = f64::from(decode(encoded_y(value)));
        let diff_x = x - doc_x;
        let diff_y = y - doc_y;
        // The square root matters: square distances can compare differently.
        best = best.min((diff_x * diff_x + diff_y * diff_y).sqrt());
    }
    Some(best)
}

/// A query matching doc-values locations inside a geometry, Lucene's
/// `XYDocValuesPointInGeometryQuery`.
///
/// All the geometries are merged into one [`Component2D`] and a document
/// matches when any of its stored locations is inside, so unlike the
/// latitude/longitude query there is no relation to choose and no linestring
/// restriction.
pub struct XYDocValuesPointInGeometryQuery {
    field: String,
    component: Box<dyn Component2D>,
}

impl XYDocValuesPointInGeometryQuery {
    /// Creates a query from the geometries it is measured against, Lucene's
    /// `XYDocValuesPointInGeometryQuery`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when no geometry is given.
    pub fn new(field: impl Into<String>, geometries: &[XyGeometryRef<'_>]) -> Result<Self> {
        if geometries.is_empty() {
            return Err(Error::illegal_argument("geometries must not be empty"));
        }
        let refs: Vec<&dyn XYGeometry> = geometries
            .iter()
            .map(|geometry| geometry.as_geometry())
            .collect();
        Ok(XYDocValuesPointInGeometryQuery {
            field: field.into(),
            component: xy_geometry(&refs)?,
        })
    }

    /// The field the locations are stored in.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// Whether one document's values are inside the geometry.
    fn matches_values(&self, values: &[i64]) -> bool {
        values.iter().any(|&value| {
            self.component.contains(
                f64::from(decode(encoded_x(value))),
                f64::from(decode(encoded_y(value))),
            )
        })
    }
}

impl Query for XYDocValuesPointInGeometryQuery {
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
        format!("{}:geometries", self.field)
    }
}

impl std::fmt::Debug for XYDocValuesPointInGeometryQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XYDocValuesPointInGeometryQuery")
            .field("field", &self.field)
            .finish_non_exhaustive()
    }
}

/// Creates a doc-values query matching locations inside a bounding box,
/// Lucene's `XYDocValuesField.newSlowBoxQuery`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the box is empty or a coordinate is
/// not finite.
pub fn new_slow_box_query(
    field: impl Into<String>,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) -> Result<Box<dyn Query>> {
    let rectangle = XYRectangle::new(min_x, max_x, min_y, max_y)?;
    new_slow_geometry_query(field, &[XyGeometryRef::Rectangle(&rectangle)])
}

/// Creates a doc-values query matching locations within `radius` of a point,
/// Lucene's `XYDocValuesField.newSlowDistanceQuery`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the radius is not positive and
/// finite.
pub fn new_slow_distance_query(
    field: impl Into<String>,
    x: f32,
    y: f32,
    radius: f32,
) -> Result<Box<dyn Query>> {
    let circle = XYCircle::new(x, y, radius)?;
    new_slow_geometry_query(field, &[XyGeometryRef::Circle(&circle)])
}

/// Creates a doc-values query matching locations inside any of the polygons,
/// Lucene's `XYDocValuesField.newSlowPolygonQuery`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when no polygon is given.
pub fn new_slow_polygon_query(
    field: impl Into<String>,
    polygons: &[&XYPolygon],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<XyGeometryRef<'_>> = polygons
        .iter()
        .map(|polygon| XyGeometryRef::Polygon(polygon))
        .collect();
    new_slow_geometry_query(field, &geometries)
}

/// Creates a doc-values query matching locations inside the geometries,
/// Lucene's `XYDocValuesField.newSlowGeometryQuery`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when no geometry is given.
pub fn new_slow_geometry_query(
    field: impl Into<String>,
    geometries: &[XyGeometryRef<'_>],
) -> Result<Box<dyn Query>> {
    Ok(Box::new(XYDocValuesPointInGeometryQuery::new(
        field, geometries,
    )?))
}

/// A sort by distance from a fixed cartesian point, Lucene's
/// `XYDocValuesField.newDistanceSort`.
///
/// Documents are ordered by the euclidean distance from `(x, y)` to their
/// *closest* stored location; a document without a location sorts last.
///
/// As in Lucene, the origin is not validated here — a non-finite coordinate
/// simply orders every document equally far away. The field itself rejects
/// those coordinates when it is built (see [`xy_doc_values_field`]).
pub fn new_distance_sort(field: impl Into<String>, x: f32, y: f32) -> SortField {
    SortField::xy_distance(field, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_location_round_trips_through_its_packed_value() {
        let value = pack_location(encode(3.5).unwrap(), encode(-2.25).unwrap());
        assert_eq!(decode(encoded_x(value)), 3.5);
        assert_eq!(decode(encoded_y(value)), -2.25);
    }

    #[test]
    fn the_packed_value_orders_by_x_then_y() {
        let east = pack_location(encode(10.0).unwrap(), encode(-100.0).unwrap());
        let west = pack_location(encode(-10.0).unwrap(), encode(100.0).unwrap());
        assert!(west < east, "west {west} east {east}");
    }

    #[test]
    fn a_non_finite_coordinate_is_rejected() {
        assert!(xy_doc_values_field("loc", f32::NAN, 0.0).is_err());
        assert!(xy_doc_values_field("loc", 0.0, f32::INFINITY).is_err());
        assert!(xy_doc_values_field("loc", -1.5, 2.5).is_ok());
    }

    #[test]
    fn an_empty_geometry_list_is_rejected() {
        assert!(XYDocValuesPointInGeometryQuery::new("loc", &[]).is_err());
        assert!(new_slow_geometry_query("loc", &[]).is_err());
    }

    #[test]
    fn a_distance_query_validates_its_radius() {
        assert!(new_slow_distance_query("loc", 0.0, 0.0, 0.0).is_err());
        assert!(new_slow_distance_query("loc", 0.0, 0.0, -1.0).is_err());
        assert!(new_slow_distance_query("loc", 0.0, 0.0, 1.0).is_ok());
    }

    #[test]
    fn a_box_query_validates_its_corners() {
        assert!(new_slow_box_query("loc", 1.0, 0.0, 0.0, 1.0).is_err());
        assert!(new_slow_box_query("loc", 0.0, 1.0, 1.0, 0.0).is_err());
        assert!(new_slow_box_query("loc", 0.0, 1.0, 0.0, 1.0).is_ok());
    }
}
