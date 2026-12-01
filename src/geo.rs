//! Geo-spatial geometry and coordinate encoding, Lucene's `org.apache.lucene.geo`.
//!
//! Latitude and longitude are quantized into 32-bit integers whose byte order
//! matches their numeric order ([`geo_encoding_utils`]), so a geometric query
//! becomes a numeric range over a BKD tree. [`geo_utils`] holds the coordinate
//! validation and the spherical-Earth calculations, and [`Rectangle`] the
//! bounding boxes they work with.
//!
//! The shapes themselves — [`Point`], [`Line`], [`Polygon`] and their cartesian
//! counterparts — describe themselves to the points layer as a [`Component2D`],
//! which is what the per-cell relation predicates are built on.
//!
//! The cartesian counterparts, used by the two-dimensional shape fields, are
//! [`xy_encoding_utils`].

pub mod circle;
mod circle_2d;
pub mod component_2d;
pub mod component_tree;
mod edge_tree;
pub mod geo_encoding_utils;
pub mod geo_utils;
pub mod geometry;
pub mod line;
pub mod line_2d;
pub mod point;
pub mod point_2d;
pub mod polygon;
pub mod polygon_2d;
pub mod rectangle;
pub mod rectangle_2d;
pub mod simple_geo_json_polygon_parser;
pub mod simple_wkt_shape_parser;
pub mod tessellator;
pub mod xy_encoding_utils;
pub mod xy_rectangle;

