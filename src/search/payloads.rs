//! Payload-driven scoring, Lucene's `org.apache.lucene.queries.payloads`.
//!
//! A [`PayloadScoreQuery`] wraps a [`SpanQuery`] and rescales each matched
//! document by the payloads attached to the term positions inside its spans.
//! The payloads are read back from the postings (see
//! [`crate::codecs::Posting::payloads`]), so the field must be indexed with
//! [`FieldType::set_store_payloads`](crate::document::FieldType::set_store_payloads).
//!
//! The rescaling itself is a [`PayloadFunction`]: Lucene's `Average`, `Sum`,
//! `Max` and `Min` are provided, and [`PayloadDecoder`] decides how a payload's
//! bytes become a float.

use std::fmt;

use crate::codecs::Posting;
use crate::error::Result;
use crate::index::IndexReader;
use crate::util::BytesRef;

use super::{IndexSearcher, Query, Span, SpanQuery};

/// Turns a payload into the float a [`PayloadFunction`] consumes.
///
/// Lucene's `PayloadDecoder`; the default mirrors its `FLOAT_DECODER`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PayloadDecoder {
    /// The payload's first byte as an unsigned float, or `1.0` when the
    /// position carries no payload — Lucene's `FLOAT_DECODER`.
    ///
    /// This is Lucene's (surprising) default: it does *not* decode a float, it
    /// reads the first byte of the payload.
    #[default]
    FirstByte,
    /// The payload's first four bytes as a big-endian `f32`, matching
    /// [`encode_float_payload`](crate::analysis::encode_float_payload).
    ///
    /// A position without a payload, or one whose payload is shorter than four
    /// bytes, decodes to `1.0`.
    Float,
}

impl PayloadDecoder {
    /// The factor this decoder assigns to `payload`.
    pub fn decode(&self, payload: Option<&BytesRef>) -> f32 {
        match (self, payload) {
            (PayloadDecoder::FirstByte, Some(bytes)) => {
                f32::from(*bytes.as_slice().first().unwrap_or(&0))
            }
            (PayloadDecoder::Float, Some(bytes)) if bytes.as_slice().len() >= 4 => {
                crate::analysis::decode_float_payload(bytes.as_slice())
            }
            _ => 1.0,
        }
    }
}

/// Reduces the payloads seen in one document to a score.
///
/// Lucene's `PayloadFunction`: [`current_score`](PayloadFunction::current_score)
/// folds one more payload into a running score, and
/// [`doc_score`](PayloadFunction::doc_score) turns the running score and the
/// count of payloads into the document's final payload score.
pub trait PayloadFunction: fmt::Debug + Send + Sync {
    /// Folds a single payload into the running `current_score`.
    ///
    /// `num_seen` is the number of payloads folded in so far, so the first call
    /// sees `0`.
    #[allow(clippy::too_many_arguments)]
    fn current_score(
        &self,
        doc: i32,
        field: &str,
        start: i32,
        end: i32,
        num_seen: i32,
        current_score: f32,
        payload_score: f32,
    ) -> f32;

    /// The document's payload score, from the running score and its count.
    fn doc_score(&self, doc: i32, field: &str, num_seen: i32, payload_score: f32) -> f32;

    /// The function's name, used by [`PayloadScoreQuery::describe`].
    fn name(&self) -> &'static str;

    /// Duplicates this function.
    fn clone_box(&self) -> Box<dyn PayloadFunction>;
}

/// Averages the payloads of a document, Lucene's `AveragePayloadFunction`.
///
/// A document with no payloads scores `1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AveragePayloadFunction;

impl PayloadFunction for AveragePayloadFunction {
    fn current_score(
        &self,
        _doc: i32,
        _field: &str,
        _start: i32,
        _end: i32,
        _num_seen: i32,
        current_score: f32,
        payload_score: f32,
    ) -> f32 {
        payload_score + current_score
    }

