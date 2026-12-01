//! Shape doc values, answered against a real index.
//!
//! These complement the Java oracle
//! (`tools/document/shape_doc_values_oracle.sh`): that one compares many box
//! queries against Lucene's own, while these check the plumbing the oracle
//! cannot reach — deletions, the pairing with the indexed query, the stored
//! value's shape, and the errors for a `CONTAINS` query or an empty field name.

use ruscene::document::{
    DecodedTriangle, Document, Field, QueryRelation, ShapeDocValues, ShapeDocValuesQuery,
    TriangleType, lat_lon_shape, xy_shape,
};
use ruscene::error::Result;
use ruscene::geo::{Geometry, Polygon, Rectangle, XYRectangle};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The document ids a query matches, in ascending order.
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

/// Writes one document per group of fields and returns the directory.
fn index(groups: &[Vec<Field>]) -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (id, group) in groups.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::string("id", id.to_string()));
        for field in group {
            document.add(field.clone());
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    directory
}

/// A closed square polygon spanning `[min, min + side]` in both axes.
fn square(min: f64, side: f64) -> Polygon {
    let max = min + side;
    Polygon::new(
        vec![min, min, max, max, min],
        vec![min, max, max, min, min],
        Vec::new(),
    )
    .unwrap()
}

/// A latitude/longitude box query over `[min, max]` in both axes.
fn box_query(relation: QueryRelation, min: f64, max: f64) -> Box<dyn Query> {
    lat_lon_shape::new_slow_doc_values_box_query("shape", relation, min, max, min, max).unwrap()
}

#[test]
fn a_stored_shape_indexes_as_a_binary_doc_value() {
    let directory = index(&[vec![
        lat_lon_shape::point_doc_values_field("shape", 5.0, 5.0).unwrap(),
    ]]);
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let packed = reader.binary_doc_value(0, "shape").unwrap();
    let values = ShapeDocValues::lat_lon_from_binary(packed).unwrap();
    assert_eq!(values.number_of_terms(), 1);
    assert_eq!(values.highest_dimension(), TriangleType::Point);
}