pub use circle::{Circle, XYCircle};
pub use component_2d::{
    Component2D, WithinRelation, contains_point, disjoint, point_in_triangle, within,
};
pub use component_tree::ComponentTree;
pub use geo_encoding_utils::{
    BITS, Component2DPredicate, DistancePredicate, MAX_LON_ENCODED, MIN_LON_ENCODED,
    create_component_predicate, create_distance_predicate, decode_latitude, decode_latitude_bytes,
    decode_longitude, decode_longitude_bytes, encode_latitude, encode_latitude_ceil,
    encode_longitude, encode_longitude_ceil,
};
pub use geo_utils::{
    EARTH_MEAN_RADIUS_METERS, MAX_LAT_INCL, MAX_LAT_RADIANS, MAX_LON_INCL, MAX_LON_RADIANS,
    MIN_LAT_INCL, MIN_LAT_RADIANS, MIN_LON_INCL, MIN_LON_RADIANS, WindingOrder, check_latitude,
    check_longitude, distance_query_sort_key, line_crosses_line, line_crosses_line_with_boundary,
    line_overlap_line, orient, relate,
};
pub use geometry::{Geometry, LatLonGeometry, XYGeometry, lat_lon_geometry, xy_geometry};
pub use line::{Line, XYLine};
pub use line_2d::Line2D;
pub use point::{Point, XYPoint};
pub use point_2d::Point2D;
pub use polygon::{Polygon, XYPolygon};
pub use polygon_2d::Polygon2D;
pub use rectangle::Rectangle;
pub use rectangle_2d::Rectangle2D;
pub use simple_geo_json_polygon_parser::SimpleGeoJsonPolygonParser;
pub use simple_wkt_shape_parser::{
    ShapeType, WktShape, parse as parse_wkt, parse_expected_type as parse_wkt_expected,
};
pub use tessellator::{
    Monitor, Triangle, lines_intersect, tessellate, tessellate_with_monitor, tessellate_xy,
    tessellate_xy_with_monitor,
};
pub use xy_encoding_utils::{MAX_VAL_INCL, MIN_VAL_INCL};
pub use xy_rectangle::XYRectangle;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Relation;

    #[test]
    fn a_rectangle_component_relates_to_a_box() {
        let box_ = Rectangle::new(0.0, 1.0, 0.0, 1.0).unwrap();
        let component = box_.to_component_2d().unwrap();

        assert!(component.contains(0.5, 0.5));
        assert!(!component.contains(2.0, 0.5));
        assert_eq!(
            component.relate(2.0, 3.0, 2.0, 3.0),
            Relation::CellOutsideQuery
        );
        assert_eq!(
            component.relate(0.4, 0.6, 0.4, 0.6),
            Relation::CellInsideQuery
        );
        assert_eq!(
            component.relate(-1.0, 0.5, -1.0, 0.5),
            Relation::CellCrossesQuery
        );
    }

    #[test]
    fn a_dateline_rectangle_becomes_two_components() {
        let box_ = Rectangle::new(0.0, 1.0, 179.0, -179.0).unwrap();
        assert!(box_.crosses_dateline());
        let component = box_.to_component_2d().unwrap();

        // Each side of the dateline is covered; the gap between is not.
        assert!(component.contains(179.5, 0.5));
        assert!(component.contains(-179.5, 0.5));
        assert!(!component.contains(0.0, 0.5));
    }

    #[test]
    fn a_polygon_component_knows_its_holes() {
        let shell_lats = vec![0.0, 0.0, 4.0, 4.0, 0.0];
        let shell_lons = vec![0.0, 4.0, 4.0, 0.0, 0.0];
        let hole_lats = vec![1.0, 1.0, 3.0, 3.0, 1.0];
        let hole_lons = vec![1.0, 3.0, 3.0, 1.0, 1.0];
        let hole = Polygon::new(hole_lats, hole_lons, Vec::new()).unwrap();
        let shell = Polygon::new(shell_lats, shell_lons, vec![hole]).unwrap();
        let component = shell.to_component_2d().unwrap();

        // Longitude is X, latitude is Y.
        assert!(component.contains(0.5, 2.0));
        assert!(!component.contains(2.0, 2.0), "inside the hole");
        assert!(!component.contains(5.0, 2.0), "outside the shell");
    }

    #[test]
    fn a_line_component_relates_to_a_box() {
        let line = Line::new(vec![0.0, 0.0], vec![0.0, 1.0]).unwrap();
        let component = line.to_component_2d().unwrap();

        assert!(component.contains(0.5, 0.0));
        assert!(!component.contains(0.5, 0.1));
        assert_eq!(
            component.relate(0.4, 0.6, -0.5, 0.5),
            Relation::CellCrossesQuery
        );
        assert_eq!(
            component.relate(0.4, 0.6, 2.0, 3.0),
            Relation::CellOutsideQuery
        );
    }

    #[test]
    fn a_component_tree_combines_two_rectangles() {
        let first = Rectangle::new(0.0, 1.0, 0.0, 1.0).unwrap();
        let second = Rectangle::new(2.0, 3.0, 2.0, 3.0).unwrap();
        let geometries: [&dyn LatLonGeometry; 2] = [&first, &second];
        let component = lat_lon_geometry(&geometries).unwrap();

        assert!(component.contains(0.5, 0.5));
        assert!(component.contains(2.5, 2.5));
        assert!(!component.contains(1.5, 1.5));

        // The root's bounding box covers both components (the upper bounds sit
        // just inside the requested coordinate, because of quantization).
        assert!(component.min_y() <= 0.0);
        assert!(component.max_y() > 2.9);
        assert!(component.max_x() > 2.9);
    }

    #[test]
    fn a_polygon_component_contains_a_triangle() {
        let shell_lats = vec![0.0, 0.0, 10.0, 10.0, 0.0];
        let shell_lons = vec![0.0, 10.0, 10.0, 0.0, 0.0];
        let component = Polygon::new(shell_lats, shell_lons, Vec::new())
            .unwrap()
            .to_component_2d()
            .unwrap();

        // A triangle wholly inside the shell.
        assert!(component.contains_triangle(0.0, 10.0, 0.0, 10.0, 2.0, 2.0, 3.0, 2.0, 2.0, 3.0));
        // A triangle poking outside is not contained, but it still intersects.
        assert!(!component.contains_triangle(0.0, 10.0, 0.0, 10.0, -1.0, 2.0, 3.0, 2.0, 2.0, 3.0));
        assert!(component.intersects_triangle(0.0, 10.0, 0.0, 10.0, -1.0, 2.0, 3.0, 2.0, 2.0, 3.0));
        // A triangle wholly outside.
        assert!(
            !component
                .intersects_triangle(0.0, 10.0, 0.0, 10.0, 12.0, 12.0, 13.0, 12.0, 12.0, 13.0)
        );
    }

    #[test]
    fn a_hole_blocks_a_triangle() {
        let shell_lats = vec![0.0, 0.0, 10.0, 10.0, 0.0];
        let shell_lons = vec![0.0, 10.0, 10.0, 0.0, 0.0];
        let hole_lats = vec![4.0, 4.0, 6.0, 6.0, 4.0];
        let hole_lons = vec![4.0, 6.0, 6.0, 4.0, 4.0];
        let hole = Polygon::new(hole_lats, hole_lons, Vec::new()).unwrap();
        let shell = Polygon::new(shell_lats, shell_lons, vec![hole]).unwrap();
        let component = shell.to_component_2d().unwrap();

        // A triangle that lives entirely inside the hole is contained by the
        // hole, so it does not intersect the polygon.
        assert!(!component.intersects_triangle(0.0, 10.0, 0.0, 10.0, 4.5, 4.5, 5.5, 4.5, 4.5, 5.5));
    }

    #[test]
    fn the_within_relations_are_reported() {
        let box_ = Rectangle::new(0.0, 1.0, 0.0, 1.0).unwrap();
        let component = box_.to_component_2d().unwrap();

        // A point inside a containing shape is NOTWITHIN.
        assert_eq!(component.within_point(0.5, 0.5), WithinRelation::NotWithin);
        assert_eq!(component.within_point(5.0, 5.0), WithinRelation::Disjoint);

        // A line crossing the shape is NOTWITHIN when the edge is owned.
        assert_eq!(
            component.within_line(-1.0, 2.0, -1.0, 2.0, -1.0, 0.5, true, 2.0, 0.5),
            WithinRelation::NotWithin
        );
    }

    #[test]
    fn a_cartesian_shape_builds_a_component() {
        let rect = XYRectangle::new(0.0, 1.0, 0.0, 1.0).unwrap();
        let component = rect.to_component_2d().unwrap();
        assert!(component.contains(0.5, 0.5));
        assert!(!component.contains(-0.5, 0.5));

        let poly = XYPolygon::new(
            vec![0.0, 0.0, 4.0, 4.0, 0.0],
            vec![0.0, 4.0, 4.0, 0.0, 0.0],
            Vec::new(),
        )
        .unwrap();
        let component = poly.to_component_2d().unwrap();
        assert!(component.contains(2.0, 2.0));
        assert!(!component.contains(5.0, 2.0));
    }

    #[test]
    fn a_component_predicate_matches_the_component() {
        use crate::geo::{create_component_predicate, encode_latitude, encode_longitude};

        let shell_lats = vec![0.0, 0.0, 4.0, 4.0, 0.0];
        let shell_lons = vec![0.0, 4.0, 4.0, 0.0, 0.0];
        let component = Polygon::new(shell_lats, shell_lons, Vec::new())
            .unwrap()
            .to_component_2d()
            .unwrap();
        let predicate = create_component_predicate(component).unwrap();

        let inside = (
            encode_latitude(2.0).unwrap(),
            encode_longitude(2.0).unwrap(),
        );
        let outside = (
            encode_latitude(6.0).unwrap(),
            encode_longitude(6.0).unwrap(),
        );
        assert!(predicate.test(inside.0, inside.1));
        assert!(!predicate.test(outside.0, outside.1));
    }
}