    fn doc_score(&self, _doc: i32, _field: &str, num_seen: i32, payload_score: f32) -> f32 {
        if num_seen > 0 {
            payload_score / num_seen as f32
        } else {
            1.0
        }
    }

    fn name(&self) -> &'static str {
        "AveragePayloadFunction"
    }

    fn clone_box(&self) -> Box<dyn PayloadFunction> {
        Box::new(*self)
    }
}

/// Sums the payloads of a document, Lucene's `SumPayloadFunction`.
///
/// A document with no payloads scores `1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SumPayloadFunction;

impl PayloadFunction for SumPayloadFunction {
    fn current_score(
        &self,
        _doc: i32,
        _field: &str,
        _start: i32,
        _end: i32,
        _num_seen: i32,
        current_score: f32,
        payload_score: f32,
    ) -> f32 {
        payload_score + current_score
    }

    fn doc_score(&self, _doc: i32, _field: &str, num_seen: i32, payload_score: f32) -> f32 {
        if num_seen > 0 { payload_score } else { 1.0 }
    }

    fn name(&self) -> &'static str {
        "SumPayloadFunction"
    }

    fn clone_box(&self) -> Box<dyn PayloadFunction> {
        Box::new(*self)
    }
}

/// The largest payload of a document, Lucene's `MaxPayloadFunction`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaxPayloadFunction;

impl PayloadFunction for MaxPayloadFunction {
    fn current_score(
        &self,
        _doc: i32,
        _field: &str,
        _start: i32,
        _end: i32,
        num_seen: i32,
        current_score: f32,
        payload_score: f32,
    ) -> f32 {
        if num_seen == 0 {
            payload_score
        } else {
            payload_score.max(current_score)
        }
    }

    fn doc_score(&self, _doc: i32, _field: &str, num_seen: i32, payload_score: f32) -> f32 {
        if num_seen > 0 { payload_score } else { 1.0 }
    }

    fn name(&self) -> &'static str {
        "MaxPayloadFunction"
    }

    fn clone_box(&self) -> Box<dyn PayloadFunction> {
        Box::new(*self)
    }
}

/// The smallest payload of a document, Lucene's `MinPayloadFunction`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MinPayloadFunction;

impl PayloadFunction for MinPayloadFunction {
    fn current_score(
        &self,
        _doc: i32,
        _field: &str,
        _start: i32,
        _end: i32,
        num_seen: i32,
        current_score: f32,
        payload_score: f32,
    ) -> f32 {
        if num_seen == 0 {
            payload_score
        } else {
            payload_score.min(current_score)
        }
    }

    fn doc_score(&self, _doc: i32, _field: &str, num_seen: i32, payload_score: f32) -> f32 {
        if num_seen > 0 { payload_score } else { 1.0 }
    }

    fn name(&self) -> &'static str {
        "MinPayloadFunction"
    }

    fn clone_box(&self) -> Box<dyn PayloadFunction> {
        Box::new(*self)
    }
}

/// Rescores a span query's matches by their payloads.
///
/// Lucene's `PayloadScoreQuery`: the wrapped span query decides which documents
/// match and which positions are inside a span; the payloads at those positions
/// feed a [`PayloadFunction`] whose score multiplies the span score (or
/// replaces it, when `include_span_score` is `false`).
#[derive(Debug)]
pub struct PayloadScoreQuery {
    wrapped: Box<dyn SpanQuery>,
    function: Box<dyn PayloadFunction>,
    decoder: PayloadDecoder,
    include_span_score: bool,
}

impl PayloadScoreQuery {
    /// Creates a payload score query.
    pub fn new(
        wrapped: Box<dyn SpanQuery>,
        function: Box<dyn PayloadFunction>,
        decoder: PayloadDecoder,
        include_span_score: bool,
    ) -> Self {
        PayloadScoreQuery {
            wrapped,
            function,
            decoder,
            include_span_score,
        }
    }

