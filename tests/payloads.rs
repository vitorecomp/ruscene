//! End-to-end tests for per-position payloads flowing through the indexing,
//! storing and merging pipeline.

use ruscene::analysis::{
    DelimitedPayloadTokenFilter, PayloadEncoder, TokenizerAnalyzer, WhitespaceTokenizer,
    decode_float_payload, encode_float_payload,
};
use ruscene::document::{Document, Field};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::store::RamDirectory;
use ruscene::util::BytesRef;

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

/// Builds a searcher over two documents whose `body` field carries float
/// payloads: doc 0 has `fox` weights 1 and 2, doc 1 has weights 4 and 8.
fn payload_searcher() -> ruscene::search::IndexSearcher {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(payload_analyzer())),
        Box::new(directory.clone()),
    );
    for value in ["fox|1 fox|2", "fox|4 fox|8"] {
        let mut document = Document::new();
        document.add(Field::text_with_payloads("body", value));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    ruscene::search::IndexSearcher::new(reader)
}

fn payload_query(
    function: Box<dyn ruscene::search::PayloadFunction>,
) -> ruscene::search::PayloadScoreQuery {
    ruscene::search::PayloadScoreQuery::new(
        Box::new(ruscene::search::SpanTermQuery::new("body", "fox")),
        function,
        ruscene::search::PayloadDecoder::Float,
        false,
    )
}

#[test]
fn payload_function_averages_payload_scores() {
    use ruscene::search::AveragePayloadFunction;

    let searcher = payload_searcher();
    let top = searcher
        .search(&payload_query(Box::new(AveragePayloadFunction)), 10)
        .unwrap();
    assert_eq!(top.total_hits, 2);
    // Scores are the mean payloads, so doc 1 (mean 6) leads doc 0 (mean 1.5).
    assert_eq!(top.score_docs[0].doc, 1);
    assert!((top.score_docs[0].score - 6.0).abs() < 1e-6);
    assert!((top.score_docs[1].score - 1.5).abs() < 1e-6);
}

#[test]
fn payload_function_sums_payload_scores() {
    use ruscene::search::SumPayloadFunction;

    let searcher = payload_searcher();
    let top = searcher
        .search(&payload_query(Box::new(SumPayloadFunction)), 10)
        .unwrap();
    assert!((top.score_docs[0].score - 12.0).abs() < 1e-6);
    assert!((top.score_docs[1].score - 3.0).abs() < 1e-6);
}

#[test]
fn payload_function_takes_extremes() {
    use ruscene::search::{MaxPayloadFunction, MinPayloadFunction};

    let searcher = payload_searcher();
    let top = searcher
        .search(&payload_query(Box::new(MaxPayloadFunction)), 10)
        .unwrap();
    assert!((top.score_docs[0].score - 8.0).abs() < 1e-6);
    assert!((top.score_docs[1].score - 2.0).abs() < 1e-6);

    let top = searcher
        .search(&payload_query(Box::new(MinPayloadFunction)), 10)
        .unwrap();
    assert!((top.score_docs[0].score - 4.0).abs() < 1e-6);
    assert!((top.score_docs[1].score - 1.0).abs() < 1e-6);
}

#[test]
fn including_the_span_score_multiplies_the_payload_score() {
    use ruscene::search::{AveragePayloadFunction, PayloadScoreQuery, SpanTermQuery};

    let searcher = payload_searcher();
    let span_scores = searcher
        .search(&SpanTermQuery::new("body", "fox"), 10)
        .unwrap();

    let query = PayloadScoreQuery::new(
        Box::new(SpanTermQuery::new("body", "fox")),
        Box::new(AveragePayloadFunction),
        ruscene::search::PayloadDecoder::Float,
        true,
    );
    let top = searcher.search(&query, 10).unwrap();

    // Each score is the span score times the mean payload.
    let span = |doc: i32| {
        span_scores
            .score_docs
            .iter()
            .find(|hit| hit.doc == doc)
            .unwrap()
            .score
    };
    let hit = |doc: i32| {
        top.score_docs
            .iter()
            .find(|hit| hit.doc == doc)
            .unwrap()
            .score
    };
    assert!((hit(0) - span(0) * 1.5).abs() < 1e-5);
    assert!((hit(1) - span(1) * 6.0).abs() < 1e-5);
}

