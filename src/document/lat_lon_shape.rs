//! Indexable fields for latitude/longitude geometries.
//!
//! Mirrors `org.apache.lucene.document.LatLonShape`. A geometry is tessellated
//! into triangles, and each triangle becomes one [`Field`] holding an encoded
//! triangle (see [`shape_field`]) which is indexed as a seven-dimensional point.
//!
//! Finding the shapes that intersect a region at search time is then a matter of
//! pruning that points index.
//!
//! The doc-value variants of Lucene's factories store the same tessellation as
//! one packed binary doc value instead of a points tree (see
//! [`shape_doc_values`](super::shape_doc_values)); they are the
//! `*_doc_values_field` functions and [`new_slow_doc_values_box_query`].
//!
//! # Queries
//!
//! The query factories mirror Lucene's `LatLonShape.newBoxQuery` and friends,
//! but Lucene's variadic `LatLonGeometry...` argument becomes a slice of
//! [`GeometryRef`], which is also what lets [`new_geometry_query`] recognise the
//! bounding box case that has to be split across the dateline.
//!
//! Lucene answers a bounding-box query with `LatLonShapeBoundingBoxQuery`, a
//! variant that compares the encoded integers directly instead of decoding them
//! to doubles. ruscene routes every geometry, boxes included, through the
//! generic [`LatLonShapeQuery`]: a difference in how the cell relation is
//! computed, not in which documents come back.

use super::field::Field;
use super::shape_doc_values::{self, ShapeDocValues, ShapeDocValuesQuery};
use super::shape_field::{self, DecodedTriangle, QueryRelation, TriangleType};
use super::spatial_query::LatLonShapeQuery;
use crate::error::{Error, Result};
use crate::geo::{
    Circle, LatLonGeometry, Line, MAX_LON_INCL, MIN_LON_INCL, Point, Polygon, Rectangle,
    lat_lon_geometry, tessellate,
};
use crate::geo::{Geometry, encode_latitude, encode_longitude};
use crate::search::{BooleanQuery, ConstantScoreQuery, Occur, Query};

