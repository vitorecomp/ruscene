//! The triangle encoding shared by the shape fields.
//!
//! Mirrors `org.apache.lucene.document.ShapeField`. [`LatLonShape`] and
//! [`XYShape`] tessellate a geometry into triangles, and every triangle becomes
//! one seven-dimensional points field. Four of the dimensions are the
//! triangle's bounding box, two are an extra vertex, and the last is a small
//! bit field that says how to rebuild the full triangle from those five points.
//!
//! Both sides quantize the coordinates to 32-bit integers first, so the
//! encoding is pure integer arithmetic and byte-for-byte reproducible from the
//! original doubles.
//!
//! [`LatLonShape`]: super::lat_lon_shape
//! [`XYShape`]: super::xy_shape

use crate::error::{Error, Result};
use crate::geo::Triangle;
use crate::geo::orient;
use crate::util::numeric::{int_to_sortable_bytes, sortable_bytes_to_int};

use super::field::Field;
use super::field_type::FieldType;

/// Bytes per encoded coordinate, Lucene's `ShapeField.BYTES`.
pub const BYTES: usize = 4;

/// Number of dimensions in an encoded triangle.
pub const DIMENSIONS: usize = 7;

/// Length in bytes of one encoded triangle.
pub const ENCODED_LENGTH: usize = DIMENSIONS * BYTES;

/// The eight ways a triangle's five stored points map back to three vertices.
const MINY_MINX_MAXY_MAXX_Y_X: i32 = 0;
const MINY_MINX_Y_X_MAXY_MAXX: i32 = 1;
const MAXY_MINX_Y_X_MINY_MAXX: i32 = 2;
const MAXY_MINX_MINY_MAXX_Y_X: i32 = 3;
const Y_MINX_MINY_X_MAXY_MAXX: i32 = 4;
const Y_MINX_MINY_MAXX_MAXY_X: i32 = 5;
const MAXY_MINX_MINY_X_Y_MAXX: i32 = 6;
const MINY_MINX_Y_MAXX_MAXY_X: i32 = 7;

/// How a query relates to an indexed shape, Lucene's `ShapeField.QueryRelation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryRelation {
    /// The shape and the query region overlap.
    Intersects,
    /// The shape is fully inside the query region.
    Within,
    /// The shape and the query region do not touch.
    Disjoint,
    /// The shape fully contains the query region.
    Contains,
}

/// The kind of geometry an encoded triangle turns back into,
/// Lucene's `DecodedTriangle.TYPE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriangleType {
    /// All three vertices coincide.
    Point,
    /// Two of the three vertices coincide.
    Line,
    /// The three vertices are distinct.
    Triangle,
}

/// A triangle read back from its encoded form,
/// Lucene's `ShapeField.DecodedTriangle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedTriangle {
    /// x of the first vertex.
    pub a_x: i32,
    /// y of the first vertex.
    pub a_y: i32,
    /// x of the second vertex.
    pub b_x: i32,
    /// y of the second vertex.
    pub b_y: i32,
    /// x of the third vertex.
    pub c_x: i32,
    /// y of the third vertex.
    pub c_y: i32,
    /// Whether the `a`–`b` edge came from the original shape.
    pub ab: bool,
    /// Whether the `b`–`c` edge came from the original shape.
    pub bc: bool,
    /// Whether the `c`–`a` edge came from the original shape.
    pub ca: bool,
    /// The geometry the three vertices describe.
    pub triangle_type: TriangleType,
}

