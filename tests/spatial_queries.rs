//! Shape and point queries answered against a real index, end to end.
//!
//! These complement the Java oracle (`tools/document/spatial_query_oracle.sh`):
//! that one checks the hit sets of many shapes, points and relations against
//! Lucene's own answers, while these check the plumbing the oracle cannot reach
//! — a deleted document, more than one segment, and the `CONTAINS` intersection
//! that only a multi-geometry query takes.

use ruscene::document::lat_lon_shape::GeometryRef;
use ruscene::document::{
    Document, Field, QueryRelation, lat_lon_point, lat_lon_shape, xy_point, xy_shape,
};
use ruscene::error::Result;
use ruscene::geo::{Polygon, XYPolygon};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// A closed ring of `(latitude, longitude)` vertices.
type LatLonRing = Vec<(f64, f64)>;

/// The document ids a query matches, in ascending order.
///
/// A fresh reader is opened per call, since a searcher takes ownership of one.
fn hits(directory: &RamDirectory, query: &dyn Query) -> Result<Vec<i32>> {
    let reader = IndexReader::open(Box::new(directory.clone()))?;
    let mut ids: Vec<i32> = query
        .matches(&IndexSearcher::new(reader))?
        .into_iter()
        .map(|(doc, _)| doc)
        .collect();
    ids.sort_unstable();
    Ok(ids)
}

/// A polygon from a `(latitude, longitude)` ring.
fn polygon(ring: &[(f64, f64)]) -> Polygon {
    Polygon::new(
        ring.iter().map(|point| point.0).collect(),
        ring.iter().map(|point| point.1).collect(),
        Vec::new(),
    )
    .unwrap()
}

/// A polygon from an `(x, y)` ring.
fn xy_polygon(ring: &[(f32, f32)]) -> XYPolygon {
    XYPolygon::new(
        ring.iter().map(|point| point.0).collect(),
        ring.iter().map(|point| point.1).collect(),
        Vec::new(),
    )
    .unwrap()
}

/// Writes one document per shape and returns the directory holding them.
fn index(shapes: &[Vec<Field>]) -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (id, fields) in shapes.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::stored("id", id.to_string()));
        for field in fields {
            document.add(field.clone());
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    directory
}

/// A lat/lon polygon well inside the query box, one straddling an edge, one far
/// away, and one containing the box.
fn lat_lon_shapes() -> Vec<Vec<Field>> {
    let rings: Vec<LatLonRing> = vec![
        // 0: inside the box.
        vec![
            (10.0, 10.0),
            (10.0, 20.0),
            (20.0, 20.0),
            (20.0, 10.0),
            (10.0, 10.0),
        ],
        // 1: straddling the box's upper-right corner.
        vec![
            (25.0, 25.0),
            (25.0, 40.0),
            (40.0, 40.0),
            (40.0, 25.0),
            (25.0, 25.0),
        ],
        // 2: far away.
        vec![
            (60.0, 60.0),
            (60.0, 70.0),
            (70.0, 70.0),
            (70.0, 60.0),
            (60.0, 60.0),
        ],
        // 3: containing the box.
        vec![
            (-10.0, -10.0),
            (-10.0, 40.0),
            (40.0, 40.0),
            (40.0, -10.0),
            (-10.0, -10.0),
        ],
    ];
    rings
        .iter()
        .map(|ring| lat_lon_shape::polygon_indexable_fields("shape", &polygon(ring), true).unwrap())
        .collect()
}

#[test]
fn the_four_relations_disagree_on_the_same_box() {
    let directory = index(&lat_lon_shapes());
    let box_query =
        |relation| lat_lon_shape::new_box_query("shape", relation, 0.0, 30.0, 0.0, 30.0).unwrap();

    assert_eq!(
        hits(&directory, box_query(QueryRelation::Intersects).as_ref()).unwrap(),
        vec![0, 1, 3]
    );
    assert_eq!(
        hits(&directory, box_query(QueryRelation::Within).as_ref()).unwrap(),
        vec![0]
    );
    assert_eq!(
        hits(&directory, box_query(QueryRelation::Disjoint).as_ref()).unwrap(),
        vec![2]
    );
    assert_eq!(
        hits(&directory, box_query(QueryRelation::Contains).as_ref()).unwrap(),
        vec![3]
    );
}

