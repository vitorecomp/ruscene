//! Indexable fields for cartesian geometries.
//!
//! Mirrors `org.apache.lucene.document.XYShape`, the unitless cartesian twin of
//! [`LatLonShape`](super::lat_lon_shape). The geometry is tessellated the same
//! way, but the coordinates are floats encoded through
//! [`xy_encoding_utils::encode`](crate::geo::xy_encoding_utils::encode) instead
//! of a latitude/longitude pair.
//!
//! The doc-value variants of Lucene's factories store the same tessellation as
//! one packed binary doc value instead of a points tree (see
//! [`shape_doc_values`](super::shape_doc_values)); they are the
//! `*_doc_values_field` functions and [`new_slow_doc_values_box_query`].
//!
//! # Queries
//!
//! The query factories mirror Lucene's `XYShape.newBoxQuery` and friends, with
//! Lucene's variadic `XYGeometry...` argument becoming a slice of
//! [`XyGeometryRef`]. Unlike [`LatLonShape`](super::lat_lon_shape) there is no
//! bounding-box special case: a cartesian box cannot wrap, so it needs no
//! dateline split.

use super::field::Field;
use super::shape_doc_values::{self, ShapeDocValues, ShapeDocValuesQuery};
use super::shape_field::{self, DecodedTriangle, QueryRelation, TriangleType};
use super::spatial_query::XYShapeQuery;
use crate::error::{Error, Result};
use crate::geo::xy_encoding_utils::encode;
use crate::geo::{
    Geometry, XYCircle, XYGeometry, XYLine, XYPoint, XYPolygon, XYRectangle, tessellate_xy,
    xy_geometry,
};
use crate::search::{BooleanQuery, ConstantScoreQuery, Occur, Query};

