//! The range fields and their relational queries, answered against a real index.
//!
//! These complement the Java oracle (`tools/document/range_field_oracle.sh`):
//! that one checks the answers of many queries against Lucene's own, while
//! these check the plumbing the oracle cannot reach — deleted documents,
//! several segments, more than one range per document, and the
//! dimension-mismatch error.

use ruscene::document::{Document, Field};
use ruscene::document::{double_range, float_range, int_range, long_range};
use ruscene::error::Result;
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

/// A one-dimensional int range as a single field.
fn int_field(min: i32, max: i32) -> Field {
    int_range::point_indexable_fields("range", &[min], &[max])
        .unwrap()
        .remove(0)
}

#[test]
fn the_four_relations_disagree_on_the_same_ranges() {
    // 0: [1,3] disjoint from [5,10]; 1: [1,5] overlapping; 2: [7,8] within;
    // 3: [1,20] containing.
    let directory = index(&[
        vec![int_field(1, 3)],
        vec![int_field(1, 5)],
        vec![int_field(7, 8)],
        vec![int_field(1, 20)],
    ]);
    let intersects = int_range::new_intersects_query("range", &[5], &[10]).unwrap();
    assert_eq!(
        hits(&directory, intersects.as_ref()).unwrap(),
        vec![1, 2, 3]
    );

    let within = int_range::new_within_query("range", &[5], &[10]).unwrap();
    assert_eq!(hits(&directory, within.as_ref()).unwrap(), vec![2]);

    let contains = int_range::new_contains_query("range", &[5], &[10]).unwrap();
    assert_eq!(hits(&directory, contains.as_ref()).unwrap(), vec![3]);

    // Crosses is everything that intersects without being wholly inside.
    let crosses = int_range::new_crosses_query("range", &[5], &[10]).unwrap();
    assert_eq!(hits(&directory, crosses.as_ref()).unwrap(), vec![1, 3]);
}

#[test]
fn a_two_dimensional_box_requires_every_dimension() {
    // A box [1,2] x [1,2] inside the query [0,0] x [3,3], and one whose second
    // dimension reaches to 4, outside the query.
    let directory = index(&[
        int_range::point_indexable_fields("range", &[1, 1], &[2, 2]).unwrap(),
        int_range::point_indexable_fields("range", &[1, 1], &[2, 4]).unwrap(),
    ]);
    let within = int_range::new_within_query("range", &[0, 0], &[3, 3]).unwrap();
    assert_eq!(hits(&directory, within.as_ref()).unwrap(), vec![0]);

    let intersects = int_range::new_intersects_query("range", &[0, 0], &[3, 3]).unwrap();
    assert_eq!(hits(&directory, intersects.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_document_matches_when_any_of_its_ranges_does() {
    // Document 0 holds two ranges; the query matches only the second.
    let directory = index(&[vec![int_field(1, 3), int_field(40, 50)]]);
    let query = int_range::new_intersects_query("range", &[45], &[45]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_dimension_mismatch_is_an_error() {
    // The field is one-dimensional; a two-dimensional query cannot be compared.
    let directory = index(&[vec![int_field(1, 3)]]);
    let query = int_range::new_intersects_query("range", &[1, 1], &[3, 3]).unwrap();
    assert!(hits(&directory, query.as_ref()).is_err());
}

#[test]
fn an_open_ended_long_range_matches_everything() {
    // A range query open on both ends intersects every indexed range.
    let directory = index(&[
        long_range::point_indexable_fields("range", &[-100], &[-100]).unwrap(),
        long_range::point_indexable_fields("range", &[100], &[100]).unwrap(),
    ]);
    let query = long_range::new_intersects_query("range", &[i64::MIN], &[i64::MAX]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);

    // And an indexed range that is open on both ends is contained by any
    // query that reaches it.
    let directory =
        index(&[long_range::point_indexable_fields("range", &[i64::MIN], &[i64::MAX]).unwrap()]);
    let query = long_range::new_contains_query("range", &[0], &[0]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_float_range_is_compared_through_its_bits() {
    let directory = index(&[
        float_range::point_indexable_fields("range", &[1.5], &[2.5]).unwrap(),
        float_range::point_indexable_fields("range", &[10.0], &[20.0]).unwrap(),
    ]);
    let query = float_range::new_contains_query("range", &[1.5], &[2.0]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_double_range_relates_like_a_long_one() {
    let directory = index(&[
        double_range::point_indexable_fields("range", &[-1.0], &[1.0]).unwrap(),
        double_range::point_indexable_fields("range", &[5.0], &[6.0]).unwrap(),
    ]);
    let query = double_range::new_intersects_query("range", &[0.0], &[0.5]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_deleted_document_is_not_reported() {
    let directory = index(&[vec![int_field(1, 3)], vec![int_field(5, 10)]]);
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    writer.delete_documents("id", "0");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = int_range::new_intersects_query("range", &[1], &[10]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn hits_are_translated_across_segments() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (min, max) in [(1, 3), (5, 10), (20, 30)] {
        let mut document = Document::new();
        document.add(int_field(min, max));
        writer.add_document(document).unwrap();
        // A commit per document yields one segment per range.
        writer.commit().unwrap();
    }
    writer.close().unwrap();

    let query = int_range::new_intersects_query("range", &[1], &[10]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}