#[test]
fn a_within_verdict_looks_at_every_triangle_of_a_document() {
    // One polygon inside the query box and one far away: some triangles are
    // within the box, so `INTERSECTS` matches but `WITHIN` must not — the whole
    // shape has to be inside.
    let mut fields = lat_lon_shape::polygon_indexable_fields(
        "shape",
        &polygon(&[
            (11.0, 11.0),
            (11.0, 13.0),
            (13.0, 13.0),
            (13.0, 11.0),
            (11.0, 11.0),
        ]),
        true,
    )
    .unwrap();
    fields.extend(
        lat_lon_shape::polygon_indexable_fields(
            "shape",
            &polygon(&[
                (81.0, 81.0),
                (81.0, 83.0),
                (83.0, 83.0),
                (83.0, 81.0),
                (81.0, 81.0),
            ]),
            true,
        )
        .unwrap(),
    );
    let directory = index(&[fields]);

    let query =
        |relation| lat_lon_shape::new_box_query("shape", relation, 0.0, 30.0, 0.0, 30.0).unwrap();
    assert_eq!(
        hits(&directory, query(QueryRelation::Intersects).as_ref()).unwrap(),
        vec![0]
    );
    assert_eq!(
        hits(&directory, query(QueryRelation::Within).as_ref()).unwrap(),
        Vec::<i32>::new()
    );
    // The far triangle means the document is not fully disjoint either.
    assert_eq!(
        hits(&directory, query(QueryRelation::Disjoint).as_ref()).unwrap(),
        Vec::<i32>::new()
    );
}

#[test]
fn a_deleted_document_is_not_reported() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for id in 0..3 {
        let mut document = Document::new();
        document.add(Field::string("id", id.to_string()));
        for field in lat_lon_shape::point_indexable_fields("shape", 15.0, 15.0).unwrap() {
            document.add(field);
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.delete_documents("id", "1");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query =
        lat_lon_shape::new_box_query("shape", QueryRelation::Intersects, 0.0, 30.0, 0.0, 30.0)
            .unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);
}

#[test]
fn hits_are_translated_across_segments() {
    // Two commit points make two segments; the global doc ids have to line up
    // with the per-segment ones the visitor reports.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for id in 0..5 {
        let mut document = Document::new();
        document.add(Field::stored("id", id.to_string()));
        // Every other document holds a point inside the query box.
        let (latitude, longitude) = if id % 2 == 0 {
            (15.0, 15.0)
        } else {
            (80.0, 80.0)
        };
        for field in lat_lon_shape::point_indexable_fields("shape", latitude, longitude).unwrap() {
            document.add(field);
        }
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    writer.close().unwrap();
    {
        let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
        assert!(reader.num_segments() > 1);
    }

    let query =
        lat_lon_shape::new_box_query("shape", QueryRelation::Intersects, 0.0, 30.0, 0.0, 30.0)
            .unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2, 4]);
}