/// One cartesian geometry to query with, Lucene's `XYGeometry...` argument
/// array.
#[derive(Clone, Copy, Debug)]
pub enum XyGeometryRef<'a> {
    /// A cartesian bounding box.
    Rectangle(&'a XYRectangle),
    /// A cartesian point.
    Point(&'a XYPoint),
    /// A cartesian linestring.
    Line(&'a XYLine),
    /// A cartesian polygon.
    Polygon(&'a XYPolygon),
    /// A cartesian distance circle.
    Circle(&'a XYCircle),
}

impl<'a> XyGeometryRef<'a> {
    /// The geometry as the trait object the component builder takes.
    pub(crate) fn as_geometry(self) -> &'a dyn XYGeometry {
        match self {
            XyGeometryRef::Rectangle(geometry) => geometry,
            XyGeometryRef::Point(geometry) => geometry,
            XyGeometryRef::Line(geometry) => geometry,
            XyGeometryRef::Polygon(geometry) => geometry,
            XyGeometryRef::Circle(geometry) => geometry,
        }
    }
}

/// Indexable fields for a cartesian polygon, Lucene's
/// `XYShape.createIndexableFields(String, XYPolygon, boolean)`.
pub fn polygon_indexable_fields(
    name: impl Into<String>,
    polygon: &XYPolygon,
    check_self_intersections: bool,
) -> Result<Vec<Field>> {
    let name = name.into();
    let tessellation = tessellate_xy(polygon, check_self_intersections)?;
    Ok(tessellation
        .iter()
        .map(|triangle| shape_field::triangle_field(name.clone(), triangle))
        .collect())
}

/// Indexable fields for a cartesian linestring, Lucene's
/// `XYShape.createIndexableFields(String, XYLine)`.
pub fn line_indexable_fields(name: impl Into<String>, line: &XYLine) -> Result<Vec<Field>> {
    let name = name.into();
    let num_points = line.num_points();
    let mut fields = Vec::with_capacity(num_points.saturating_sub(1));
    for vertex in 0..num_points.saturating_sub(1) {
        let next = vertex + 1;
        fields.push(shape_field::flat_triangle_field(
            name.clone(),
            encode(line.x(vertex))?,
            encode(line.y(vertex))?,
            encode(line.x(next))?,
            encode(line.y(next))?,
            encode(line.x(vertex))?,
            encode(line.y(vertex))?,
        )?);
    }
    Ok(fields)
}

/// Indexable fields for a cartesian point, Lucene's
/// `XYShape.createIndexableFields(String, float, float)`.
pub fn point_indexable_fields(name: impl Into<String>, x: f32, y: f32) -> Result<Vec<Field>> {
    let x = encode(x)?;
    let y = encode(y)?;
    Ok(vec![shape_field::flat_triangle_field(
        name, x, y, x, y, x, y,
    )?])
}

/// The doc-value field for a cartesian polygon, Lucene's
/// `XYShape.createDocValueField(String, XYPolygon, boolean)`.
///
/// Lucene returns an `XYShapeDocValuesField`; ruscene returns the [`Field`] to
/// add, and a [`ShapeDocValues`] built from the same tessellation carries the
/// centroid and bounding box.
pub fn polygon_doc_values_field(
    name: impl Into<String>,
    polygon: &XYPolygon,
    check_self_intersections: bool,
) -> Result<Field> {
    let name = name.into();
    let tessellation = tessellate_xy(polygon, check_self_intersections)?;
    let components = shape_doc_values::polygon_components(&tessellation);
    let values = ShapeDocValues::xy(&components)?;
    Ok(Field::binary_doc_values(name, values.binary_value()))
}

/// The doc-value field for a cartesian linestring, Lucene's
/// `XYShape.createDocValueField(String, XYLine)`.
pub fn line_doc_values_field(name: impl Into<String>, line: &XYLine) -> Result<Field> {
    let name = name.into();
    let num_points = line.num_points();
    let mut components = Vec::with_capacity(num_points.saturating_sub(1));
    for vertex in 0..num_points.saturating_sub(1) {
        let next = vertex + 1;
        let a_x = encode(line.x(vertex))?;
        let a_y = encode(line.y(vertex))?;
        let b_x = encode(line.x(next))?;
        let b_y = encode(line.y(next))?;
        components.push(DecodedTriangle {
            a_x,
            a_y,
            b_x,
            b_y,
            c_x: a_x,
            c_y: a_y,
            ab: true,
            bc: true,
            ca: true,
            triangle_type: TriangleType::Line,
        });
    }
    let values = ShapeDocValues::xy(&components)?;
    Ok(Field::binary_doc_values(name, values.binary_value()))
}

/// The doc-value field for a cartesian point, Lucene's
/// `XYShape.createDocValueField(String, float, float)`.
pub fn point_doc_values_field(name: impl Into<String>, x: f32, y: f32) -> Result<Field> {
    let name = name.into();
    let x = encode(x)?;
    let y = encode(y)?;
    let components = vec![DecodedTriangle {
        a_x: x,
        a_y: y,
        b_x: x,
        b_y: y,
        c_x: x,
        c_y: y,
        ab: true,
        bc: true,
        ca: true,
        triangle_type: TriangleType::Point,
    }];
    let values = ShapeDocValues::xy(&components)?;
    Ok(Field::binary_doc_values(name, values.binary_value()))
}

/// The doc-value field for an already packed shape, Lucene's
/// `XYShape.createDocValueField(String, BytesRef)`.
pub fn doc_values_field_from_binary(name: impl Into<String>, binary: &[u8]) -> Field {
    Field::binary_doc_values(name, binary)
}

/// Creates a doc-values query matching stored shapes that have `relation` with
/// the cartesian bounding box, Lucene's `XYShape.newSlowDocValuesBoxQuery`.
pub fn new_slow_doc_values_box_query(
    field: impl Into<String>,
    relation: QueryRelation,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) -> Result<Box<dyn Query>> {
    let rectangle = XYRectangle::new(min_x, max_x, min_y, max_y)?;
    Ok(Box::new(ShapeDocValuesQuery::xy(
        field,
        relation,
        rectangle.to_component_2d()?,
    )?))
}

/// Creates a query matching indexed shapes that have `relation` with the
/// cartesian bounding box, Lucene's `XYShape.newBoxQuery`.
pub fn new_box_query(
    field: impl Into<String>,
    relation: QueryRelation,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) -> Result<Box<dyn Query>> {
    let rectangle = XYRectangle::new(min_x, max_x, min_y, max_y)?;
    new_geometry_query(field, relation, &[XyGeometryRef::Rectangle(&rectangle)])
}

/// Creates a query matching indexed shapes that have `relation` with the
/// cartesian linestrings, Lucene's `XYShape.newLineQuery`.
pub fn new_line_query(
    field: impl Into<String>,
    relation: QueryRelation,
    lines: &[&XYLine],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<XyGeometryRef<'_>> =
        lines.iter().map(|line| XyGeometryRef::Line(line)).collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// cartesian polygons, Lucene's `XYShape.newPolygonQuery`.
pub fn new_polygon_query(
    field: impl Into<String>,
    relation: QueryRelation,
    polygons: &[&XYPolygon],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<XyGeometryRef<'_>> = polygons
        .iter()
        .map(|polygon| XyGeometryRef::Polygon(polygon))
        .collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// cartesian points, Lucene's `XYShape.newPointQuery`.
///
/// Each point is an `(x, y)` pair.
pub fn new_point_query(
    field: impl Into<String>,
    relation: QueryRelation,
    points: &[(f32, f32)],
) -> Result<Box<dyn Query>> {
    let owned: Vec<XYPoint> = points
        .iter()
        .map(|&(x, y)| XYPoint::new(x, y))
        .collect::<Result<_>>()?;
    let geometries: Vec<XyGeometryRef<'_>> = owned.iter().map(XyGeometryRef::Point).collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// cartesian circles, Lucene's `XYShape.newDistanceQuery`.
pub fn new_distance_query(
    field: impl Into<String>,
    relation: QueryRelation,
    circles: &[&XYCircle],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<XyGeometryRef<'_>> = circles
        .iter()
        .map(|circle| XyGeometryRef::Circle(circle))
        .collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// geometries, Lucene's `XYShape.newGeometryQuery`.
pub fn new_geometry_query(
    field: impl Into<String>,
    relation: QueryRelation,
    geometries: &[XyGeometryRef<'_>],
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if geometries.is_empty() {
        return Err(Error::illegal_argument("geometries must not be empty"));
    }
    if geometries.len() > 1 && relation == QueryRelation::Contains {
        let mut builder = BooleanQuery::new();
        for geometry in geometries {
            let single = new_geometry_query(field.clone(), relation, &[*geometry])?;
            builder.add(Occur::Must, single);
        }
        return Ok(Box::new(ConstantScoreQuery::new(Box::new(builder))));
    }
    let refs: Vec<&dyn XYGeometry> = geometries.iter().map(|g| g.as_geometry()).collect();
    Ok(Box::new(XYShapeQuery::from_component(
        field,
        relation,
        xy_geometry(&refs)?,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::shape_field::{TriangleType, decode_triangle};
    use crate::util::numeric::int_to_sortable_bytes;

    fn decoded(field: &Field) -> crate::document::shape_field::DecodedTriangle {
        let mut bytes = Vec::new();
        for part in field.value().split(',') {
            let value: i32 = part.parse().unwrap();
            bytes.extend_from_slice(&int_to_sortable_bytes(value));
        }
        decode_triangle(&bytes).unwrap()
    }

    #[test]
    fn a_cartesian_polygon_becomes_triangles() {
        let polygon = XYPolygon::new(
            vec![0.0, 10.0, 10.0, 0.0, 0.0],
            vec![0.0, 0.0, 10.0, 10.0, 0.0],
            Vec::new(),
        )
        .unwrap();
        let fields = polygon_indexable_fields("shape", &polygon, true).unwrap();
        assert_eq!(fields.len(), 2);
        for field in &fields {
            assert!(matches!(
                decoded(field).triangle_type,
                TriangleType::Triangle
            ));
        }
    }

    #[test]
    fn a_cartesian_point_collapses() {
        let fields = point_indexable_fields("shape", 1.5, -2.5).unwrap();
        assert_eq!(fields.len(), 1);
        assert!(matches!(
            decoded(&fields[0]).triangle_type,
            TriangleType::Point
        ));
    }
}