/// Encodes a triangle into its seven stored integers,
/// Lucene's `ShapeField.encodeTriangle`.
///
/// The vertices are given as `(y, x)` pairs — y first, matching Lucene. The
/// result is `[minY, minX, maxY, maxX, y, x, bits]`, ready to be written as a
/// seven-dimensional point (see [`Field::with_type`] and [`FieldType::shape`]).
///
/// The triangle is rotated so that the westernmost vertex comes first and then,
/// if it is clockwise, flipped to counter-clockwise, which limits the
/// reconstruction to the eight cases the bit field can name.
///
/// Returns an error if the rotated triangle matches none of those cases, which
/// Lucene also rejects.
#[expect(clippy::too_many_arguments)]
pub fn encode_triangle(
    mut a_y: i32,
    mut a_x: i32,
    mut ab: bool,
    mut b_y: i32,
    mut b_x: i32,
    mut bc: bool,
    mut c_y: i32,
    mut c_x: i32,
    mut ca: bool,
) -> Result<[i32; DIMENSIONS]> {
    // Rotate the edges so that minX leads.
    if b_x < a_x || c_x < a_x {
        let temp_x = a_x;
        let temp_y = a_y;
        let temp_bool = ab;
        if b_x < c_x {
            a_x = b_x;
            a_y = b_y;
            ab = bc;
            b_x = c_x;
            b_y = c_y;
            bc = ca;
            c_x = temp_x;
            c_y = temp_y;
            ca = temp_bool;
        } else {
            a_x = c_x;
            a_y = c_y;
            ab = ca;
            c_x = b_x;
            c_y = b_y;
            ca = bc;
            b_x = temp_x;
            b_y = temp_y;
            bc = temp_bool;
        }
    } else if a_x == b_x && a_x == c_x {
        // Degenerate: all three share a longitude, so `a` must not be the one
        // in the middle of the y span.
        if b_y < a_y || c_y < a_y {
            let temp_x = a_x;
            let temp_y = a_y;
            let temp_bool = ab;
            if b_y < c_y {
                a_x = b_x;
                a_y = b_y;
                ab = bc;
                b_x = c_x;
                b_y = c_y;
                bc = ca;
                c_x = temp_x;
                c_y = temp_y;
                ca = temp_bool;
            } else {
                a_x = c_x;
                a_y = c_y;
                ab = ca;
                c_x = b_x;
                c_y = b_y;
                ca = bc;
                b_x = temp_x;
                b_y = temp_y;
                bc = temp_bool;
            }
        }
    }

    // Change orientation if clockwise.
    if orient(
        f64::from(a_x),
        f64::from(a_y),
        f64::from(b_x),
        f64::from(b_y),
        f64::from(c_x),
        f64::from(c_y),
    ) == -1
    {
        let temp_x = b_x;
        let temp_y = b_y;
        let temp_bool = ab;
        // `a` does not change, and `ab` becomes `bc`.
        ab = bc;
        b_x = c_x;
        b_y = c_y;
        // `bc` does not change, and `ca` becomes the old `ab`.
        c_x = temp_x;
        c_y = temp_y;
        ca = temp_bool;
    }

    let min_x = a_x;
    let min_y = a_y.min(b_y).min(c_y);
    let max_x = a_x.max(b_x).max(c_x);
    let max_y = a_y.max(b_y).max(c_y);

    let (mut bits, x, y) = if min_y == a_y {
        if max_y == b_y && max_x == b_x {
            (MINY_MINX_MAXY_MAXX_Y_X, c_x, c_y)
        } else if max_y == c_y && max_x == c_x {
            (MINY_MINX_Y_X_MAXY_MAXX, b_x, b_y)
        } else {
            (MINY_MINX_Y_MAXX_MAXY_X, c_x, b_y)
        }
    } else if max_y == a_y {
        if min_y == b_y && max_x == b_x {
            (MAXY_MINX_MINY_MAXX_Y_X, c_x, c_y)
        } else if min_y == c_y && max_x == c_x {
            (MAXY_MINX_Y_X_MINY_MAXX, b_x, b_y)
        } else {
            (MAXY_MINX_MINY_X_Y_MAXX, b_x, c_y)
        }
    } else if max_x == b_x && min_y == b_y {
        (Y_MINX_MINY_MAXX_MAXY_X, c_x, a_y)
    } else if max_x == c_x && max_y == c_y {
        (Y_MINX_MINY_X_MAXY_MAXX, b_x, a_y)
    } else {
        return Err(Error::illegal_argument(
            "Could not encode the provided triangle".to_string(),
        ));
    };
    if ab {
        bits |= 1 << 3;
    }
    if bc {
        bits |= 1 << 4;
    }
    if ca {
        bits |= 1 << 5;
    }

    Ok([min_y, min_x, max_y, max_x, y, x, bits])
}

/// Writes an encoded triangle as the sortable bytes Lucene stores,
/// the byte form of [`encode_triangle`].
pub fn encode_triangle_bytes(encoded: &[i32; DIMENSIONS]) -> [u8; ENCODED_LENGTH] {
    let mut bytes = [0u8; ENCODED_LENGTH];
    for (dimension, value) in encoded.iter().enumerate() {
        bytes[dimension * BYTES..(dimension + 1) * BYTES]
            .copy_from_slice(&int_to_sortable_bytes(*value));
    }
    bytes
}

