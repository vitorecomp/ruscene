//! `InetAddressPoint` queries answered against a real index, end to end.
//!
//! These complement the Java oracle (`tools/document/inet_point_oracle.sh`):
//! that one checks the answers of many queries against Lucene's own, while
//! these check the plumbing the oracle cannot reach — a deleted document and
//! more than one segment.

use std::net::IpAddr;

use ruscene::document::inet_address_point;
use ruscene::document::{Document, Field};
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

/// Writes one document per address list and returns the directory holding them.
fn index(addresses: &[Vec<IpAddr>]) -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (id, values) in addresses.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::string("id", id.to_string()));
        for value in values {
            document.add(Field::inet_address_point("address", *value));
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    directory
}

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

/// Four documents: `1.2.3.4`, `1.2.3.200`, `2001:db8::1`, and one holding both
/// `10.0.0.1` and `2001:db8::ffff`.
fn addresses() -> Vec<Vec<IpAddr>> {
    vec![
        vec![ip("1.2.3.4")],
        vec![ip("1.2.3.200")],
        vec![ip("2001:db8::1")],
        vec![ip("10.0.0.1"), ip("2001:db8::ffff")],
    ]
}

#[test]
fn an_exact_query_matches_one_address() {
    let directory = index(&addresses());
    let query = inet_address_point::new_exact_query("address", ip("1.2.3.4"));
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);

    // A different host in the same subnet does not match.
    let missing = inet_address_point::new_exact_query("address", ip("1.2.3.5"));
    assert_eq!(
        hits(&directory, missing.as_ref()).unwrap(),
        Vec::<i32>::new()
    );
}

#[test]
fn an_ipv4_address_is_matched_through_its_mapped_form() {
    // Indexing 1.2.3.4 stores ::ffff:1.2.3.4, and a query written either way
    // finds it, since both encode to the same sixteen bytes.
    let directory = index(&addresses());
    let query = inet_address_point::new_exact_query("address", ip("::ffff:1.2.3.4"));
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0]);
}

#[test]
fn a_prefix_query_covers_the_host_bits() {
    let directory = index(&addresses());
    let subnet = inet_address_point::new_prefix_query("address", ip("1.2.3.4"), 24).unwrap();
    assert_eq!(hits(&directory, subnet.as_ref()).unwrap(), vec![0, 1]);

    let host = inet_address_point::new_prefix_query("address", ip("1.2.3.4"), 32).unwrap();
    assert_eq!(hits(&directory, host.as_ref()).unwrap(), vec![0]);

    // A /0 prefix over an IPv6 address is the whole address space; over an IPv4
    // address it is only that family's mapped range.
    let everything = inet_address_point::new_prefix_query("address", ip("2001:db8::1"), 0).unwrap();
    assert_eq!(
        hits(&directory, everything.as_ref()).unwrap(),
        vec![0, 1, 2, 3]
    );
    let mapped = inet_address_point::new_prefix_query("address", ip("1.2.3.4"), 0).unwrap();
    assert_eq!(hits(&directory, mapped.as_ref()).unwrap(), vec![0, 1, 3]);
}

#[test]
fn a_prefix_query_rejects_an_out_of_range_length() {
    assert!(inet_address_point::new_prefix_query("address", ip("1.2.3.4"), 33).is_err());
    assert!(inet_address_point::new_prefix_query("address", ip("2001:db8::1"), 129).is_err());
    assert!(inet_address_point::new_prefix_query("address", ip("2001:db8::1"), 128).is_ok());
}

#[test]
fn a_range_query_is_inclusive_on_both_ends() {
    let directory = index(&addresses());
    let query = inet_address_point::new_range_query("address", ip("1.2.3.4"), ip("1.2.3.200"));
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);

    // The exclusive range between the two hosts excludes both.
    let between = inet_address_point::new_range_query(
        "address",
        inet_address_point::next_up(ip("1.2.3.4")).unwrap(),
        inet_address_point::next_down(ip("1.2.3.200")).unwrap(),
    );
    assert_eq!(
        hits(&directory, between.as_ref()).unwrap(),
        Vec::<i32>::new()
    );
}

#[test]
fn a_range_query_spans_both_address_families() {
    // An IPv4 address sits low in the mapped space, so a range from the minimum
    // address reaches every IPv4 document but no IPv6 one.
    let directory = index(&addresses());
    let ipv4 = inet_address_point::new_range_query("address", ip("::"), ip("::ffff:ffff:ffff"));
    assert_eq!(hits(&directory, ipv4.as_ref()).unwrap(), vec![0, 1, 3]);
}

#[test]
fn a_set_query_matches_any_listed_address() {
    let directory = index(&addresses());
    let query = inet_address_point::new_set_query("address", &[ip("1.2.3.4"), ip("2001:db8::1")]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 2]);

    let empty = inet_address_point::new_set_query("address", &[]);
    assert_eq!(hits(&directory, empty.as_ref()).unwrap(), Vec::<i32>::new());
}

#[test]
fn a_document_matches_when_any_of_its_addresses_does() {
    // Document 3 holds 10.0.0.1 and 2001:db8::ffff; each half of this set query
    // finds it, and it is reported once.
    let directory = index(&addresses());
    let query =
        inet_address_point::new_set_query("address", &[ip("10.0.0.1"), ip("2001:db8::ffff")]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![3]);
}

#[test]
fn a_deleted_document_is_not_reported() {
    let directory = index(&addresses());
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    writer.delete_documents("id", "3");
    writer.commit().unwrap();
    writer.close().unwrap();

    let query = inet_address_point::new_set_query("address", &[ip("10.0.0.1")]);
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), Vec::<i32>::new());
}

#[test]
fn hits_are_translated_across_segments() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for values in addresses() {
        let mut document = Document::new();
        document.add(Field::stored("id", "x"));
        for value in &values {
            document.add(Field::inet_address_point("address", *value));
        }
        writer.add_document(document).unwrap();
        // A commit per document yields one segment per address group.
        writer.commit().unwrap();
    }
    writer.close().unwrap();

    let query = inet_address_point::new_prefix_query("address", ip("1.2.3.4"), 24).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![0, 1]);
}

#[test]
fn stepping_an_address_by_one_hits_the_neighbours() {
    // `next_up`/`next_down` step the mapped encoding, so an exclusive range can
    // be written to include exactly one of two adjacent hosts.
    let directory = index(&addresses());
    let exclusive = inet_address_point::new_range_query(
        "address",
        inet_address_point::next_up(ip("1.2.3.4")).unwrap(),
        ip("1.2.3.200"),
    );
    assert_eq!(hits(&directory, exclusive.as_ref()).unwrap(), vec![1]);
}