#[test]
fn a_contains_query_over_several_polygons_intersects_them() {
    // Two disjoint query polygons: a shape must contain both to match, so the
    // result is the intersection of the two individual `CONTAINS` answers.
    let directory = index(&[
        // 0: contains both query polygons.
        lat_lon_shape::polygon_indexable_fields(
            "shape",
            &polygon(&[
                (-5.0, -5.0),
                (-5.0, 30.0),
                (30.0, 30.0),
                (30.0, -5.0),
                (-5.0, -5.0),
            ]),
            true,
        )
        .unwrap(),
        // 1: contains only the first.
        lat_lon_shape::polygon_indexable_fields(
            "shape",
            &polygon(&[
                (-5.0, -5.0),
                (-5.0, 10.0),
                (10.0, 10.0),
                (10.0, -5.0),
                (-5.0, -5.0),
            ]),
            true,
        )
        .unwrap(),
    ]);
    let first = polygon(&[(0.0, 0.0), (0.0, 5.0), (5.0, 5.0), (5.0, 0.0), (0.0, 0.0)]);
    let second = polygon(&[
        (22.0, 22.0),
        (22.0, 27.0),
        (27.0, 27.0),
        (27.0, 22.0),
        (22.0, 22.0),
    ]);
    let query =
        lat_lon_shape::new_polygon_query("shape", QueryRelation::Contains, &[&first, &second])
            .unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_cartesian_box_query_matches_cartesian_shapes() {
    let directory = index(&[
        xy_shape::point_indexable_fields("shape", 15.0, 15.0).unwrap(),
        xy_shape::point_indexable_fields("shape", 80.0, 80.0).unwrap(),
        xy_shape::polygon_indexable_fields(
            "shape",
            &xy_polygon(&[
                (10.0, 10.0),
                (10.0, 20.0),
                (20.0, 20.0),
                (20.0, 10.0),
                (10.0, 10.0),
            ]),
            true,
        )
        .unwrap(),
    ]);
    let query =
        xy_shape::new_box_query("shape", QueryRelation::Intersects, 0.0, 30.0, 0.0, 30.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);
}

#[test]
fn only_the_lat_lon_query_rejects_a_within_line_query() {
    // Lucene's `LatLonShapeQuery` rejects `WITHIN` with a linestring, because a
    // linestring has no interior; `XYShapeQuery` does not.
    let line = ruscene::geo::Line::new(vec![0.0, 50.0], vec![0.0, 50.0]).unwrap();
    assert!(lat_lon_shape::new_line_query("shape", QueryRelation::Within, &[&line]).is_err());

    let xy_line = ruscene::geo::XYLine::new(vec![0.0, 50.0], vec![0.0, 50.0]).unwrap();
    assert!(xy_shape::new_line_query("shape", QueryRelation::Within, &[&xy_line]).is_ok());
}

/// A latitude/longitude point field.
fn point(latitude: f64, longitude: f64) -> Vec<Field> {
    lat_lon_point::point_indexable_fields("shape", latitude, longitude).unwrap()
}

/// Five point documents: (0,0), (80,80), a two-valued (15,15)+(80,80), (0,179)
/// and (0,-179). The last two sit on either side of the dateline.
fn point_shapes() -> Vec<Vec<Field>> {
    vec![
        point(0.0, 0.0),
        point(80.0, 80.0),
        [point(15.0, 15.0), point(80.0, 80.0)].concat(),
        point(0.0, 179.0),
        point(0.0, -179.0),
    ]
}

#[test]
fn a_point_box_query_filters_on_both_coordinates() {
    let directory = index(&point_shapes());
    let query = lat_lon_point::new_box_query("shape", 0.0, 30.0, 0.0, 30.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);
}

#[test]
fn a_point_box_query_can_cross_the_dateline() {
    let directory = index(&point_shapes());
    let query = lat_lon_point::new_box_query("shape", -10.0, 10.0, 170.0, -170.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![3, 4]);
}

#[test]
fn a_point_box_query_at_the_pole_matches_nothing() {
    // Latitude 90.0 has no encoding, so a box whose lower latitude is the pole
    // must not drag in the value it would round to.
    let directory = index(&point_shapes());
    let query = lat_lon_point::new_box_query("shape", 90.0, 90.0, 0.0, 30.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), Vec::<i32>::new());
    assert_eq!(query.describe(), "<no docs>");
}