/// Decodes a triangle written by [`encode_triangle`],
/// Lucene's `ShapeField.decodeTriangle`.
///
/// The triangle is oriented counter-clockwise, as it was when encoded, and its
/// type is resolved by [`resolve_triangle_type`].
///
/// Returns an error when `bytes` is not exactly [`ENCODED_LENGTH`] long or when
/// the bit field names no known reconstruction.
pub fn decode_triangle(bytes: &[u8]) -> Result<DecodedTriangle> {
    if bytes.len() != ENCODED_LENGTH {
        return Err(Error::illegal_argument(format!(
            "encoded triangle must be {ENCODED_LENGTH} bytes, got {}",
            bytes.len()
        )));
    }
    let bits = sortable_bytes_to_int(&bytes[6 * BYTES..]);
    let code = bits & 0b111;
    let dim = |index: usize| sortable_bytes_to_int(&bytes[index * BYTES..]);
    let (a_y, a_x, b_y, b_x, c_y, c_x) = match code {
        MINY_MINX_MAXY_MAXX_Y_X => (dim(0), dim(1), dim(2), dim(3), dim(4), dim(5)),
        MINY_MINX_Y_X_MAXY_MAXX => (dim(0), dim(1), dim(4), dim(5), dim(2), dim(3)),
        MAXY_MINX_Y_X_MINY_MAXX => (dim(2), dim(1), dim(4), dim(5), dim(0), dim(3)),
        MAXY_MINX_MINY_MAXX_Y_X => (dim(2), dim(1), dim(0), dim(3), dim(4), dim(5)),
        Y_MINX_MINY_X_MAXY_MAXX => (dim(4), dim(1), dim(0), dim(5), dim(2), dim(3)),
        Y_MINX_MINY_MAXX_MAXY_X => (dim(4), dim(1), dim(0), dim(3), dim(2), dim(5)),
        MAXY_MINX_MINY_X_Y_MAXX => (dim(2), dim(1), dim(0), dim(5), dim(4), dim(3)),
        MINY_MINX_Y_MAXX_MAXY_X => (dim(0), dim(1), dim(4), dim(3), dim(2), dim(5)),
        _ => {
            return Err(Error::illegal_argument(
                "Could not decode the provided triangle".to_string(),
            ));
        }
    };
    debug_assert!(
        orient(
            f64::from(a_x),
            f64::from(a_y),
            f64::from(b_x),
            f64::from(b_y),
            f64::from(c_x),
            f64::from(c_y),
        ) >= 0
    );

    let mut triangle = DecodedTriangle {
        a_x,
        a_y,
        b_x,
        b_y,
        c_x,
        c_y,
        ab: bits & (1 << 3) == 1 << 3,
        bc: bits & (1 << 4) == 1 << 4,
        ca: bits & (1 << 5) == 1 << 5,
        triangle_type: TriangleType::Triangle,
    };
    resolve_triangle_type(&mut triangle);
    Ok(triangle)
}

/// Collapses degenerate vertices and records what the triangle became,
/// Lucene's `ShapeField.resolveTriangleType`.
///
/// When two vertices coincide the duplicate is dropped, the two edges that met
/// there are merged into one, and the remaining vertices are renumbered so the
/// geometry is described as a point or a line instead of a flat triangle.
pub fn resolve_triangle_type(triangle: &mut DecodedTriangle) {
    if triangle.a_x == triangle.b_x && triangle.a_y == triangle.b_y {
        if triangle.a_x == triangle.c_x && triangle.a_y == triangle.c_y {
            triangle.triangle_type = TriangleType::Point;
        } else {
            // `a` and `b` coincide: drop `ab`, merge `bc` and `ca`.
            triangle.ab = triangle.bc | triangle.ca;
            triangle.b_x = triangle.c_x;
            triangle.b_y = triangle.c_y;
            triangle.c_x = triangle.a_x;
            triangle.c_y = triangle.a_y;
            triangle.triangle_type = TriangleType::Line;
        }
    } else if triangle.a_x == triangle.c_x && triangle.a_y == triangle.c_y {
        // `a` and `c` coincide: drop `ca`, merge `ab` and `bc`.
        triangle.ab |= triangle.bc;
        triangle.triangle_type = TriangleType::Line;
    } else if triangle.b_x == triangle.c_x && triangle.b_y == triangle.c_y {
        // `b` and `c` coincide: drop `bc`, merge `ab` and `ca`.
        triangle.ab |= triangle.ca;
        triangle.c_x = triangle.a_x;
        triangle.c_y = triangle.a_y;
        triangle.triangle_type = TriangleType::Line;
    } else {
        triangle.triangle_type = TriangleType::Triangle;
    }
}

