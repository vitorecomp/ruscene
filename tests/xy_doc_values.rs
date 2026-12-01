//! Cartesian doc values, answered against a real index.
//!
//! These complement the Java oracle (`tools/document/xy_doc_values_oracle.sh`):
//! that one compares many queries against Lucene's own, while these check the
//! plumbing the oracle cannot reach — deletions, multiple values per document,
//! the pairing with points fields, and the sort's missing-value handling.

use ruscene::document::xy_doc_values;
use ruscene::document::xy_point;
use ruscene::document::{Document, Field};
use ruscene::error::Result;
use ruscene::geo::{XYPolygon, XYRectangle};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, MatchAllDocsQuery, Query, Sort};
use ruscene::store::RamDirectory;

/// The field every location is stored in.
const FIELD: &str = "location";

/// Writes one document per location list and returns the directory.
fn index(groups: &[&[(f32, f32)]]) -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (id, group) in groups.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::string("id", id.to_string()));
        for (x, y) in group.iter() {
            document.add(xy_doc_values::xy_doc_values_field(FIELD, *x, *y).unwrap());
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
    let directory = index(&[&[(3.5, -2.25)]]);
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let values = reader.sorted_numeric_doc_values(0, FIELD);
    assert_eq!(values.len(), 1);
    let value = values[0];
    let x = ruscene::geo::xy_encoding_utils::decode(xy_doc_values::encoded_x(value));
    let y = ruscene::geo::xy_encoding_utils::decode(xy_doc_values::encoded_y(value));
    assert_eq!(x, 3.5);
    assert_eq!(y, -2.25);
}

#[test]
fn the_packed_value_orders_by_x_then_y() {
    // The sortable encoding makes the packed long order by x, then y, which is
    // what lets a box query compare encoded values directly.
    let east = xy_doc_values::pack_location(
        ruscene::geo::xy_encoding_utils::encode(10.0).unwrap(),
        ruscene::geo::xy_encoding_utils::encode(-100.0).unwrap(),
    );
    let west = xy_doc_values::pack_location(
        ruscene::geo::xy_encoding_utils::encode(-10.0).unwrap(),
        ruscene::geo::xy_encoding_utils::encode(100.0).unwrap(),
    );
    assert!(west < east, "west {west} east {east}");
}

#[test]
fn a_box_query_matches_the_locations_inside_it() {
    let directory = index(&[
        &[(0.0, 0.0)],
        &[(100.0, 100.0)],
        &[(5.0, -5.0)],
        &[(50.0, 50.0)],
        &[], // no location at all
    ]);
    let query = xy_doc_values::new_slow_box_query(FIELD, -10.0, 10.0, -10.0, 10.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);
}

#[test]
fn a_distance_query_matches_the_locations_within_the_radius() {
    let directory = index(&[&[(0.0, 0.0)], &[(3.0, 4.0)], &[(30.0, 40.0)]]);
    // The first two are 0 and 5 away from the origin; the third is 50.
    let query = xy_doc_values::new_slow_distance_query(FIELD, 0.0, 0.0, 10.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_polygon_query_matches_the_locations_inside() {
    let directory = index(&[&[(0.0, 0.0)], &[(5.0, 5.0)], &[(45.0, 45.0)]]);
    // A closed triangle: the last vertex repeats the first.
    let polygon = XYPolygon::new(
        vec![-20.0, -20.0, 20.0, -20.0],
        vec![-20.0, 20.0, 0.0, -20.0],
        Vec::new(),
    )
    .unwrap();
    let query = xy_doc_values::new_slow_polygon_query(FIELD, &[&polygon]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_geometry_query_matches_when_any_location_is_inside() {
    let directory = index(&[&[(0.0, 0.0)], &[(50.0, 50.0), (1.0, 1.0)], &[(50.0, 50.0)]]);
    let rectangle = XYRectangle::new(-10.0, 10.0, -10.0, 10.0).unwrap();
    let query = xy_doc_values::new_slow_geometry_query(
        FIELD,
        &[ruscene::document::xy_shape::XyGeometryRef::Rectangle(
            &rectangle,
        )],
    )
    .unwrap();
    // Document 1 matches through its second location.
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_distance_sort_orders_by_the_closest_location() {
    let directory = index(&[&[(0.0, 0.0)], &[(1.0, 0.0)], &[]]);
    let sort = Sort::by_xy_distance(FIELD, 0.0, 0.0);
    // The document without a location sorts last.
    assert_eq!(sorted(&directory, &sort).unwrap(), vec![0, 1, 2]);
}

#[test]
fn a_distance_sort_uses_a_documents_closest_location() {
    let directory = index(&[&[(10.0, 10.0), (0.1, 0.0)], &[(0.5, 0.0)]]);
    let sort = Sort::by_xy_distance(FIELD, 0.0, 0.0);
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
    for (x, y) in [(0.0, 0.0), (1.0, 1.0), (50.0, 50.0)] {
        let mut document = Document::new();
        for field in xy_point::point_indexable_fields(FIELD, x, y).unwrap() {
            document.add(field);
        }
        document.add(xy_doc_values::xy_doc_values_field(FIELD, x, y).unwrap());
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let points = xy_point::new_box_query(FIELD, -10.0, 10.0, -10.0, 10.0).unwrap();
    let doc_values = xy_doc_values::new_slow_box_query(FIELD, -10.0, 10.0, -10.0, 10.0).unwrap();
    assert_eq!(
        hits(&directory, points.as_ref()).unwrap(),
        hits(&directory, doc_values.as_ref()).unwrap()
    );
}

#[test]
fn a_deleted_document_stops_matching() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (x, y) in [(0.0, 0.0), (1.0, 1.0)] {
        let mut document = Document::new();
        document.add(Field::string("id", x.to_string()));
        document.add(xy_doc_values::xy_doc_values_field(FIELD, x, y).unwrap());
        writer.add_document(document).unwrap();
    }
    // A delete-by-term only sees committed documents.
    writer.commit().unwrap();
    writer.delete_documents("id", "0");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = xy_doc_values::new_slow_box_query(FIELD, -10.0, 10.0, -10.0, 10.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn a_missing_field_stops_matching() {
    let directory = index(&[&[(0.0, 0.0)], &[]]);
    // Document 1 never had the field, so the doc-values column is empty there.
    let query = xy_doc_values::new_slow_distance_query(FIELD, 0.0, 0.0, 1_000.0).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_non_finite_location_is_rejected() {
    assert!(xy_doc_values::xy_doc_values_field(FIELD, f32::NAN, 0.0).is_err());
    assert!(xy_doc_values::xy_doc_values_field(FIELD, 0.0, f32::INFINITY).is_err());
    assert!(xy_doc_values::xy_doc_values_field(FIELD, 0.0, 0.0).is_ok());
}
