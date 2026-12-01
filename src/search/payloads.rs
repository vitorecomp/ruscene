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
        payload_terms(self.wrapped.as_ref())
    }

    /// The payload score of `doc` under `spans`, plus how many payloads it saw.
    fn doc_payload_score(
        &self,
        doc: i32,
        spans: &[Span],
        postings: &PayloadPostings,
    ) -> (f32, i32) {
        let field = self.wrapped.field();
        let mut payload_score = 0.0f32;
        let mut num_seen = 0i32;
        for span in spans {
            for payload in postings.leaves(doc, *span) {
                let factor = self.decoder.decode(payload.as_ref());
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
        (payload_score, num_seen)
    }
}

impl Query for PayloadScoreQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        // The wrapped query alone decides which documents match, so reuse its
        // scoring pass rather than re-deriving the span match set.
        let span_scores = super::spans::score_span_query(searcher, self.wrapped.as_ref())?;
        let postings = PayloadPostings::open(searcher.reader(), &self.payload_terms())?;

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

/// The de-duplicated `(field, term)` pairs of `query` that live in its field.
///
/// Payloads can only come from the field the spans are in, so terms extracted
/// from a masked or nested query elsewhere are dropped.
fn payload_terms(query: &dyn SpanQuery) -> Vec<(String, String)> {
    let field = query.field();
    let mut terms: Vec<(String, String)> = query
        .extract_terms()
        .into_iter()
        .filter(|(term_field, _)| term_field == field)
        .collect();
    terms.sort();
    terms.dedup();
    terms
}

/// Reads a query's payload-carrying postings once, so the per-document walk
/// does not re-read the index.
struct PayloadPostings {
    terms: Vec<Vec<Posting>>,
}

impl PayloadPostings {
    /// Reads the postings of every `(field, term)` in `terms`.
    fn open(reader: &IndexReader, terms: &[(String, String)]) -> Result<Self> {
        let terms = terms
            .iter()
            .map(|(field, term)| reader.postings_with_payloads(field, term))
            .collect::<Result<Vec<_>>>()?;
        Ok(PayloadPostings { terms })
    }

    /// The payloads of every leaf inside `span` for `doc`.
    ///
    /// Leaves are ordered by position and then by term, the order Lucene's
    /// `Spans.collect` walks them in for a conjunction of term spans whose
    /// clauses sit at distinct positions.
    fn leaves(&self, doc: i32, span: Span) -> Vec<Option<BytesRef>> {
        let mut leaves: Vec<(i32, usize, i32, Option<BytesRef>)> = Vec::new();
        for (term_index, term_postings) in self.terms.iter().enumerate() {
            for posting in term_postings.iter().filter(|posting| posting.doc == doc) {
                for (index, &position) in posting.positions.iter().enumerate() {
                    if position < span.start || position >= span.end {
                        continue;
                    }
                    leaves.push((
                        position,
                        term_index,
                        index as i32,
                        posting.payloads.get(index).cloned().flatten(),
                    ));
                }
            }
        }
        leaves.sort_by_key(|leaf| (leaf.0, leaf.1, leaf.2));
        leaves
            .into_iter()
            .map(|(_, _, _, payload)| payload)
            .collect()
    }
}

/// How a payload's bytes should be decoded, Lucene's
/// `SpanPayloadCheckQuery.PayloadType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PayloadType {
    /// A four-byte big-endian `i32`.
    Int,
    /// A four-byte big-endian `f32`.
    Float,
    /// A UTF-8 string, the default.
    #[default]
    String,
}

/// The comparison a payload matcher applies, Lucene's
/// `SpanPayloadCheckQuery.MatchOperation`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchOperation {
    /// Byte-for-byte equality, the default.
    #[default]
    Eq,
    /// The indexed payload is greater than the reference.
    Gt,
    /// The indexed payload is greater than or equal to the reference.
    Gte,
    /// The indexed payload is less than the reference.
    Lt,
    /// The indexed payload is less than or equal to the reference.
    Lte,
}

/// Tests whether an indexed payload satisfies a reference payload.
///
/// Lucene's `PayloadMatcher`; [`PayloadMatcherFactory`] builds the matcher for
/// a [`PayloadType`] and [`MatchOperation`].
pub trait PayloadMatcher: fmt::Debug + Send + Sync {
    /// Whether `payload` (the indexed bytes) satisfies `reference`.
    fn compare_payload(&self, reference: &BytesRef, payload: &BytesRef) -> bool;

    /// Duplicates this matcher.
    fn clone_box(&self) -> Box<dyn PayloadMatcher>;
}