    /// Creates a payload score query that multiplies the span and payload
    /// scores, Lucene's two-argument constructor.
    pub fn including_span_score(
        wrapped: Box<dyn SpanQuery>,
        function: Box<dyn PayloadFunction>,
        decoder: PayloadDecoder,
    ) -> Self {
        PayloadScoreQuery::new(wrapped, function, decoder, true)
    }

    /// The wrapped query.
    pub fn wrapped(&self) -> &dyn SpanQuery {
        self.wrapped.as_ref()
    }

    /// The payload function.
    pub fn function(&self) -> &dyn PayloadFunction {
        self.function.as_ref()
    }

    /// How payload bytes become floats.
    pub const fn decoder(&self) -> PayloadDecoder {
        self.decoder
    }

    /// Whether the span score multiplies the payload score.
    pub const fn includes_span_score(&self) -> bool {
        self.include_span_score
    }

    /// The de-duplicated `(field, term)` pairs that can contribute payloads.
    fn payload_terms(&self) -> Vec<(String, String)> {
        let field = self.wrapped.field();
        let mut terms: Vec<(String, String)> = self
            .wrapped
            .extract_terms()
            .into_iter()
            .filter(|(term_field, _)| term_field == field)
            .collect();
        terms.sort();
        terms.dedup();
        terms
    }

    /// Reads the payload-carrying postings of every term the wrapped query
    /// looks for, so the per-document walk does not re-read the index.
    fn payload_postings(&self, reader: &IndexReader) -> Result<Vec<Vec<Posting>>> {
        self.payload_terms()
            .iter()
            .map(|(field, term)| reader.postings_with_payloads(field, term))
            .collect()
    }

    /// The payload score of `doc` under `spans`, plus how many payloads it saw.
    fn doc_payload_score(&self, doc: i32, spans: &[Span], postings: &[Vec<Posting>]) -> (f32, i32) {
        let field = self.wrapped.field();
        let mut payload_score = 0.0f32;
        let mut num_seen = 0i32;
        for span in spans {
            for term_postings in postings {
                for posting in term_postings.iter().filter(|posting| posting.doc == doc) {
                    for (index, &position) in posting.positions.iter().enumerate() {
                        if position < span.start || position >= span.end {
                            continue;
                        }
                        let payload = posting.payloads.get(index).and_then(Option::as_ref);
                        let factor = self.decoder.decode(payload);
                        payload_score = self.function.current_score(
                            doc,
                            field,
                            span.start,
                            span.end,
                            num_seen,
                            payload_score,
                            factor,
                        );
                        num_seen += 1;
                    }
                }
            }
        }
        (payload_score, num_seen)
    }
}

impl Query for PayloadScoreQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        // The wrapped query alone decides which documents match, so reuse its
        // scoring pass rather than re-deriving the span match set.
        let span_scores = super::spans::score_span_query(searcher, self.wrapped.as_ref())?;
        let postings = self.payload_postings(searcher.reader())?;

        let field = self.wrapped.field();
        let mut results = Vec::with_capacity(span_scores.len());
        for (doc, span_score) in span_scores {
            let spans = self.wrapped.spans(searcher, doc)?;
            let (payload_score, num_seen) = self.doc_payload_score(doc, &spans, &postings);
            let mut score = self.function.doc_score(doc, field, num_seen, payload_score);
            // Lucene clamps a negative or NaN payload score to zero.
            if score < 0.0 || score.is_nan() {
                score = 0.0;
            }
            let total = if self.include_span_score {
                span_score * score
            } else {
                score
            };
            results.push((doc, total));
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "PayloadScoreQuery({}, function: {}, includeSpanScore: {})",
            self.wrapped.describe(),
            self.function.name(),
            self.include_span_score
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.wrapped.extract_terms()
    }
}

impl SpanQuery for PayloadScoreQuery {
    fn field(&self) -> &str {
        self.wrapped.field()
    }

