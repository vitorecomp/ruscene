//! Indexable fields for cartesian geometries.
//!
//! Mirrors `org.apache.lucene.document.XYShape`, the unitless cartesian twin of
//! [`LatLonShape`](super::lat_lon_shape). The geometry is tessellated the same
//! way, but the coordinates are floats encoded through
//! [`xy_encoding_utils::encode`](crate::geo::xy_encoding_utils::encode) instead
//! of a latitude/longitude pair.
//!
//! The doc-value variants of Lucene's factories — `createDocValueField` and the
//! `XYShapeDocValues` it builds — are not ported yet.

use super::field::Field;
use super::shape_field;
use crate::error::Result;
use crate::geo::xy_encoding_utils::encode;
use crate::geo::{XYLine, XYPolygon, tessellate_xy};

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