/// Byte-for-byte equality, which every payload type shares.
///
/// Lucene's `EQPayloadMatcher`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EqualityPayloadMatcher;

impl PayloadMatcher for EqualityPayloadMatcher {
    fn compare_payload(&self, reference: &BytesRef, payload: &BytesRef) -> bool {
        reference.as_slice() == payload.as_slice()
    }

    fn clone_box(&self) -> Box<dyn PayloadMatcher> {
        Box::new(*self)
    }
}

/// An inequality over a decoded payload, Lucene's per-type matchers.
///
/// A payload too short to hold the requested type never matches, where Lucene
/// would throw while decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InequalityPayloadMatcher {
    payload_type: PayloadType,
    operation: MatchOperation,
}

impl InequalityPayloadMatcher {
    /// Creates a matcher for `payload_type` under `operation`.
    pub const fn new(payload_type: PayloadType, operation: MatchOperation) -> Self {
        InequalityPayloadMatcher {
            payload_type,
            operation,
        }
    }

    /// The type this matcher decodes payloads as.
    pub const fn payload_type(&self) -> PayloadType {
        self.payload_type
    }

    /// The inequality this matcher applies.
    pub const fn operation(&self) -> MatchOperation {
        self.operation
    }
}

impl PayloadMatcher for InequalityPayloadMatcher {
    fn compare_payload(&self, reference: &BytesRef, payload: &BytesRef) -> bool {
        match self.payload_type {
            PayloadType::String => {
                let Some(payload) = std::str::from_utf8(payload.as_slice()).ok() else {
                    return false;
                };
                let Some(reference) = std::str::from_utf8(reference.as_slice()).ok() else {
                    return false;
                };
                // Java's `String.compareTo` compares UTF-16 code units.
                let ordering = payload.encode_utf16().cmp(reference.encode_utf16());
                apply(ordering, self.operation)
            }
            PayloadType::Int => {
                let (Some(payload), Some(reference)) = (
                    decode_payload_int(payload.as_slice()),
                    decode_payload_int(reference.as_slice()),
                ) else {
                    return false;
                };
                apply(payload.cmp(&reference), self.operation)
            }
            PayloadType::Float => {
                let (Some(payload), Some(reference)) = (
                    decode_payload_float(payload.as_slice()),
                    decode_payload_float(reference.as_slice()),
                ) else {
                    return false;
                };
                // `partial_cmp` is `None` for NaN, which never matches.
                payload
                    .partial_cmp(&reference)
                    .is_some_and(|ordering| apply(ordering, self.operation))
            }
        }
    }

    fn clone_box(&self) -> Box<dyn PayloadMatcher> {
        Box::new(*self)
    }
}

/// Whether `ordering` satisfies `operation`.
fn apply(ordering: std::cmp::Ordering, operation: MatchOperation) -> bool {
    match operation {
        MatchOperation::Eq => ordering.is_eq(),
        MatchOperation::Gt => ordering.is_gt(),
        MatchOperation::Gte => ordering.is_gt() || ordering.is_eq(),
        MatchOperation::Lt => ordering.is_lt(),
        MatchOperation::Lte => ordering.is_lt() || ordering.is_eq(),
    }
}

/// Decodes a four-byte big-endian `i32`, or `None` when the payload is shorter.
fn decode_payload_int(bytes: &[u8]) -> Option<i32> {
    let chunk: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    Some(i32::from_be_bytes(chunk))
}

/// Decodes a four-byte big-endian `f32`, or `None` when the payload is shorter.
fn decode_payload_float(bytes: &[u8]) -> Option<f32> {
    let chunk: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    Some(f32::from_be_bytes(chunk))
}

/// Builds the [`PayloadMatcher`] for a payload type and operation.
///
/// Lucene's `PayloadMatcherFactory`; equality ignores the payload type because
/// it compares the raw bytes, and an unknown pairing falls back to equality
/// there too — impossible here, because both are closed enums.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PayloadMatcherFactory;

impl PayloadMatcherFactory {
    /// Creates the matcher for `payload_type` and `operation`.
    pub fn create_matcher_for_op_and_type(
        payload_type: PayloadType,
        operation: MatchOperation,
    ) -> Box<dyn PayloadMatcher> {
        match operation {
            MatchOperation::Eq => Box::new(EqualityPayloadMatcher),
            _ => Box::new(InequalityPayloadMatcher::new(payload_type, operation)),
        }
    }
}

