//! Latitude/longitude doc values, answered against a real index.
//!
//! These complement the Java oracle (`tools/document/lat_lon_doc_values_oracle.sh`):
//! that one compares many queries against Lucene's own, while these check the
//! plumbing the oracle cannot reach — deletions, multiple values per document,
//! the pairing with points fields, and the sort's error handling.

use ruscene::document::lat_lon_doc_values;
use ruscene::document::lat_lon_point;
use ruscene::document::{Document, Field};
use ruscene::error::Result;
use ruscene::geo::{Point, Polygon, Rectangle};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, MatchAllDocsQuery, Query, Sort};
use ruscene::store::RamDirectory;

/// The field every location is stored in.
const FIELD: &str = "location";

/// Writes one document per location list and returns the directory.
fn index(groups: &[&[(f64, f64)]]) -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (id, group) in groups.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::string("id", id.to_string()));
        for (latitude, longitude) in group.iter() {
            document.add(
                lat_lon_doc_values::lat_lon_doc_values_field(FIELD, *latitude, *longitude).unwrap(),
            );
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    directory
}

/// The documents a query matches, ascending.
fn hits(directory: &RamDirectory, query: &dyn Query) -> Result<Vec<i32>> {
    let reader = IndexReader::open(Box::new(directory.clone()))?;
    let mut hits = query.matches(&IndexSearcher::new(reader))?;
    hits.sort_unstable_by_key(|&(doc, _)| doc);
    Ok(hits.into_iter().map(|(doc, _)| doc).collect())
}

/// The documents a distance sort orders from a centre, closest first.
fn sorted(directory: &RamDirectory, sort: &Sort) -> Result<Vec<i32>> {
    let reader = IndexReader::open(Box::new(directory.clone()))?;
    let top = IndexSearcher::new(reader).search_sorted(&MatchAllDocsQuery, usize::MAX, sort)?;
    Ok(top.score_docs.iter().map(|hit| hit.doc).collect())
}

#[test]
fn a_stored_location_indexes_as_a_sorted_numeric_value() {
    let directory = index(&[&[(45.0, 90.0)]]);
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let values = reader.sorted_numeric_doc_values(0, FIELD);
    assert_eq!(values.len(), 1);
    let value = values[0];
    let latitude = ruscene::geo::decode_latitude(lat_lon_doc_values::encoded_latitude(value));
    let longitude = ruscene::geo::decode_longitude(lat_lon_doc_values::encoded_longitude(value));
    assert!((latitude - 45.0).abs() < 1e-6);
    assert!((longitude - 90.0).abs() < 1e-6);
}

#[test]
fn a_box_query_matches_the_locations_inside_it() {
    let directory = index(&[
        &[(45.0, 90.0)],
        &[(-33.0, 151.0)],
        &[(0.0, 0.0)],
        &[(51.5, -0.12)],
        &[], // no location at all
    ]);
    let query = lat_lon_doc_values::new_slow_box_query(FIELD, -10.0, 60.0, -10.0, 120.0).unwrap();
    // Documents 0, 2 and 3 are in the box; 1 is south-east of it and 4 has
    // nothing.
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2, 3]);
}