#[test]
fn first_byte_decoder_reads_the_payload_byte() {
    use ruscene::search::{MinPayloadFunction, PayloadDecoder, PayloadScoreQuery, SpanTermQuery};

    // `PayloadEncoder::Identity` writes the payload text's raw bytes, so the
    // default decoder reads the first byte of each.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(
            TokenizerAnalyzer::new(WhitespaceTokenizer::new())
                .with_filter(DelimitedPayloadTokenFilter::new(PayloadEncoder::Identity)),
        )),
        Box::new(directory.clone()),
    );
    let mut document = Document::new();
    // `\u{5}` and `\u{2}` are not whitespace, so each stays inside its token.
    document.add(Field::text_with_payloads("body", "fox|\u{5} fox|\u{2}"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let searcher = ruscene::search::IndexSearcher::new(reader);
    let query = PayloadScoreQuery::new(
        Box::new(SpanTermQuery::new("body", "fox")),
        Box::new(MinPayloadFunction),
        PayloadDecoder::FirstByte,
        false,
    );
    let top = searcher.search(&query, 10).unwrap();
    assert_eq!(top.total_hits, 1);
    assert!(
        (top.score_docs[0].score - 2.0).abs() < 1e-6,
        "score = {}",
        top.score_docs[0].score
    );
}

/// A searcher over `(body, value)` documents indexed with the payload analyzer.
fn searcher_over(values: &[&str]) -> ruscene::search::IndexSearcher {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(payload_analyzer())),
        Box::new(directory.clone()),
    );
    for value in values {
        let mut document = Document::new();
        document.add(Field::text_with_payloads("body", *value));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    ruscene::search::IndexSearcher::new(reader)
}

fn float_payload(value: f32) -> BytesRef {
    BytesRef::from_slice(&encode_float_payload(value))
}

#[test]
fn span_payload_check_query_keeps_only_matching_spans() {
    use ruscene::search::{Span, SpanPayloadCheckQuery, SpanQuery, SpanTermQuery};

    let searcher = searcher_over(&["fox|1.5 quick fox|2.5", "fox|9.5"]);
    let query = SpanPayloadCheckQuery::new(
        Box::new(SpanTermQuery::new("body", "fox")),
        vec![Some(float_payload(1.5))],
    );

    // Only doc 0's first `fox` carries 1.5.
    let top = searcher.search(&query, 10).unwrap();
    assert_eq!(top.total_hits, 1);
    assert_eq!(top.doc_ids(), vec![0]);

    // As a span query it reports just the surviving span.
    assert_eq!(query.spans(&searcher, 0).unwrap(), vec![Span::term(0)]);
    assert!(query.spans(&searcher, 1).unwrap().is_empty());
}

#[test]
fn span_payload_check_query_applies_an_inequality() {
    use ruscene::search::{MatchOperation, PayloadType, SpanPayloadCheckQuery, SpanTermQuery};

    // `gt 1.5` keeps doc 0's second `fox` and doc 1's only `fox`.
    let searcher = searcher_over(&["fox|1.5 quick fox|2.5", "fox|9.5"]);
    let query = SpanPayloadCheckQuery::with_matcher(
        Box::new(SpanTermQuery::new("body", "fox")),
        vec![Some(float_payload(1.5))],
        PayloadType::Float,
        MatchOperation::Gt,
    );

    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 1]);
}

#[test]
fn span_payload_check_query_matches_multi_leaf_spans() {
    use ruscene::search::{SpanNearQuery, SpanPayloadCheckQuery, SpanQuery, SpanTermQuery};

    // A two-leaf span: `quick` then `fox`, each carrying 2.5.
    let searcher = searcher_over(&["quick|2.5 fox|2.5"]);
    let near = || {
        Box::new(SpanNearQuery::new(vec![
            Box::new(SpanTermQuery::new("body", "quick")) as Box<dyn SpanQuery>,
            Box::new(SpanTermQuery::new("body", "fox")),
        ])) as Box<dyn SpanQuery>
    };

    // The supplied list must line up with the span's leaves, in order.
    let matching = SpanPayloadCheckQuery::new(
        near(),
        vec![Some(float_payload(2.5)), Some(float_payload(2.5))],
    );
    assert_eq!(searcher.search(&matching, 10).unwrap().total_hits, 1);

    let too_short = SpanPayloadCheckQuery::new(near(), vec![Some(float_payload(2.5))]);
    assert_eq!(searcher.search(&too_short, 10).unwrap().total_hits, 0);

    let wrong_order = SpanPayloadCheckQuery::new(
        near(),
        vec![Some(float_payload(2.5)), Some(float_payload(1.5))],
    );
    assert_eq!(searcher.search(&wrong_order, 10).unwrap().total_hits, 0);
}

#[test]
fn span_payload_check_query_requires_an_absent_payload_to_be_declared() {
    use ruscene::search::{SpanNearQuery, SpanPayloadCheckQuery, SpanQuery, SpanTermQuery};

    // `plain` has no delimiter, so its payload is absent.
    let searcher = searcher_over(&["plain fox|4.5"]);
    let near = || {
        Box::new(SpanNearQuery::new(vec![
            Box::new(SpanTermQuery::new("body", "plain")) as Box<dyn SpanQuery>,
            Box::new(SpanTermQuery::new("body", "fox")),
        ])) as Box<dyn SpanQuery>
    };

    let declared = SpanPayloadCheckQuery::new(near(), vec![None, Some(float_payload(4.5))]);
    assert_eq!(searcher.search(&declared, 10).unwrap().total_hits, 1);

    // A `None` entry only matches a position without a payload.
    let unexpected = SpanPayloadCheckQuery::new(
        near(),
        vec![Some(float_payload(4.5)), Some(float_payload(4.5))],
    );
    assert_eq!(searcher.search(&unexpected, 10).unwrap().total_hits, 0);
}