/// Keeps only the spans whose payloads match a fixed list.
///
/// Lucene's `SpanPayloadCheckQuery`: the wrapped span query produces the
/// candidate spans, and each candidate survives only when the payloads at its
/// positions, in order, equal `payload_to_match` entry for entry — where a
/// `None` entry requires a position with no payload.
#[derive(Debug)]
pub struct SpanPayloadCheckQuery {
    match_query: Box<dyn SpanQuery>,
    payload_to_match: Vec<Option<BytesRef>>,
    payload_type: PayloadType,
    operation: MatchOperation,
}

impl SpanPayloadCheckQuery {
    /// Creates a query that keeps spans whose payloads equal `payload_to_match`
    /// byte for byte, Lucene's `(match, payloadToMatch)` constructor.
    pub fn new(match_query: Box<dyn SpanQuery>, payload_to_match: Vec<Option<BytesRef>>) -> Self {
        SpanPayloadCheckQuery {
            match_query,
            payload_to_match,
            payload_type: PayloadType::String,
            operation: MatchOperation::Eq,
        }
    }

    /// Creates a query with an explicit payload type and comparison.
    pub fn with_matcher(
        match_query: Box<dyn SpanQuery>,
        payload_to_match: Vec<Option<BytesRef>>,
        payload_type: PayloadType,
        operation: MatchOperation,
    ) -> Self {
        SpanPayloadCheckQuery {
            match_query,
            payload_to_match,
            payload_type,
            operation,
        }
    }

    /// The wrapped query.
    pub fn match_query(&self) -> &dyn SpanQuery {
        self.match_query.as_ref()
    }

    /// The payloads a span must carry, position by position.
    pub fn payload_to_match(&self) -> &[Option<BytesRef>] {
        &self.payload_to_match
    }

    /// How payload bytes are decoded for the comparison.
    pub const fn payload_type(&self) -> PayloadType {
        self.payload_type
    }

    /// The comparison applied to each payload.
    pub const fn operation(&self) -> MatchOperation {
        self.operation
    }

    /// Whether `doc`'s `span` carries exactly the expected payloads.
    fn span_matches(&self, doc: i32, span: Span, postings: &PayloadPostings) -> bool {
        let matcher = PayloadMatcherFactory::create_matcher_for_op_and_type(
            self.payload_type,
            self.operation,
        );
        let leaves = postings.leaves(doc, span);
        if leaves.len() != self.payload_to_match.len() {
            return false;
        }
        leaves
            .iter()
            .zip(&self.payload_to_match)
            .all(|(leaf, expected)| match expected {
                None => leaf.is_none(),
                Some(expected) => leaf
                    .as_ref()
                    .is_some_and(|payload| matcher.compare_payload(expected, payload)),
            })
    }
}

impl Query for SpanPayloadCheckQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let postings =
            PayloadPostings::open(searcher.reader(), &payload_terms(self.match_query.as_ref()))?;
        let reader = searcher.reader();
        let live = reader.live_docs();

        let mut frequencies: Vec<(i32, i32)> = Vec::new();
        for doc in 0..reader.max_doc() {
            if !live.get(doc as usize).copied().unwrap_or(true) {
                continue;
            }
            let matching = self
                .match_query
                .spans(searcher, doc)?
                .iter()
                .filter(|span| self.span_matches(doc, **span, &postings))
                .count();
            if matching > 0 {
                frequencies.push((doc, matching as i32));
            }
        }

        super::spans::score_span_frequencies(searcher, self.match_query.field(), &frequencies)
    }

    fn describe(&self) -> String {
        let payloads = self
            .payload_to_match
            .iter()
            .map(|payload| match payload {
                Some(bytes) => format!("{:?}", String::from_utf8_lossy(bytes.as_slice())),
                None => "null".to_string(),
            })
            .collect::<Vec<_>>()
            .join(";");
        format!(
            "SpanPayloadCheckQuery({}, payloadRef: {payloads};, payloadType:{:?};, \
             operation:{:?};)",
            self.match_query.describe(),
            self.payload_type,
            self.operation
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.match_query.extract_terms()
    }
}

impl SpanQuery for SpanPayloadCheckQuery {
    fn field(&self) -> &str {
        self.match_query.field()
    }