    fn spans(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Span>> {
        self.wrapped.spans(searcher, doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::encode_float_payload;
    use crate::search::SpanTermQuery;

    fn bytes(value: &[u8]) -> BytesRef {
        BytesRef::from_slice(value)
    }

    #[test]
    fn first_byte_decoder_reads_the_first_byte() {
        assert_eq!(PayloadDecoder::FirstByte.decode(None), 1.0);
        assert_eq!(PayloadDecoder::FirstByte.decode(Some(&bytes(&[7]))), 7.0);
        // Only the first byte matters.
        assert_eq!(PayloadDecoder::FirstByte.decode(Some(&bytes(&[3, 9]))), 3.0);
        assert_eq!(PayloadDecoder::FirstByte.decode(Some(&bytes(&[]))), 0.0);
    }

    #[test]
    fn float_decoder_decodes_big_endian_floats() {
        let encoded = encode_float_payload(1.5);
        assert_eq!(PayloadDecoder::Float.decode(Some(&bytes(&encoded))), 1.5);
        // A payload too short to hold a float falls back to 1.
        assert_eq!(PayloadDecoder::Float.decode(Some(&bytes(&[1, 2]))), 1.0);
        assert_eq!(PayloadDecoder::Float.decode(None), 1.0);
    }

    #[test]
    fn functions_fold_payloads() {
        let average = AveragePayloadFunction;
        assert_eq!(average.current_score(0, "f", 0, 1, 0, 0.0, 2.0), 2.0);
        assert_eq!(average.current_score(0, "f", 0, 1, 1, 2.0, 4.0), 6.0);
        assert_eq!(average.doc_score(0, "f", 2, 6.0), 3.0);
        assert_eq!(average.doc_score(0, "f", 0, 0.0), 1.0);
        assert_eq!(average.name(), "AveragePayloadFunction");

        let sum = SumPayloadFunction;
        assert_eq!(sum.doc_score(0, "f", 2, 6.0), 6.0);
        assert_eq!(sum.doc_score(0, "f", 0, 0.0), 1.0);

        let max = MaxPayloadFunction;
        // The first payload initializes the running score.
        assert_eq!(max.current_score(0, "f", 0, 1, 0, 0.0, 5.0), 5.0);
        assert_eq!(max.current_score(0, "f", 0, 1, 1, 5.0, 3.0), 5.0);
        assert_eq!(max.current_score(0, "f", 0, 1, 1, 5.0, 9.0), 9.0);

        let min = MinPayloadFunction;
        assert_eq!(min.current_score(0, "f", 0, 1, 0, 0.0, 5.0), 5.0);
        assert_eq!(min.current_score(0, "f", 0, 1, 1, 5.0, 3.0), 3.0);
        assert_eq!(min.current_score(0, "f", 0, 1, 1, 3.0, 9.0), 3.0);
        assert_eq!(min.doc_score(0, "f", 0, 0.0), 1.0);
    }

    #[test]
    fn query_exposes_its_configuration() {
        let query = PayloadScoreQuery::new(
            Box::new(SpanTermQuery::new("body", "fox")),
            Box::new(SumPayloadFunction),
            PayloadDecoder::FirstByte,
            false,
        );
        assert_eq!(query.field(), "body");
        assert_eq!(query.decoder(), PayloadDecoder::FirstByte);
        assert!(!query.includes_span_score());
        assert_eq!(query.function().name(), "SumPayloadFunction");
        assert_eq!(
            query.extract_terms(),
            [("body".to_string(), "fox".to_string())]
        );
        assert_eq!(
            query.describe(),
            "PayloadScoreQuery(spanTerm(body:fox), function: SumPayloadFunction, \
             includeSpanScore: false)"
        );

        let including = PayloadScoreQuery::including_span_score(
            Box::new(SpanTermQuery::new("body", "fox")),
            Box::new(MinPayloadFunction),
            PayloadDecoder::Float,
        );
        assert!(including.includes_span_score());
    }
}