#[test]
fn a_box_query_wraps_the_dateline() {
    let directory = index(&[&[(0.0, 175.0)], &[(0.0, -175.0)], &[(0.0, 0.0)]]);
    // A minimum longitude greater than the maximum crosses the dateline.
    let query = lat_lon_doc_values::new_slow_box_query(FIELD, -10.0, 10.0, 170.0, -170.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn an_unsatisfiable_box_query_matches_nothing() {
    let directory = index(&[&[(0.0, 0.0)]]);
    // A minimum latitude of exactly 90 can never exist in the encoding.
    let query = lat_lon_doc_values::new_slow_box_query(FIELD, 90.0, 90.0, -10.0, 10.0).unwrap();
    assert!(hits(&directory, query.as_ref()).unwrap().is_empty());
}

#[test]
fn a_distance_query_matches_the_locations_within_the_radius() {
    let directory = index(&[&[(0.0, 0.0)], &[(0.0, 1.0)], &[(0.0, 90.0)]]);
    // A degree of longitude at the equator is about 111 km.
    let query = lat_lon_doc_values::new_slow_distance_query(FIELD, 0.0, 0.0, 200_000.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_polygon_query_matches_the_locations_inside() {
    let directory = index(&[&[(0.0, 0.0)], &[(5.0, 5.0)], &[(45.0, 45.0)]]);
    // A closed triangle: the last vertex repeats the first.
    let polygon = Polygon::new(
        vec![-20.0, -20.0, 20.0, -20.0],
        vec![-20.0, 20.0, 0.0, -20.0],
        Vec::new(),
    )
    .unwrap();
    let query = lat_lon_doc_values::new_slow_polygon_query(FIELD, &[&polygon]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_within_query_needs_every_location_inside() {
    let directory = index(&[
        &[(0.0, 0.0)],
        &[(1.0, 1.0), (50.0, 50.0)], // one value outside
        &[(2.0, 2.0)],
    ]);
    let rectangle = Rectangle::new(-10.0, 10.0, -10.0, 10.0).unwrap();
    let query = lat_lon_doc_values::new_slow_geometry_query(
        FIELD,
        ruscene::document::QueryRelation::Within,
        &[ruscene::document::lat_lon_shape::GeometryRef::Rectangle(
            &rectangle,
        )],
    )
    .unwrap();
    // Document 1 has a location outside the rectangle, so it is not within it.
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);
}

#[test]
fn a_disjoint_query_needs_every_location_outside() {
    let directory = index(&[&[(0.0, 0.0)], &[(50.0, 50.0)], &[(60.0, 60.0), (0.0, 0.0)]]);
    let rectangle = Rectangle::new(-10.0, 10.0, -10.0, 10.0).unwrap();
    let query = lat_lon_doc_values::new_slow_geometry_query(
        FIELD,
        ruscene::document::QueryRelation::Disjoint,
        &[ruscene::document::lat_lon_shape::GeometryRef::Rectangle(
            &rectangle,
        )],
    )
    .unwrap();
    // Document 2 has one location inside, so it is not disjoint.
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn a_contains_query_matches_a_document_that_stores_the_point() {
    let directory = index(&[&[(45.0, 90.0)], &[(45.0, 91.0)], &[]]);
    let point = Point::new(45.0, 90.0).unwrap();
    let query = lat_lon_doc_values::new_slow_geometry_query(
        FIELD,
        ruscene::document::QueryRelation::Contains,
        &[ruscene::document::lat_lon_shape::GeometryRef::Point(&point)],
    )
    .unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_distance_sort_orders_by_the_closest_location() {
    let directory = index(&[&[(0.0, 0.0)], &[(1.0, 0.0)], &[]]);
    let sort = Sort::by_distance(FIELD, 0.0, 0.0);
    // The document without a location sorts last.
    assert_eq!(sorted(&directory, &sort).unwrap(), vec![0, 1, 2]);
}

#[test]
fn a_distance_sort_uses_a_documents_closest_location() {
    let directory = index(&[&[(10.0, 10.0), (0.1, 0.0)], &[(0.5, 0.0)]]);
    let sort = Sort::by_distance(FIELD, 0.0, 0.0);
    // Document 0 is closest because of its second location, even though its
    // first is the farthest of the three.
    assert_eq!(sorted(&directory, &sort).unwrap(), vec![0, 1]);
}

#[test]
fn a_boxes_of_a_points_field_and_its_doc_values_agree() {
    // The documented pairing: index both and check the doc-values query matches
    // the same documents as the points query.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (latitude, longitude) in [(0.0, 0.0), (1.0, 1.0), (50.0, 50.0)] {
        let mut document = Document::new();
        for field in lat_lon_point::point_indexable_fields(FIELD, latitude, longitude).unwrap() {
            document.add(field);
        }
        document
            .add(lat_lon_doc_values::lat_lon_doc_values_field(FIELD, latitude, longitude).unwrap());
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let points = lat_lon_point::new_box_query(FIELD, -10.0, 10.0, -10.0, 10.0).unwrap();
    let doc_values =
        lat_lon_doc_values::new_slow_box_query(FIELD, -10.0, 10.0, -10.0, 10.0).unwrap();
    assert_eq!(
        hits(&directory, points.as_ref()).unwrap(),
        hits(&directory, doc_values.as_ref()).unwrap()
    );
}

#[test]
fn a_deleted_document_stops_matching() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (latitude, longitude) in [(0.0, 0.0), (1.0, 1.0)] {
        let mut document = Document::new();
        document.add(Field::string("id", latitude.to_string()));
        document
            .add(lat_lon_doc_values::lat_lon_doc_values_field(FIELD, latitude, longitude).unwrap());
        writer.add_document(document).unwrap();
    }
    // A delete-by-term only sees committed documents.
    writer.commit().unwrap();
    writer.delete_documents("id", "0");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = lat_lon_doc_values::new_slow_box_query(FIELD, -10.0, 10.0, -10.0, 10.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn a_missing_field_stops_matching() {
    let directory = index(&[&[(0.0, 0.0)], &[]]);
    // Document 1 never had the field, so the doc-values column is empty there.
    let query = lat_lon_doc_values::new_slow_distance_query(FIELD, 0.0, 0.0, 1_000_000.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn an_out_of_bounds_location_is_rejected() {
    assert!(lat_lon_doc_values::lat_lon_doc_values_field(FIELD, 91.0, 0.0).is_err());
    assert!(lat_lon_doc_values::lat_lon_doc_values_field(FIELD, 0.0, 181.0).is_err());
    assert!(lat_lon_doc_values::lat_lon_doc_values_field(FIELD, 0.0, 0.0).is_ok());
}
