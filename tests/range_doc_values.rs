//! Range doc values, answered against a real index.
//!
//! These complement the Java oracle (`tools/document/range_doc_values_oracle.sh`):
//! that one compares many queries against Lucene's own, while these check the
//! plumbing the oracle cannot reach — deletions, several ranges per document,
//! the pairing with the indexed query, and the errors for a binary value of the
//! wrong width or a query relation other than INTERSECTS.

use ruscene::document::{
    Document, Field, RangeKind, double_range, float_range, int_range, long_range, range_doc_values,
};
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

#[test]
fn a_stored_range_indexes_as_its_packed_bytes() {
    let directory = index(&[vec![
        int_range::doc_values_field("span", &[-10], &[10]).unwrap(),
    ]]);
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let packed = reader.binary_doc_value(0, "span").unwrap();
    assert_eq!(packed, int_range::encode(&[-10], &[10]).unwrap());
}

#[test]
fn an_intersecting_query_matches_overlapping_ranges() {
    let directory = index(&[
        vec![int_range::doc_values_field("span", &[-10], &[10]).unwrap()],
        vec![int_range::doc_values_field("span", &[5], &[20]).unwrap()],
        vec![int_range::doc_values_field("span", &[100], &[200]).unwrap()],
        vec![], // no range at all
    ]);
    let query = int_range::new_slow_intersects_query("span", &[0], &[7]).unwrap();
    // Document 0 [-10, 10] and 1 [5, 20] both overlap [0, 7].
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn an_adjacent_range_intersects() {
    let directory = index(&[
        vec![int_range::doc_values_field("span", &[0], &[5]).unwrap()],
        vec![int_range::doc_values_field("span", &[5], &[10]).unwrap()],
        vec![int_range::doc_values_field("span", &[6], &[10]).unwrap()],
    ]);
    // Ranges that merely touch — 5 is in both — still intersect.
    let query = int_range::new_slow_intersects_query("span", &[5], &[5]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn a_multi_dimension_range_needs_every_dimension_to_overlap() {
    let directory = index(&[
        // Overlaps on both dimensions.
        vec![int_range::doc_values_field("span", &[0, 0], &[10, 10]).unwrap()],
        // Overlaps on the first dimension only.
        vec![int_range::doc_values_field("span", &[0, 50], &[10, 60]).unwrap()],
    ]);
    let query = int_range::new_slow_intersects_query("span", &[5, 5], &[6, 6]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn the_other_kinds_intersect_too() {
    let directory = index(&[
        vec![
            long_range::doc_values_field("longs", &[1_000_000_000_000], &[2_000_000_000_000])
                .unwrap(),
        ],
        vec![float_range::doc_values_field("floats", &[1.0], &[2.0]).unwrap()],
        vec![double_range::doc_values_field("doubles", &[100.0], &[200.0]).unwrap()],
    ]);
    // A field's binary doc values must all be the same width, so each kind has
    // its own field name.
    let long_query =
        long_range::new_slow_intersects_query("longs", &[1_500_000_000_000], &[1_600_000_000_000])
            .unwrap();
    assert_eq!(hits(&directory, long_query.as_ref()).unwrap(), vec![0]);
    let float_query = float_range::new_slow_intersects_query("floats", &[1.5], &[1.6]).unwrap();
    assert_eq!(hits(&directory, float_query.as_ref()).unwrap(), vec![1]);
    let double_query =
        double_range::new_slow_intersects_query("doubles", &[150.0], &[160.0]).unwrap();
    assert_eq!(hits(&directory, double_query.as_ref()).unwrap(), vec![2]);
}

#[test]
fn several_ranges_on_one_document_all_count() {
    let directory = index(&[vec![
        int_range::doc_values_field("span", &[0], &[1]).unwrap(),
        int_range::doc_values_field("span", &[50], &[60]).unwrap(),
    ]]);
    // The second range is the one that overlaps.
    let query = int_range::new_slow_intersects_query("span", &[55], &[56]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_doc_values_query_agrees_with_its_indexed_twin() {
    // The documented pairing: index both and check the doc-values query matches
    // the same documents as the points query.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (min, max) in [(-10, 10), (5, 20), (100, 200), (0, 7)] {
        let mut document = Document::new();
        for field in int_range::point_indexable_fields("span", &[min], &[max]).unwrap() {
            document.add(field);
        }
        document.add(int_range::doc_values_field("span", &[min], &[max]).unwrap());
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let indexed = int_range::new_intersects_query("span", &[0], &[7]).unwrap();
    let doc_values = int_range::new_slow_intersects_query("span", &[0], &[7]).unwrap();
    assert_eq!(
        hits(&directory, indexed.as_ref()).unwrap(),
        hits(&directory, doc_values.as_ref()).unwrap()
    );
    // Both find documents 0 [-10, 10], 1 [5, 20] and 3 [0, 7].
    assert_eq!(hits(&directory, indexed.as_ref()).unwrap(), vec![0, 1, 3]);
}

#[test]
fn a_deleted_document_stops_matching() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for min in [0, 100] {
        let mut document = Document::new();
        document.add(Field::string("id", min.to_string()));
        document.add(int_range::doc_values_field("span", &[min], &[min + 10]).unwrap());
        writer.add_document(document).unwrap();
    }
    // A delete-by-term only sees committed documents.
    writer.commit().unwrap();
    writer.delete_documents("id", "0");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = int_range::new_slow_intersects_query("span", &[0], &[1000]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn a_missing_field_stops_matching() {
    let directory = index(&[
        vec![int_range::doc_values_field("span", &[0], &[10]).unwrap()],
        vec![],
    ]);
    let query = int_range::new_slow_intersects_query("span", &[-1000], &[1000]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_non_intersects_relation_is_rejected() {
    // Lucene only implements INTERSECTS over doc values, and a query that asks
    // for another relation throws rather than answering wrongly.
    assert!(
        range_doc_values::RangeDocValuesQuery::new(
            "span",
            int_range::encode(&[0], &[10]).unwrap(),
            1,
            ruscene::document::QueryType::Within,
            RangeKind::Int,
        )
        .is_err()
    );
}

#[test]
fn a_range_of_the_wrong_width_is_rejected() {
    // A binary doc value that is not a whole range of the query's width cannot
    // be compared, and the query says so rather than reading out of bounds.
    let directory = index(&[vec![Field::binary_doc_values("span", &[0, 1, 2])]]);
    let query = int_range::new_slow_intersects_query("span", &[0], &[10]).unwrap();
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert!(query.matches(&IndexSearcher::new(reader)).is_err());
}
