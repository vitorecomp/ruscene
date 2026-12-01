//! Indexable fields for latitude/longitude geometries.
//!
//! Mirrors `org.apache.lucene.document.LatLonShape`. A geometry is tessellated
//! into triangles, and each triangle becomes one [`Field`] holding an encoded
//! triangle (see [`shape_field`]) which is indexed as a seven-dimensional point.
//!
//! Finding the shapes that intersect a region at search time is then a matter of
//! pruning that points index.
//!
//! The doc-value variants of Lucene's factories — `createDocValueField` and the
//! `LatLonShapeDocValues` it builds — are not ported yet.

use super::field::Field;
use super::shape_field;
use crate::error::Result;
use crate::geo::{Line, Polygon, encode_latitude, encode_longitude, tessellate};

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
