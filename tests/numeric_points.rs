//! The numeric point fields and their queries, answered against a real index.
//!
//! These complement the Java oracle (`tools/document/numeric_point_oracle.sh`):
//! that one checks the answers of many queries against Lucene's own, while
//! these check the plumbing the oracle cannot reach — deleted documents,
//! several segments, and the dimension-mismatch error.

use ruscene::document::{Document, Field};
use ruscene::document::{double_point, float_point, int_point, long_point};
use ruscene::error::Result;
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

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

/// Writes one document per field group, tagging each with its index as `id`.
fn index(fields: &[Vec<Field>]) -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (id, group) in fields.iter().enumerate() {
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

#[test]
fn a_three_dimensional_int_point_is_matched_as_a_box() {
    let directory = index(&[
        int_point::point_indexable_fields("point", &[1, 2, 3]).unwrap(),
        int_point::point_indexable_fields("point", &[4, 5, 6]).unwrap(),
        int_point::point_indexable_fields("point", &[1, 2, 4]).unwrap(),
    ]);
    // A box that covers only the first point.
    let query = int_point::new_range_query_dims("point", &[1, 2, 3], &[1, 2, 3]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);

    // A box that reaches both of the points sharing their first two axes.
    let slice = int_point::new_range_query_dims("point", &[1, 2, 0], &[1, 2, 3]).unwrap();
    assert_eq!(hits(&directory, slice.as_ref()).unwrap(), vec![0]);
    let slice = int_point::new_range_query_dims("point", &[1, 2, 3], &[1, 2, 4]).unwrap();
    assert_eq!(hits(&directory, slice.as_ref()).unwrap(), vec![0, 2]);
}

#[test]
fn a_dimension_mismatch_is_an_error() {
    // `point` is indexed three-dimensional; a one-dimensional box cannot be
    // compared against it, exactly like Lucene's `numIndexDimensions` check.
    let directory = index(&[int_point::point_indexable_fields("point", &[1, 2, 3]).unwrap()]);
    let query = int_point::new_range_query("point", 1, 1);
    assert!(hits(&directory, query.as_ref()).is_err());
}

#[test]
fn a_single_dimension_int_point_round_trips_through_the_field_helper() {
    // The one-dimensional constructor is the same field the module builds.
    let directory = index(&[
        vec![Field::int_point("point", 3)],
        vec![Field::int_point("point", 7)],
    ]);
    let query = int_point::new_exact_query("point", 3);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_set_query_matches_any_listed_value_and_dedupes_it() {
    let directory = index(&[
        vec![Field::int_point("point", 3)],
        vec![Field::int_point("point", 5)],
        vec![Field::int_point("point", 7)],
    ]);
    let query = int_point::new_set_query("point", [3, 7, 3, 9]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);

    let empty = int_point::new_set_query("point", std::iter::empty::<i32>());
    assert_eq!(hits(&directory, empty.as_ref()).unwrap(), Vec::<i32>::new());
}

#[test]
fn a_long_range_is_inclusive_on_both_ends() {
    let directory = index(&[
        vec![Field::long_point("point", -100)],
        vec![Field::long_point("point", 0)],
        vec![Field::long_point("point", 100)],
    ]);
    let inclusive = long_point::new_range_query("point", -100, 0);
    assert_eq!(hits(&directory, inclusive.as_ref()).unwrap(), vec![0, 1]);

    // An exclusive range starts after the lower bound.
    let exclusive = long_point::new_range_query("point", -99, 0);
    assert_eq!(hits(&directory, exclusive.as_ref()).unwrap(), vec![1]);
}

#[test]
fn a_float_exclusive_range_uses_next_up() {
    let directory = index(&[
        vec![Field::float_point("point", 1.0)],
        vec![Field::float_point("point", 2.0)],
    ]);
    let inclusive = float_point::new_range_query("point", 1.0, 2.0);
    assert_eq!(hits(&directory, inclusive.as_ref()).unwrap(), vec![0, 1]);

    let exclusive = float_point::new_range_query(
        "point",
        float_point::next_up(1.0),
        float_point::next_down(2.0),
    );
    assert_eq!(
        hits(&directory, exclusive.as_ref()).unwrap(),
        Vec::<i32>::new()
    );
}

#[test]
fn a_double_point_matches_through_its_bits() {
    let directory = index(&[
        vec![Field::double_point("point", 2.5)],
        vec![Field::double_point("point", -2.5)],
    ]);
    let query = double_point::new_set_query("point", [-2.5, 2.5]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);

    // A set built from the exact value likewise finds it.
    let exact = double_point::new_exact_query("point", 2.5);
    assert_eq!(hits(&directory, exact.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_deleted_document_is_not_reported() {
    let directory = index(&[
        vec![Field::int_point("point", 3)],
        vec![Field::int_point("point", 7)],
    ]);
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    writer.delete_documents("id", "0");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = int_point::new_set_query("point", [3, 7]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn hits_are_translated_across_segments() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [3, 7, 11] {
        let mut document = Document::new();
        document.add(Field::int_point("point", value));
        writer.add_document(document).unwrap();
        // A commit per document yields one segment per value.
        writer.commit().unwrap();
    }
    writer.close().unwrap();

    let query = int_point::new_range_query("point", 3, 7);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}
