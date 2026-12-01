//! End-to-end tests for per-position payloads flowing through the indexing,
//! storing and merging pipeline.

use ruscene::analysis::{
    DelimitedPayloadTokenFilter, PayloadEncoder, TokenizerAnalyzer, WhitespaceTokenizer,
    decode_float_payload,
};
use ruscene::document::{Document, Field};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::store::RamDirectory;

/// A whitespace tokenizer plus a delimited-payload filter turns each
/// `term|weight` token into a term carrying an encoded payload.
fn payload_analyzer() -> TokenizerAnalyzer {
    TokenizerAnalyzer::new(WhitespaceTokenizer::new())
        .with_filter(DelimitedPayloadTokenFilter::new(PayloadEncoder::Float))
}

#[test]
fn payloads_round_trip_through_the_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(payload_analyzer())),
        Box::new(directory.clone()),
    );

    let mut document = Document::new();
    document.add(Field::text_with_payloads(
        "body",
        "fox|1.5 quick|2.5 fox|3.5",
    ));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // The payload text is stripped from the term and decoded back out of the
    // stored bytes; `None` marks a position with no payload.
    let postings = reader.postings_with_payloads("body", "fox").unwrap();
    assert_eq!(postings.len(), 1);
    assert_eq!(postings[0].freq, 2);
    assert_eq!(postings[0].positions, vec![0, 2]);
    assert_eq!(
        decode_float_payload(postings[0].payloads[0].as_ref().unwrap().as_slice()),
        1.5
    );
    assert_eq!(
        decode_float_payload(postings[0].payloads[1].as_ref().unwrap().as_slice()),
        3.5
    );

    let quick = reader.postings_with_payloads("body", "quick").unwrap();
    assert_eq!(quick[0].positions, vec![1]);
    assert_eq!(
        decode_float_payload(quick[0].payloads[0].as_ref().unwrap().as_slice()),
        2.5
    );
}

#[test]
fn a_position_without_a_delimiter_has_no_payload() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(payload_analyzer())),
        Box::new(directory.clone()),
    );

    let mut document = Document::new();
    document.add(Field::text_with_payloads("body", "plain fox|4.5"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // A token with no delimiter has its payload cleared.
    let plain = reader.postings_with_payloads("body", "plain").unwrap();
    assert_eq!(plain[0].positions, vec![0]);
    assert!(plain[0].payloads[0].is_none());

    let fox = reader.postings_with_payloads("body", "fox").unwrap();
    assert_eq!(
        decode_float_payload(fox[0].payloads[0].as_ref().unwrap().as_slice()),
        4.5
    );
}

#[test]
fn payloads_survive_a_merge() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(payload_analyzer())),
        Box::new(directory.clone()),
    );
    for value in ["fox|1.5", "fox|2.5"] {
        let mut document = Document::new();
        document.add(Field::text_with_payloads("body", value));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let postings = reader.postings_with_payloads("body", "fox").unwrap();
    assert_eq!(postings.len(), 2);
    let weights: Vec<f32> = postings
        .iter()
        .map(|posting| decode_float_payload(posting.payloads[0].as_ref().unwrap().as_slice()))
        .collect();
    assert_eq!(weights, vec![1.5, 2.5]);
}