    fn spans(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Span>> {
        let candidate = self.match_query.spans(searcher, doc)?;
        if candidate.is_empty() {
            return Ok(Vec::new());
        }
        let postings =
            PayloadPostings::open(searcher.reader(), &payload_terms(self.match_query.as_ref()))?;
        Ok(candidate
            .into_iter()
            .filter(|span| self.span_matches(doc, *span, &postings))
            .collect())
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

    #[test]
    fn equality_matcher_compares_bytes() {
        let matcher = PayloadMatcherFactory::create_matcher_for_op_and_type(
            PayloadType::String,
            MatchOperation::Eq,
        );
        assert!(matcher.compare_payload(&bytes(b"abc"), &bytes(b"abc")));
        assert!(!matcher.compare_payload(&bytes(b"abc"), &bytes(b"abd")));
        // Equality ignores the payload type.
        let matcher = PayloadMatcherFactory::create_matcher_for_op_and_type(
            PayloadType::Int,
            MatchOperation::Eq,
        );
        assert!(matcher.compare_payload(&bytes(&[1, 0, 0, 0]), &bytes(&[1, 0, 0, 0])));
    }

    #[test]
    fn inequality_matchers_apply_the_operation() {
        let matcher = |payload_type, operation| {
            PayloadMatcherFactory::create_matcher_for_op_and_type(payload_type, operation)
        };
        let int = |value: i32| BytesRef::from_slice(&value.to_be_bytes());

        assert!(matcher(PayloadType::Int, MatchOperation::Gt).compare_payload(&int(1), &int(2)));
        assert!(!matcher(PayloadType::Int, MatchOperation::Gt).compare_payload(&int(2), &int(2)));
        assert!(matcher(PayloadType::Int, MatchOperation::Gte).compare_payload(&int(2), &int(2)));
        assert!(matcher(PayloadType::Int, MatchOperation::Lt).compare_payload(&int(2), &int(1)));
        assert!(matcher(PayloadType::Int, MatchOperation::Lte).compare_payload(&int(2), &int(2)));

        // A payload too short to decode never matches.
        assert!(
            !matcher(PayloadType::Int, MatchOperation::Lt).compare_payload(&int(2), &bytes(&[0]))
        );

        let float = |value: f32| BytesRef::from_slice(&encode_float_payload(value));
        assert!(
            matcher(PayloadType::Float, MatchOperation::Gt)
                .compare_payload(&float(1.0), &float(1.5))
        );
        assert!(
            !matcher(PayloadType::Float, MatchOperation::Gt)
                .compare_payload(&float(1.5), &float(1.5))
        );
        // NaN never satisfies an ordering.
        assert!(
            !matcher(PayloadType::Float, MatchOperation::Lte)
                .compare_payload(&float(1.0), &float(f32::NAN))
        );

        let string = |value: &str| BytesRef::from_slice(value.as_bytes());
        assert!(
            matcher(PayloadType::String, MatchOperation::Lt)
                .compare_payload(&string("b"), &string("a"))
        );
        assert!(
            !matcher(PayloadType::String, MatchOperation::Lt)
                .compare_payload(&string("a"), &string("a"))
        );
        assert!(
            matcher(PayloadType::String, MatchOperation::Gte)
                .compare_payload(&string("a"), &string("a"))
        );
        // A payload that is not valid UTF-8 never matches a string comparison.
        assert!(
            !matcher(PayloadType::String, MatchOperation::Gt)
                .compare_payload(&string("a"), &bytes(&[0xff]))
        );
    }

    #[test]
    fn payload_check_query_exposes_its_configuration() {
        let query = SpanPayloadCheckQuery::new(
            Box::new(SpanTermQuery::new("body", "fox")),
            vec![Some(bytes(b"a")), None],
        );
        assert_eq!(query.field(), "body");
        assert_eq!(query.payload_type(), PayloadType::String);
        assert_eq!(query.operation(), MatchOperation::Eq);
        assert_eq!(query.payload_to_match(), [Some(bytes(b"a")), None]);
        assert_eq!(
            query.extract_terms(),
            [("body".to_string(), "fox".to_string())]
        );
        assert_eq!(
            query.describe(),
            "SpanPayloadCheckQuery(spanTerm(body:fox), payloadRef: \"a\";null;, \
             payloadType:String;, operation:Eq;)"
        );

        let typed = SpanPayloadCheckQuery::with_matcher(
            Box::new(SpanTermQuery::new("body", "fox")),
            vec![Some(bytes(&encode_float_payload(1.0)))],
            PayloadType::Float,
            MatchOperation::Gte,
        );
        assert_eq!(typed.payload_type(), PayloadType::Float);
        assert_eq!(typed.operation(), MatchOperation::Gte);
    }

    #[test]
    fn payload_terms_keep_only_the_span_field() {
        let query = SpanTermQuery::new("body", "fox");
        assert_eq!(
            payload_terms(&query),
            [("body".to_string(), "fox".to_string())]
        );
    }
}
