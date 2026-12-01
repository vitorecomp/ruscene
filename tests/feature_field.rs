//! Feature fields and their scoring queries, answered against a real index.
//!
//! These complement the Java oracle (`tools/document/feature_field_oracle.sh`):
//! that one checks the scores of many queries against Lucene's own, while these
//! check the plumbing the oracle cannot reach — how a feature is stored, how it
//! combines with other clauses, and the index-derived pivot.

use ruscene::document::feature_field;
use ruscene::document::{Document, Field};
use ruscene::error::Result;
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{BooleanQuery, IndexSearcher, Occur, Query, TermQuery};
use ruscene::store::RamDirectory;

/// The field features are stored in.
const FIELD: &str = "features";

/// Writes one document per feature list and returns the directory.
fn index(groups: &[&[(&str, f32)]]) -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (id, group) in groups.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::string("id", id.to_string()));
        for (name, value) in group.iter() {
            document.add(feature_field::feature_field(FIELD, *name, *value).unwrap());
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    directory
}

/// The `(doc, score)` pairs a query matches, ascending by document.
fn hits(directory: &RamDirectory, query: &dyn Query) -> Result<Vec<(i32, f32)>> {
    let reader = IndexReader::open(Box::new(directory.clone()))?;
    let mut hits = query.matches(&IndexSearcher::new(reader))?;
    hits.sort_unstable_by_key(|&(doc, _)| doc);
    Ok(hits)
}

#[test]
fn a_linear_query_scores_the_stored_feature() {
    let directory = index(&[
        &[("pagerank", 4.0)],
        &[("pagerank", 8.0)],
        &[("quality", 1.0)],
    ]);
    let query = feature_field::new_linear_query(FIELD, "pagerank", 1.0).unwrap();
    // The third document carries no pagerank, so it does not match.
    assert_eq!(
        hits(&directory, query.as_ref()).unwrap(),
        vec![(0, 4.0), (1, 8.0)]
    );
}

#[test]
fn a_weight_scales_every_score() {
    let directory = index(&[&[("pagerank", 4.0)]]);
    let query = feature_field::new_linear_query(FIELD, "pagerank", 2.5).unwrap();
    assert_eq!(hits(&directory, query.as_ref()).unwrap(), vec![(0, 10.0)]);
}

#[test]
fn the_functions_score_their_formulas() {
    let directory = index(&[&[("pagerank", 3.0)]]);
    // Saturation scores half the weight at its pivot.
    let saturation = feature_field::new_saturation_query(FIELD, "pagerank", 1.0, 3.0).unwrap();
    assert_eq!(
        hits(&directory, saturation.as_ref()).unwrap(),
        vec![(0, 0.5)]
    );
    // Log with a = 1 turns a feature of e - 1 into 1.
    let log = feature_field::new_log_query(FIELD, "pagerank", 1.0, 1.0).unwrap();
    let score = hits(&directory, log.as_ref()).unwrap()[0].1;
    assert!((score - (1.0f32 + 3.0f32).ln()).abs() < 1e-6);
}

#[test]
fn a_sigmoid_query_scores_half_the_weight_at_its_pivot() {
    let directory = index(&[&[("pagerank", 3.0)]]);
    let query = feature_field::new_sigmoid_query(FIELD, "pagerank", 2.0, 3.0, 2.0).unwrap();
    let score = hits(&directory, query.as_ref()).unwrap()[0].1;
    assert!((score - 1.0).abs() < 1e-6, "{score}");
}

#[test]
fn the_default_saturation_pivot_comes_from_the_index() {
    let directory = index(&[
        &[("pagerank", 1.0)],
        &[("pagerank", 4.0)],
        &[("pagerank", 16.0)],
    ]);
    let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
    let searcher = IndexSearcher::new(reader);
    let pivot = feature_field::compute_pivot_feature_value(&searcher, FIELD, "pagerank");
    assert!(pivot > 1.0 && pivot < 16.0, "pivot {pivot}");

    let default = feature_field::new_saturation_query_default(FIELD, "pagerank");
    let explicit = feature_field::new_saturation_query(FIELD, "pagerank", 1.0, pivot).unwrap();
    assert_eq!(
        hits(&directory, default.as_ref()).unwrap(),
        hits(&directory, explicit.as_ref()).unwrap()
    );
}

#[test]
fn a_feature_combines_with_a_normal_clause() {
    // The documented use: a query-dependent term clause plus a query-independent
    // feature clause, added as a SHOULD of a BooleanQuery.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [10.0f32, 1.0] {
        let mut document = Document::new();
        document.add(Field::text("body", "apache lucene"));
        document.add(feature_field::feature_field(FIELD, "pagerank", value).unwrap());
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let mut boolean = BooleanQuery::new();
    boolean.add(Occur::Should, Box::new(TermQuery::new("body", "lucene")));
    boolean.add(
        Occur::Should,
        feature_field::new_linear_query(FIELD, "pagerank", 1.0).unwrap(),
    );
    let hits = hits(&directory, &boolean).unwrap();
    // Both documents match the term; the feature adds to their score, and the
    // higher feature scores higher.
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|(_, score)| *score > 0.0));
    assert!(hits[0].1 > hits[1].1);
}

#[test]
fn a_feature_field_is_stored_as_a_term_frequency() {
    let directory = index(&[&[("pagerank", 4.0)]]);
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.doc_freq(FIELD, "pagerank"), 1);
    let frequencies = reader.term_frequencies(FIELD, "pagerank").unwrap();
    assert_eq!(frequencies.len(), 1);
    let decoded = feature_field::decode_feature_value(frequencies[0].1 as f32);
    assert_eq!(decoded, 4.0);
}

#[test]
fn a_feature_field_can_store_term_vectors() {
    let directory = {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        let mut document = Document::new();
        document
            .add(feature_field::feature_field_with_vectors(FIELD, "pagerank", 4.0, true).unwrap());
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
        writer.close().unwrap();
        directory
    };
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let vector = reader.term_vector(0, FIELD).unwrap();
    assert!(vector.terms.iter().any(|term| term.term == "pagerank"));
}

#[test]
fn an_explanation_reports_the_feature_value() {
    let directory = index(&[&[("pagerank", 4.0)]]);
    let query = feature_field::new_linear_query(FIELD, "pagerank", 1.0).unwrap();
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let explanation = query.explain(&IndexSearcher::new(reader), 0).unwrap();
    assert_eq!(explanation.value(), 4.0);
    assert!(
        explanation
            .details()
            .iter()
            .any(|detail| detail.value() == 4.0)
    );
}

#[test]
fn an_invalid_feature_value_is_rejected() {
    assert!(feature_field::feature_field(FIELD, "pagerank", 0.0).is_err());
    assert!(feature_field::feature_field(FIELD, "pagerank", -1.0).is_err());
    assert!(feature_field::feature_field(FIELD, "pagerank", f32::NAN).is_err());
    assert!(feature_field::feature_field(FIELD, "pagerank", f32::INFINITY).is_err());
}