#[test]
fn an_intersecting_box_matches_overlapping_shapes() {
    let directory = index(&[
        vec![lat_lon_shape::polygon_doc_values_field("shape", &square(0.0, 10.0), false).unwrap()],
        vec![lat_lon_shape::point_doc_values_field("shape", 5.0, 5.0).unwrap()],
        vec![lat_lon_shape::point_doc_values_field("shape", 50.0, 170.0).unwrap()],
        vec![], // no shape at all
    ]);
    let query = box_query(QueryRelation::Intersects, 0.0, 10.0);
    // The square and the point inside it; the far point and the empty document
    // do not.
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_within_query_needs_the_whole_shape_inside() {
    let directory = index(&[
        vec![lat_lon_shape::polygon_doc_values_field("shape", &square(0.0, 10.0), false).unwrap()],
        vec![lat_lon_shape::polygon_doc_values_field("shape", &square(8.0, 10.0), false).unwrap()],
    ]);
    // The first square is inside [−5, 15]; the second reaches to 18.
    let query = box_query(QueryRelation::Within, -5.0, 15.0);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_disjoint_query_matches_untouched_shapes() {
    let directory = index(&[
        vec![lat_lon_shape::point_doc_values_field("shape", 5.0, 5.0).unwrap()],
        vec![lat_lon_shape::point_doc_values_field("shape", 50.0, 50.0).unwrap()],
        vec![], // no shape at all
    ]);
    let query = box_query(QueryRelation::Disjoint, 40.0, 60.0);
    // Only the point the box does not touch; a document with no value has no
    // shape to be disjoint from.
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_missing_field_stops_matching() {
    let directory = index(&[
        vec![lat_lon_shape::point_doc_values_field("shape", 5.0, 5.0).unwrap()],
        vec![],
    ]);
    let query = box_query(QueryRelation::Intersects, -85.0, 85.0);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_deleted_document_stops_matching() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for latitude in [5.0, 50.0] {
        let mut document = Document::new();
        document.add(Field::string("id", latitude.to_string()));
        document.add(lat_lon_shape::point_doc_values_field("shape", latitude, 5.0).unwrap());
        writer.add_document(document).unwrap();
    }
    // A delete-by-term only sees committed documents.
    writer.commit().unwrap();
    writer.delete_documents("id", "5");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = box_query(QueryRelation::Intersects, -85.0, 85.0);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn the_doc_values_query_agrees_with_the_indexed_one() {
    let polygon = square(0.0, 10.0);
    let mut fields = lat_lon_shape::polygon_indexable_fields("shape", &polygon, false).unwrap();
    fields.push(lat_lon_shape::polygon_doc_values_field("shape", &polygon, false).unwrap());
    let directory = index(&[fields]);

    let indexed =
        lat_lon_shape::new_box_query("shape", QueryRelation::Intersects, 4.0, 6.0, 4.0, 6.0)
            .unwrap();
    let doc_values = box_query(QueryRelation::Intersects, 4.0, 6.0);
    assert_eq!(
        hits(&directory, indexed.as_ref()).unwrap(),
        hits(&directory, doc_values.as_ref()).unwrap()
    );
    assert_eq!(hits(&directory, indexed.as_ref()).unwrap(), vec![0]);
}

#[test]
fn the_centroid_and_bounding_box_of_a_point() {
    let x = ruscene::geo::encode_longitude(5.0).unwrap();
    let y = ruscene::geo::encode_latitude(5.0).unwrap();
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
    let values = ShapeDocValues::lat_lon(&components).unwrap();
    let (centroid_x, centroid_y) = values.centroid();
    // Both are decoded from the same quantized pair the point was encoded with.
    assert!((centroid_x - 5.0).abs() < 1e-3);
    assert!((centroid_y - 5.0).abs() < 1e-3);
    let (min_x, max_x, min_y, max_y) = values.bounding_box();
    assert_eq!(min_x, max_x);
    assert_eq!(min_y, max_y);
    assert_eq!(values.number_of_terms(), 1);
}

#[test]
fn a_packed_value_round_trips() {
    // An empty tessellation has no shape to pack.
    assert!(ShapeDocValues::lat_lon(&[]).is_err());

    // A two-point linestring becomes one component.
    let line = ruscene::geo::Line::new(vec![0.0, 10.0], vec![0.0, 10.0]).unwrap();
    let field = lat_lon_shape::line_doc_values_field("shape", &line).unwrap();
    let directory = index(&[vec![field]]);
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let packed = reader.binary_doc_value(0, "shape").unwrap().to_vec();
    let values = ShapeDocValues::lat_lon_from_binary(&packed).unwrap();
    assert_eq!(values.number_of_terms(), 1);
    assert_eq!(values.binary_value(), packed.as_slice());
    let (min_x, max_x, _, _) = values.bounding_box();
    assert!(min_x <= max_x);
}

#[test]
fn a_contains_query_is_rejected() {
    let component = Rectangle::new(0.0, 1.0, 0.0, 1.0)
        .unwrap()
        .to_component_2d()
        .unwrap();
    assert!(ShapeDocValuesQuery::lat_lon("shape", QueryRelation::Contains, component).is_err());
}

#[test]
fn an_empty_field_is_rejected() {
    let component = Rectangle::new(0.0, 1.0, 0.0, 1.0)
        .unwrap()
        .to_component_2d()
        .unwrap();
    assert!(ShapeDocValuesQuery::lat_lon("", QueryRelation::Intersects, component).is_err());
}

#[test]
fn cartesian_shapes_store_and_query() {
    let directory = index(&[
        vec![xy_shape::point_doc_values_field("shape", 5.0, 5.0).unwrap()],
        vec![xy_shape::point_doc_values_field("shape", 500.0, 500.0).unwrap()],
    ]);
    let rectangle = XYRectangle::new(0.0, 10.0, 0.0, 10.0).unwrap();
    let query = ShapeDocValuesQuery::xy(
        "shape",
        QueryRelation::Intersects,
        rectangle.to_component_2d().unwrap(),
    )
    .unwrap();
    assert_eq!(hits(&directory, &query).unwrap(), vec![0]);
}
