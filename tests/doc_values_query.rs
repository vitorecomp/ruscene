//! Doc-values queries, answered against a real index.
//!
//! These complement the Java oracle (`tools/document/doc_values_query_oracle.sh`):
//! that one compares many queries against Lucene's own, while these check the
//! plumbing the oracle cannot reach — deletions, merging, the pairing with the
//! field-existence query, and the rewrite cases.

use ruscene::document::doc_values_query;
use ruscene::document::{
    Document, Field, NumericDocValuesRangeQuery, SortedSetDocValuesRangeQuery,
};
use ruscene::error::Result;
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{FieldExistsQuery, IndexSearcher, Query};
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
fn a_numeric_doc_values_range_matches_only_documents_with_a_value() {
    let directory = index(&[
        vec![Field::numeric("n", 0)],
        vec![Field::numeric("n", 5)],
        vec![], // no value at all
        vec![Field::numeric("n", -3)],
    ]);
    // The zero the first document stores is the value an untracked presence bit
    // would confuse with the missing document.
    let query = doc_values_query::numeric_slow_range_query("n", 0, 0);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);

    let query = doc_values_query::numeric_slow_range_query("n", -10, 10);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1, 3]);
}

#[test]
fn a_numeric_doc_values_set_matches_only_documents_with_a_value() {
    let directory = index(&[
        vec![Field::numeric("n", 0)],
        vec![Field::numeric("n", 5)],
        vec![],
    ]);
    let query = doc_values_query::numeric_slow_set_query("n", [0, 7]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);

    // An empty set matches nothing.
    let query = doc_values_query::numeric_slow_set_query("n", []);
    assert!(hits(&directory, query.as_ref()).unwrap().is_empty());
}

#[test]
fn a_multi_valued_numeric_column_matches_when_any_value_is_in_range() {
    let directory = index(&[
        vec![
            Field::sorted_numeric("sn", 1),
            Field::sorted_numeric("sn", 10),
            Field::sorted_numeric("sn", 100),
        ],
        vec![Field::sorted_numeric("sn", 50)],
        vec![],
    ]);
    let query = doc_values_query::numeric_slow_range_query("sn", 2, 20);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);

    let query = doc_values_query::numeric_slow_set_query("sn", [100, -1]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn an_empty_numeric_range_matches_nothing() {
    let directory = index(&[vec![Field::numeric("n", 5)]]);
    let query = doc_values_query::numeric_slow_range_query("n", 6, 4);
    assert!(hits(&directory, query.as_ref()).unwrap().is_empty());
}

#[test]
fn the_full_numeric_range_matches_whatever_field_exists_does() {
    let directory = index(&[vec![Field::numeric("n", 5)], vec![]]);
    let full = doc_values_query::numeric_slow_range_query("n", i64::MIN, i64::MAX);
    let exists = FieldExistsQuery::new("n");
    assert_eq!(
        hits(&directory, full.as_ref()).unwrap(),
        hits(&directory, &exists).unwrap()
    );
    assert_eq!(hits(&directory, full.as_ref()).unwrap(), vec![0]);
}

#[test]
fn field_exists_sees_a_numeric_doc_values_field() {
    let directory = index(&[vec![Field::numeric("n", 0)], vec![]]);
    let exists = FieldExistsQuery::new("n");
    assert_eq!(hits(&directory, &exists).unwrap(), vec![0]);
}

#[test]
fn a_sorted_doc_values_range_honours_its_inclusiveness() {
    let directory = index(&[
        vec![Field::sorted("s", "apple")],
        vec![Field::sorted("s", "mango")],
        vec![],
        vec![Field::sorted("s", "zebra")],
    ]);
    let query = doc_values_query::sorted_set_slow_range_query(
        "s",
        Some("apple"),
        Some("mango"),
        true,
        true,
    );
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);

    let query = doc_values_query::sorted_set_slow_range_query(
        "s",
        Some("apple"),
        Some("mango"),
        false,
        false,
    );
    assert!(hits(&directory, query.as_ref()).unwrap().is_empty());
}

#[test]
fn an_unbounded_sorted_range_matches_whatever_field_exists_does() {
    let directory = index(&[vec![Field::sorted("s", "apple")], vec![]]);
    let lower: Option<String> = None;
    let upper: Option<String> = None;
    let query = doc_values_query::sorted_set_slow_range_query("s", lower, upper, true, true);
    let exists = FieldExistsQuery::new("s");
    assert_eq!(
        hits(&directory, query.as_ref()).unwrap(),
        hits(&directory, &exists).unwrap()
    );
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_sorted_set_matches_when_any_term_is_in_the_set() {
    let directory = index(&[
        vec![
            Field::sorted_set("ss", "green"),
            Field::sorted_set("ss", "red"),
        ],
        vec![Field::sorted_set("ss", "blue")],
        vec![],
    ]);
    let query = doc_values_query::sorted_set_slow_set_query("ss", ["red", "yellow"]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);

    let query =
        doc_values_query::sorted_set_slow_range_query("ss", Some("blue"), Some("red"), true, true);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn an_exact_query_is_the_degenerate_range() {
    let directory = index(&[vec![Field::numeric("n", 5)], vec![Field::numeric("n", 6)]]);
    let query = doc_values_query::numeric_slow_exact_query("n", 5);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);

    let query = doc_values_query::sorted_set_slow_exact_query("s", "apple");
    assert!(hits(&directory, query.as_ref()).unwrap().is_empty());
}

#[test]
fn a_deleted_document_stops_matching() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [5, 50] {
        let mut document = Document::new();
        document.add(Field::string("id", value.to_string()));
        document.add(Field::numeric("n", value));
        writer.add_document(document).unwrap();
    }
    // A delete-by-term only sees committed documents.
    writer.commit().unwrap();
    writer.delete_documents("id", "5");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = doc_values_query::numeric_slow_range_query("n", 0, 100);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn a_merged_index_keeps_the_missing_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // One segment per commit, then a merge into one.
    writer
        .add_document({
            let mut document = Document::new();
            document.add(Field::numeric("n", 0));
            document
        })
        .unwrap();
    writer.commit().unwrap();
    writer.add_document(Document::new()).unwrap();
    writer.commit().unwrap();
    writer
        .add_document({
            let mut document = Document::new();
            document.add(Field::numeric("n", 40));
            document
        })
        .unwrap();
    writer.force_merge().unwrap();
    writer.close().unwrap();

    let query = doc_values_query::numeric_slow_range_query("n", 0, 0);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn the_query_types_report_their_parts() {
    let query = NumericDocValuesRangeQuery::new("n", 5, 10);
    assert_eq!(query.field(), "n");
    assert_eq!(query.lower_value(), 5);
    assert_eq!(query.upper_value(), 10);
    assert_eq!(query.describe(), "n:[5 TO 10]");

    let query = SortedSetDocValuesRangeQuery::new("s", Some("apple".to_string()), None, true, true);
    // The unbounded upper end clears its inclusiveness bit, as in Lucene.
    assert!(query.upper_value().is_none());
    assert!(!query.upper_inclusive());
    assert_eq!(query.describe(), "s:[apple TO *}");
}
