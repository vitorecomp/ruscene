//! An indexed cartesian point field and the query that finds it.
//!
//! Mirrors `org.apache.lucene.document.XYPointField`. A point is indexed as a
//! two-dimensional points field holding the quantized x and y, and is found by
//! walking that points tree with a cartesian geometry. A cartesian point cannot
//! cross a dateline and has no distance in meters, so unlike
//! [`lat_lon_point`](super::lat_lon_point) there is no box split and the circle
//! is a plain cartesian one.
//!
//! The doc-value variant of Lucene's field — `XYDocValuesField` and the
//! distance sort it drives — lives in
//! [`xy_doc_values`](super::xy_doc_values).

use super::field::Field;
use super::spatial_query::XYPointInGeometryQuery;
use super::xy_shape::XyGeometryRef;
use crate::error::{Error, Result};
use crate::geo::{XYCircle, XYGeometry, XYPolygon, XYRectangle, xy_geometry};
use crate::search::Query;

/// The number of bytes each of a point's two dimensions takes up,
/// Lucene's `XYPointField.BYTES`.
pub const BYTES: usize = 4;

/// Indexable fields for a cartesian point, Lucene's
/// `XYPointField(String, float, float)`.
///
/// The result is a single two-dimensional points field; it is the same field
/// [`Field::xy_point`] builds.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when either coordinate is not finite.
pub fn point_indexable_fields(name: impl Into<String>, x: f32, y: f32) -> Result<Vec<Field>> {
    Ok(vec![Field::xy_point(name, x, y)?])
}

/// Creates a query matching points inside a bounding box,
/// Lucene's `XYPointField.newBoxQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the box is empty or a
/// coordinate is not finite.
pub fn new_box_query(
    field: impl Into<String>,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) -> Result<Box<dyn Query>> {
    let rectangle = XYRectangle::new(min_x, max_x, min_y, max_y)?;
    new_geometry_query(field, &[XyGeometryRef::Rectangle(&rectangle)])
}

/// Creates a query matching points within a radius of a location,
/// Lucene's `XYPointField.newDistanceQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the centre is not finite or the
/// radius is not positive.
pub fn new_distance_query(
    field: impl Into<String>,
    x: f32,
    y: f32,
    radius: f32,
) -> Result<Box<dyn Query>> {
    let circle = XYCircle::new(x, y, radius)?;
    new_geometry_query(field, &[XyGeometryRef::Circle(&circle)])
}

/// Creates a query matching points inside the polygons,
/// Lucene's `XYPointField.newPolygonQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the polygon list is empty.
pub fn new_polygon_query(
    field: impl Into<String>,
    polygons: &[&XYPolygon],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<XyGeometryRef<'_>> = polygons
        .iter()
        .map(|polygon| XyGeometryRef::Polygon(polygon))
        .collect();
    new_geometry_query(field, &geometries)
}

/// Creates a query matching points inside the geometries,
/// Lucene's `XYPointField.newGeometryQuery`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when the geometry list is empty.
pub fn new_geometry_query(
    field: impl Into<String>,
    geometries: &[XyGeometryRef<'_>],
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if geometries.is_empty() {
        return Err(Error::illegal_argument("geometries must not be empty"));
    }
    let refs: Vec<&dyn XYGeometry> = geometries
        .iter()
        .map(|geometry| geometry.as_geometry())
        .collect();
    Ok(Box::new(XYPointInGeometryQuery::from_component(
        field,
        xy_geometry(&refs)?,
    )?))
}