#[test]
fn a_point_distance_query_uses_the_circle() {
    let directory = index(&point_shapes());
    // A 200 km radius around (15,15) reaches the point there and nothing else.
    let nearby = lat_lon_point::new_distance_query("shape", 15.0, 15.0, 200_000.0).unwrap();
    assert_eq!(hits(&directory, nearby.as_ref()).unwrap(), vec![2]);

    // A 100 m radius around the origin reaches only the point at the origin.
    let tiny = lat_lon_point::new_distance_query("shape", 0.0, 0.0, 100.0).unwrap();
    assert_eq!(hits(&directory, tiny.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_point_polygon_query_intersects_and_disjoints_agree() {
    let directory = index(&point_shapes());
    let around = polygon(&[
        (5.0, 5.0),
        (5.0, 25.0),
        (25.0, 25.0),
        (25.0, 5.0),
        (5.0, 5.0),
    ]);

    let intersects = lat_lon_point::new_geometry_query(
        "shape",
        QueryRelation::Intersects,
        &[GeometryRef::Polygon(&around)],
    )
    .unwrap();
    assert_eq!(hits(&directory, intersects.as_ref()).unwrap(), vec![2]);

    let disjoint = lat_lon_point::new_geometry_query(
        "shape",
        QueryRelation::Disjoint,
        &[GeometryRef::Polygon(&around)],
    )
    .unwrap();
    assert_eq!(
        hits(&directory, disjoint.as_ref()).unwrap(),
        vec![0, 1, 3, 4]
    );
}

#[test]
fn a_point_contains_query_over_a_polygon_matches_nothing() {
    // A point can only be "contained by" another point, so Lucene turns a
    // `CONTAINS` query over any other geometry into a match-nothing query.
    let directory = index(&point_shapes());
    let around = polygon(&[
        (5.0, 5.0),
        (5.0, 25.0),
        (25.0, 25.0),
        (25.0, 5.0),
        (5.0, 5.0),
    ]);
    let query = lat_lon_point::new_geometry_query(
        "shape",
        QueryRelation::Contains,
        &[GeometryRef::Polygon(&around)],
    )
    .unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), Vec::<i32>::new());
}

#[test]
fn a_multi_valued_point_document_matches_when_any_value_does() {
    // Document 2 indexes (15,15) and (80,80): the first is inside the query
    // box, so the document matches even though the second is not.
    let directory = index(&point_shapes());
    let query = lat_lon_point::new_box_query("shape", 0.0, 30.0, 0.0, 30.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);

    // The far box has the same shape: only the documents with a value in it.
    let far = lat_lon_point::new_box_query("shape", 60.0, 90.0, 60.0, 90.0).unwrap();
    assert_eq!(hits(&directory, far.as_ref()).unwrap(), vec![1, 2]);
}

#[test]
fn a_point_query_rejects_a_within_line_query() {
    let line = ruscene::geo::Line::new(vec![0.0, 50.0], vec![0.0, 50.0]).unwrap();
    assert!(
        lat_lon_point::new_geometry_query(
            "shape",
            QueryRelation::Within,
            &[GeometryRef::Line(&line)]
        )
        .is_err()
    );
}

/// An indexed cartesian point field.
fn cartesian_point(x: f32, y: f32) -> Vec<Field> {
    xy_point::point_indexable_fields("shape", x, y).unwrap()
}

/// Three cartesian point documents: (0,0), (80,80) and a two-valued
/// (15,15)+(80,80).
fn cartesian_points() -> Vec<Vec<Field>> {
    vec![
        cartesian_point(0.0, 0.0),
        cartesian_point(80.0, 80.0),
        [cartesian_point(15.0, 15.0), cartesian_point(80.0, 80.0)].concat(),
    ]
}

#[test]
fn a_cartesian_point_box_query_filters_on_both_coordinates() {
    let directory = index(&cartesian_points());
    let query = xy_point::new_box_query("shape", 0.0, 30.0, 0.0, 30.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);
}

#[test]
fn a_cartesian_point_distance_query_uses_the_circle() {
    let directory = index(&cartesian_points());
    let near = xy_point::new_distance_query("shape", 15.0, 15.0, 20.0).unwrap();
    assert_eq!(hits(&directory, near.as_ref()).unwrap(), vec![2]);

    let tiny = xy_point::new_distance_query("shape", 0.0, 0.0, 1.0).unwrap();
    assert_eq!(hits(&directory, tiny.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_cartesian_point_polygon_query_selects_one_coordinate_pair() {
    let directory = index(&cartesian_points());
    let around = XYPolygon::new(
        vec![5.0, 25.0, 25.0, 5.0, 5.0],
        vec![5.0, 5.0, 25.0, 25.0, 5.0],
        Vec::new(),
    )
    .unwrap();
    let query = xy_point::new_polygon_query("shape", &[&around]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![2]);
}

#[test]
fn a_cartesian_point_geometry_query_matches_the_union_of_its_polygons() {
    let directory = index(&cartesian_points());
    let first = XYPolygon::new(
        vec![0.0, 5.0, 5.0, 0.0, 0.0],
        vec![0.0, 0.0, 5.0, 5.0, 0.0],
        Vec::new(),
    )
    .unwrap();
    let second = XYPolygon::new(
        vec![70.0, 85.0, 85.0, 70.0, 70.0],
        vec![70.0, 70.0, 85.0, 85.0, 70.0],
        Vec::new(),
    )
    .unwrap();
    let query = xy_point::new_polygon_query("shape", &[&first, &second]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1, 2]);
}
