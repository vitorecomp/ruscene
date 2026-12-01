//! Binary point fields and their exact, range and set queries, answered
//! against a real index.
//!
//! These complement the Java oracle (`tools/document/binary_point_oracle.sh`):
//! that one checks the answers of many queries against Lucene's own, while
//! these check the plumbing the oracle cannot reach — deleted documents,
//! several segments, more than one point per document, and the width-mismatch
//! error.

use ruscene::document::binary_point;
use ruscene::document::{Document, Field};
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

/// A one-byte binary point as a single field.
fn one_byte(name: &str, value: u8) -> Field {
    Field::binary_point(name, &[&[value]]).unwrap()
}

#[test]
fn an_exact_query_matches_only_that_value() {
    let directory = index(&[
        vec![one_byte("p", 0x00)],
        vec![one_byte("p", 0x7f)],
        vec![one_byte("p", 0x80)],
        vec![one_byte("p", 0xff)],
    ]);
    let query = binary_point::new_exact_query("p", &[0x80]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![2]);
}

#[test]
fn a_range_query_uses_unsigned_byte_order() {
    // 0x7f and 0x80 are adjacent in unsigned order, but 0x80 would sort below
    // 0x00 if the bytes were treated as signed.
    let directory = index(&[
        vec![one_byte("p", 0x00)],
        vec![one_byte("p", 0x01)],
        vec![one_byte("p", 0x7f)],
        vec![one_byte("p", 0x80)],
        vec![one_byte("p", 0xff)],
    ]);
    let query = binary_point::new_range_query("p", &[0x7f], &[0x80]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![2, 3]);

    let everything = binary_point::new_range_query("p", &[0x00], &[0xff]).unwrap();
    assert_eq!(
        hits(&directory, everything.as_ref()).unwrap(),
        vec![0, 1, 2, 3, 4]
    );
}

#[test]
fn a_multi_byte_range_compares_the_whole_run() {
    let directory = index(&[
        vec![Field::binary_point("p", &[&[0x00, 0x00]]).unwrap()],
        vec![Field::binary_point("p", &[&[0x00, 0xff]]).unwrap()],
        vec![Field::binary_point("p", &[&[0xff, 0x00]]).unwrap()],
        vec![Field::binary_point("p", &[&[0xff, 0xff]]).unwrap()],
    ]);
    // A range that catches only the low half of the first byte.
    let query = binary_point::new_range_query("p", &[0x00, 0xff], &[0x00, 0xff]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn a_two_dimensional_range_needs_every_dimension_in_bounds() {
    let directory = index(&[
        // Inside the query box on both dimensions.
        vec![Field::binary_point("p", &[&[0x10], &[0x10]]).unwrap()],
        // Inside on the first dimension, outside on the second.
        vec![Field::binary_point("p", &[&[0x10], &[0xff]]).unwrap()],
        // Outside on the first dimension.
        vec![Field::binary_point("p", &[&[0xff], &[0x10]]).unwrap()],
    ]);
    let lower: &[&[u8]] = &[&[0x00], &[0x00]];
    let upper: &[&[u8]] = &[&[0x80], &[0x80]];
    let query = binary_point::new_range_query_dims("p", lower, upper).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_set_query_matches_any_listed_value() {
    let directory = index(&[
        vec![one_byte("p", 0x00)],
        vec![one_byte("p", 0x01)],
        vec![one_byte("p", 0x02)],
        vec![one_byte("p", 0x03)],
    ]);
    let values: &[&[u8]] = &[&[0x03], &[0x01]];
    let query = binary_point::new_set_query("p", values).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1, 3]);
}

#[test]
fn a_document_matches_when_any_of_its_points_does() {
    // Document 0 holds two points; only the second is in the set.
    let directory = index(&[
        vec![one_byte("p", 0x00), one_byte("p", 0x40)],
        vec![one_byte("p", 0x10)],
    ]);
    let values: &[&[u8]] = &[&[0x40]];
    let query = binary_point::new_set_query("p", values).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn raw_bytes_survive_the_round_trip_through_the_index() {
    // The value travels as hex and must decode back to exactly these bytes; a
    // re-encoding would change the sort order and the answers.
    let directory = index(&[
        vec![Field::binary_point("p", &[&[0xde, 0xad, 0xbe, 0xef]]).unwrap()],
        vec![Field::binary_point("p", &[&[0xde, 0xad, 0xbe, 0xf0]]).unwrap()],
    ]);
    let query = binary_point::new_exact_query("p", &[0xde, 0xad, 0xbe, 0xef]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_width_mismatch_is_an_error() {
    // The field is one byte wide; a two-byte query cannot be compared.
    let directory = index(&[vec![one_byte("p", 0x00)]]);
    let query = binary_point::new_range_query("p", &[0x00, 0x00], &[0xff, 0xff]).unwrap();
    assert!(hits(&directory, query.as_ref()).is_err());
}

#[test]
fn a_deleted_document_is_not_reported() {
    let directory = index(&[vec![one_byte("p", 0x01)], vec![one_byte("p", 0x02)]]);
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    writer.delete_documents("id", "0");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = binary_point::new_range_query("p", &[0x00], &[0xff]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![1]);
}

#[test]
fn hits_are_translated_across_segments() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [0x01u8, 0x80, 0xf0] {
        let mut document = Document::new();
        document.add(one_byte("p", value));
        writer.add_document(document).unwrap();
        // A commit per document yields one segment per value.
        writer.commit().unwrap();
    }
    writer.close().unwrap();

    let query = binary_point::new_range_query("p", &[0x00], &[0x7f]).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}