/// One geometry to query with, Lucene's `LatLonGeometry...` argument array.
///
/// Lucene inspects the runtime type of each geometry to pick a query; Rust has
/// no such inspection, so the caller says which geometry it is.
#[derive(Clone, Copy, Debug)]
pub enum GeometryRef<'a> {
    /// A latitude/longitude bounding box.
    Rectangle(&'a Rectangle),
    /// A latitude/longitude point.
    Point(&'a Point),
    /// A linestring.
    Line(&'a Line),
    /// A polygon.
    Polygon(&'a Polygon),
    /// A distance circle.
    Circle(&'a Circle),
}

impl<'a> GeometryRef<'a> {
    /// The geometry as the trait object the component builder takes.
    pub(crate) fn as_geometry(self) -> &'a dyn LatLonGeometry {
        match self {
            GeometryRef::Rectangle(geometry) => geometry,
            GeometryRef::Point(geometry) => geometry,
            GeometryRef::Line(geometry) => geometry,
            GeometryRef::Polygon(geometry) => geometry,
            GeometryRef::Circle(geometry) => geometry,
        }
    }
}

/// Indexable fields for a polygon, Lucene's
/// `LatLonShape.createIndexableFields(String, Polygon, boolean)`.
///
/// Set `check_self_intersections` to have the polygon validated while it is
/// tessellated.
pub fn polygon_indexable_fields(
    name: impl Into<String>,
    polygon: &Polygon,
    check_self_intersections: bool,
) -> Result<Vec<Field>> {
    let name = name.into();
    // The tessellator does the bulk of the indexing work.
    let tessellation = tessellate(polygon, check_self_intersections)?;
    Ok(tessellation
        .iter()
        .map(|triangle| shape_field::triangle_field(name.clone(), triangle))
        .collect())
}

/// Indexable fields for a linestring, Lucene's
/// `LatLonShape.createIndexableFields(String, Line)`.
///
/// Each segment becomes a "flat" triangle whose third vertex repeats the first.
pub fn line_indexable_fields(name: impl Into<String>, line: &Line) -> Result<Vec<Field>> {
    let name = name.into();
    let num_points = line.num_points();
    let mut fields = Vec::with_capacity(num_points.saturating_sub(1));
    for vertex in 0..num_points.saturating_sub(1) {
        let next = vertex + 1;
        fields.push(shape_field::flat_triangle_field(
            name.clone(),
            encode_longitude(line.lon(vertex))?,
            encode_latitude(line.lat(vertex))?,
            encode_longitude(line.lon(next))?,
            encode_latitude(line.lat(next))?,
            encode_longitude(line.lon(vertex))?,
            encode_latitude(line.lat(vertex))?,
        )?);
    }
    Ok(fields)
}

/// Indexable fields for a point, Lucene's
/// `LatLonShape.createIndexableFields(String, double, double)`.
///
/// The result is a single field whose three vertices coincide.
pub fn point_indexable_fields(
    name: impl Into<String>,
    latitude: f64,
    longitude: f64,
) -> Result<Vec<Field>> {
    let x = encode_longitude(longitude)?;
    let y = encode_latitude(latitude)?;
    Ok(vec![shape_field::flat_triangle_field(
        name, x, y, x, y, x, y,
    )?])
}

/// The doc-value field for a polygon, Lucene's
/// `LatLonShape.createDocValueField(String, Polygon, boolean)`.
///
/// Lucene returns a `LatLonShapeDocValuesField`, which is a `Field` that also
/// exposes the centroid and bounding box. ruscene stores the shape and returns
/// the [`Field`] to add; build a [`ShapeDocValues`] from the same tessellation
/// when the centroid or the bounding box is wanted.
pub fn polygon_doc_values_field(
    name: impl Into<String>,
    polygon: &Polygon,
    check_self_intersections: bool,
) -> Result<Field> {
    let name = name.into();
    let tessellation = tessellate(polygon, check_self_intersections)?;
    let components = shape_doc_values::polygon_components(&tessellation);
    let values = ShapeDocValues::lat_lon(&components)?;
    Ok(Field::binary_doc_values(name, values.binary_value()))
}

/// The doc-value field for a linestring, Lucene's
/// `LatLonShape.createDocValueField(String, Line)`.
///
/// Each segment becomes a "flat" component whose third vertex repeats the first.
pub fn line_doc_values_field(name: impl Into<String>, line: &Line) -> Result<Field> {
    let name = name.into();
    let num_points = line.num_points();
    let mut components = Vec::with_capacity(num_points.saturating_sub(1));
    for vertex in 0..num_points.saturating_sub(1) {
        let next = vertex + 1;
        let a_x = encode_longitude(line.lon(vertex))?;
        let a_y = encode_latitude(line.lat(vertex))?;
        let b_x = encode_longitude(line.lon(next))?;
        let b_y = encode_latitude(line.lat(next))?;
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
    let values = ShapeDocValues::lat_lon(&components)?;
    Ok(Field::binary_doc_values(name, values.binary_value()))
}

/// The doc-value field for a point, Lucene's
/// `LatLonShape.createDocValueField(String, double, double)`.
pub fn point_doc_values_field(
    name: impl Into<String>,
    latitude: f64,
    longitude: f64,
) -> Result<Field> {
    let x = encode_longitude(longitude)?;
    let y = encode_latitude(latitude)?;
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
    let values = ShapeDocValues::lat_lon(&components)?;
    Ok(Field::binary_doc_values(name, values.binary_value()))
}

/// The doc-value field for an already packed shape, Lucene's
/// `LatLonShape.createDocValueField(String, BytesRef)`.
pub fn doc_values_field_from_binary(name: impl Into<String>, binary: &[u8]) -> Field {
    Field::binary_doc_values(name, binary)
}

/// Creates a doc-values query matching stored shapes that have `relation` with
/// the bounding box, Lucene's `LatLonShape.newSlowDocValuesBoxQuery`.
pub fn new_slow_doc_values_box_query(
    field: impl Into<String>,
    relation: QueryRelation,
    min_latitude: f64,
    max_latitude: f64,
    min_longitude: f64,
    max_longitude: f64,
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if relation == QueryRelation::Contains && min_longitude > max_longitude {
        let mut builder = BooleanQuery::new();
        builder.add(
            Occur::Must,
            new_slow_doc_values_box_query(
                field.clone(),
                relation,
                min_latitude,
                max_latitude,
                min_longitude,
                MAX_LON_INCL,
            )?,
        );
        builder.add(
            Occur::Must,
            new_slow_doc_values_box_query(
                field,
                relation,
                min_latitude,
                max_latitude,
                MIN_LON_INCL,
                max_longitude,
            )?,
        );
        return Ok(Box::new(builder));
    }
    let rectangle = Rectangle::new(min_latitude, max_latitude, min_longitude, max_longitude)?;
    Ok(Box::new(ShapeDocValuesQuery::lat_lon(
        field,
        relation,
        rectangle.to_component_2d()?,
    )?))
}

/// Rejects the geometry/relation pairs Lucene's shape query cannot answer.
///
/// Lucene's `LatLonShapeQuery.validateGeometries`: a `WITHIN` query has no
/// meaning for a linestring, because a linestring has no interior to be within.
fn validate_geometries(relation: QueryRelation, geometries: &[GeometryRef<'_>]) -> Result<()> {
    if relation == QueryRelation::Within {
        for geometry in geometries {
            if matches!(geometry, GeometryRef::Line(_)) {
                return Err(Error::illegal_argument(format!(
                    "LatLonShapeQuery does not support {relation:?} queries with line geometries"
                )));
            }
        }
    }
    Ok(())
}

/// Creates a query matching indexed shapes that have `relation` with the
/// bounding box, Lucene's `LatLonShape.newBoxQuery`.
///
/// A `CONTAINS` box that crosses the dateline becomes the intersection of the
/// two boxes it is the union of, since no single region describes both halves.
pub fn new_box_query(
    field: impl Into<String>,
    relation: QueryRelation,
    min_latitude: f64,
    max_latitude: f64,
    min_longitude: f64,
    max_longitude: f64,
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if relation == QueryRelation::Contains && min_longitude > max_longitude {
        let mut builder = BooleanQuery::new();
        builder.add(
            Occur::Must,
            new_box_query(
                field.clone(),
                relation,
                min_latitude,
                max_latitude,
                min_longitude,
                MAX_LON_INCL,
            )?,
        );
        builder.add(
            Occur::Must,
            new_box_query(
                field,
                relation,
                min_latitude,
                max_latitude,
                MIN_LON_INCL,
                max_longitude,
            )?,
        );
        return Ok(Box::new(builder));
    }
    let rectangle = Rectangle::new(min_latitude, max_latitude, min_longitude, max_longitude)?;
    Ok(Box::new(LatLonShapeQuery::from_component(
        field,
        relation,
        rectangle.to_component_2d()?,
    )?))
}

/// Creates a query matching indexed shapes that have `relation` with the
/// linestrings, Lucene's `LatLonShape.newLineQuery`.
pub fn new_line_query(
    field: impl Into<String>,
    relation: QueryRelation,
    lines: &[&Line],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<GeometryRef<'_>> =
        lines.iter().map(|line| GeometryRef::Line(line)).collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// polygons, Lucene's `LatLonShape.newPolygonQuery`.
pub fn new_polygon_query(
    field: impl Into<String>,
    relation: QueryRelation,
    polygons: &[&Polygon],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<GeometryRef<'_>> = polygons
        .iter()
        .map(|polygon| GeometryRef::Polygon(polygon))
        .collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// points, Lucene's `LatLonShape.newPointQuery`.
///
/// Each point is a `(latitude, longitude)` pair.
pub fn new_point_query(
    field: impl Into<String>,
    relation: QueryRelation,
    points: &[(f64, f64)],
) -> Result<Box<dyn Query>> {
    let owned: Vec<Point> = points
        .iter()
        .map(|&(latitude, longitude)| Point::new(latitude, longitude))
        .collect::<Result<_>>()?;
    let geometries: Vec<GeometryRef<'_>> = owned.iter().map(GeometryRef::Point).collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// circles, Lucene's `LatLonShape.newDistanceQuery`.
pub fn new_distance_query(
    field: impl Into<String>,
    relation: QueryRelation,
    circles: &[&Circle],
) -> Result<Box<dyn Query>> {
    let geometries: Vec<GeometryRef<'_>> = circles
        .iter()
        .map(|circle| GeometryRef::Circle(circle))
        .collect();
    new_geometry_query(field, relation, &geometries)
}

/// Creates a query matching indexed shapes that have `relation` with the
/// geometries, Lucene's `LatLonShape.newGeometryQuery`.
pub fn new_geometry_query(
    field: impl Into<String>,
    relation: QueryRelation,
    geometries: &[GeometryRef<'_>],
) -> Result<Box<dyn Query>> {
    let field = field.into();
    if geometries.is_empty() {
        return Err(Error::illegal_argument("geometries must not be empty"));
    }
    validate_geometries(relation, geometries)?;

    if let [GeometryRef::Rectangle(rectangle)] = geometries {
        return new_box_query(
            field,
            relation,
            rectangle.min_lat,
            rectangle.max_lat,
            rectangle.min_lon,
            rectangle.max_lon,
        );
    }
    if geometries.len() > 1 && relation == QueryRelation::Contains {
        return contains_geometry_query(&field, geometries);
    }

    let refs: Vec<&dyn LatLonGeometry> = geometries.iter().map(|g| g.as_geometry()).collect();
    Ok(Box::new(LatLonShapeQuery::from_component(
        field,
        relation,
        lat_lon_geometry(&refs)?,
    )?))
}

/// Intersects the `CONTAINS` query of each geometry, Lucene's
/// `LatLonShape.makeContainsGeometryQuery`.
fn contains_geometry_query(field: &str, geometries: &[GeometryRef<'_>]) -> Result<Box<dyn Query>> {
    let mut builder = BooleanQuery::new();
    for geometry in geometries {
        let query = match geometry {
            GeometryRef::Rectangle(rectangle) => new_box_query(
                field,
                QueryRelation::Contains,
                rectangle.min_lat,
                rectangle.max_lat,
                rectangle.min_lon,
                rectangle.max_lon,
            )?,
            other => Box::new(LatLonShapeQuery::from_component(
                field,
                QueryRelation::Contains,
                other.as_geometry().to_component_2d()?,
            )?),
        };
        builder.add(Occur::Must, query);
    }
    Ok(Box::new(ConstantScoreQuery::new(Box::new(builder))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::shape_field::{DecodedTriangle, TriangleType, decode_triangle};
    use crate::util::numeric::int_to_sortable_bytes;

    /// Re-encodes a field's seven dimensions back into the packed bytes.
    fn packed(field: &Field) -> Vec<u8> {
        let mut bytes = Vec::new();
        for part in field.value().split(',') {
            let value: i32 = part.parse().unwrap();
            bytes.extend_from_slice(&int_to_sortable_bytes(value));
        }
        bytes
    }

    fn decoded(field: &Field) -> DecodedTriangle {
        decode_triangle(&packed(field)).unwrap()
    }

    #[test]
    fn a_polygon_becomes_triangles() {
        let polygon = Polygon::new(
            vec![10.0, 40.0, 40.0, 20.0, 10.0],
            vec![30.0, 40.0, 20.0, 10.0, 30.0],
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
    fn a_line_becomes_flat_triangles() {
        let line = Line::new(vec![0.0, 10.0, 20.0], vec![0.0, 5.0, 20.0]).unwrap();
        let fields = line_indexable_fields("shape", &line).unwrap();
        assert_eq!(fields.len(), 2);
        for field in &fields {
            assert!(matches!(decoded(field).triangle_type, TriangleType::Line));
        }
        assert!(decoded(&fields[0]).ab);
    }

    #[test]
    fn a_point_becomes_one_collapsed_field() {
        let fields = point_indexable_fields("shape", 45.0, 90.0).unwrap();
        assert_eq!(fields.len(), 1);
        assert!(matches!(
            decoded(&fields[0]).triangle_type,
            TriangleType::Point
        ));
    }

    #[test]
    fn an_out_of_range_point_is_rejected() {
        assert!(point_indexable_fields("shape", 91.0, 0.0).is_err());
    }
}