/// Turns a tessellated [`Triangle`] into its indexable field,
/// Lucene's `ShapeField.Triangle(String, Tessellator.Triangle)`.
pub fn triangle_field(name: impl Into<String>, triangle: &Triangle) -> Field {
    triangle_field_encoded(
        name,
        triangle.encoded_x(0),
        triangle.encoded_y(0),
        triangle.is_edge_from_polygon(0),
        triangle.encoded_x(1),
        triangle.encoded_y(1),
        triangle.is_edge_from_polygon(1),
        triangle.encoded_x(2),
        triangle.encoded_y(2),
        triangle.is_edge_from_polygon(2),
    )
    .expect("a tessellated triangle is always encodable")
}

/// Builds the indexable field for a triangle from its encoded vertices,
/// Lucene's `ShapeField.Triangle(String, int, int, int, int, int, int)`.
#[expect(clippy::too_many_arguments)]
pub fn triangle_field_encoded(
    name: impl Into<String>,
    a_x: i32,
    a_y: i32,
    ab: bool,
    b_x: i32,
    b_y: i32,
    bc: bool,
    c_x: i32,
    c_y: i32,
    ca: bool,
) -> Result<Field> {
    let encoded = encode_triangle(a_y, a_x, ab, b_y, b_x, bc, c_y, c_x, ca)?;
    Ok(Field::with_type(
        name,
        triangle_value(&encoded),
        FieldType::shape(),
    ))
}

/// Builds the indexable field for a point or a line given as three encoded
/// vertices whose edges all come from the shape.
///
/// Lucene reaches this through its all-edges-true `Triangle` constructor, which
/// [`LatLonShape`](super::lat_lon_shape) and [`XYShape`](super::xy_shape) use for
/// points and for the "flat" triangles of a linestring.
pub fn flat_triangle_field(
    name: impl Into<String>,
    a_x: i32,
    a_y: i32,
    b_x: i32,
    b_y: i32,
    c_x: i32,
    c_y: i32,
) -> Result<Field> {
    triangle_field_encoded(name, a_x, a_y, true, b_x, b_y, true, c_x, c_y, true)
}

/// Renders an encoded triangle as the comma-joined dimensions a points field
/// carries.
fn triangle_value(encoded: &[i32; DIMENSIONS]) -> String {
    let mut value = String::with_capacity(DIMENSIONS * 8);
    for (dimension, part) in encoded.iter().enumerate() {
        if dimension > 0 {
            value.push(',');
        }
        value.push_str(&part.to_string());
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_round_trips_through_its_encoding() {
        let encoded = encode_triangle(10, 20, true, 40, 30, true, 25, 50, true).unwrap();
        let bytes = encode_triangle_bytes(&encoded);
        let decoded = decode_triangle(&bytes).unwrap();

        assert_eq!(decoded.triangle_type, TriangleType::Triangle);
        let vertices = [
            (decoded.a_x, decoded.a_y),
            (decoded.b_x, decoded.b_y),
            (decoded.c_x, decoded.c_y),
        ];
        for vertex in [(20, 10), (30, 40), (50, 25)] {
            assert!(
                vertices.contains(&vertex),
                "missing {vertex:?} in {vertices:?}"
            );
        }
        assert!(decoded.ab && decoded.bc && decoded.ca);
    }

    #[test]
    fn a_degenerate_triangle_collapses_to_a_point() {
        let encoded = encode_triangle(5, 5, true, 5, 5, true, 5, 5, true).unwrap();
        let decoded = decode_triangle(&encode_triangle_bytes(&encoded)).unwrap();
        assert_eq!(decoded.triangle_type, TriangleType::Point);
    }

    #[test]
    fn a_flat_triangle_collapses_to_a_line() {
        // `a` and `c` coincide, so the `ca` edge merges into `ab`.
        let encoded = encode_triangle(0, 0, true, 10, 10, true, 0, 0, true).unwrap();
        let decoded = decode_triangle(&encode_triangle_bytes(&encoded)).unwrap();
        assert_eq!(decoded.triangle_type, TriangleType::Line);
    }

    #[test]
    fn decoding_rejects_a_wrong_length() {
        assert!(decode_triangle(&[0u8; 3]).is_err());
    }

    #[test]
    fn an_indexable_field_carries_seven_dimensions() {
        let field = flat_triangle_field("shape", 1, 2, 3, 4, 5, 6).unwrap();
        let field_type = field.field_type();
        assert_eq!(field_type.point_num_dims(), DIMENSIONS);
        assert_eq!(field_type.point_bytes_per_dim(), BYTES);
        assert_eq!(field.value().split(',').count(), DIMENSIONS);
    }
}
