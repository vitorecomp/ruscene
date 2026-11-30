//! Positional span queries, Lucene's `org.apache.lucene.search.spans`.
//!
//! A [`SpanQuery`] is a [`Query`] whose matches carry positional information: a
//! list of half-open `[start, end)` term-position ranges. Ordinary queries
//! answer "which documents match"; span queries also answer "where", which lets
//! [`SpanNearQuery`] enforce distances and [`SpanNotQuery`] subtract one region
//! from another.
//!
//! As elsewhere in this port, evaluation is eager: a span query walks the live
//! documents and scores each by how many spans it contains, using the same BM25
//! model as the rest of the search layer.

use crate::error::Result;

use super::{IndexSearcher, Query};

/// A positional match: a half-open `[start, end)` range of term positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    /// The first term position covered.
    pub start: i32,
    /// One past the last term position covered.
    pub end: i32,
}

impl Span {
    /// Creates a span covering `[start, end)`.
    pub fn new(start: i32, end: i32) -> Self {
        Span { start, end }
    }

    /// The width of a single-token span, `[position, position + 1)`.
    pub fn term(position: i32) -> Self {
        Span {
            start: position,
            end: position + 1,
        }
    }

    /// Whether this span and `other` share any position.
    pub fn overlaps(&self, other: &Span) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// A query whose matches are positional spans.
pub trait SpanQuery: Query {
    /// The field the spans live in, used for length normalization.
    fn field(&self) -> &str;

    /// Every span this query produces in `doc`.
    fn spans(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Span>>;
}

/// Scores a span query's matches the way a term query would score positions.
///
/// The span count plays the role of term frequency and the number of documents
/// with at least one span the role of document frequency.
pub(crate) fn score_span_query(
    searcher: &IndexSearcher,
    query: &dyn SpanQuery,
) -> Result<Vec<(i32, f32)>> {
    let field = query.field();
    let reader = searcher.reader();
    let live = reader.live_docs();
    let doc_count = i64::from(reader.max_doc());
    let average_length = searcher.average_field_length(field);

    let mut frequencies: Vec<(i32, i32)> = Vec::new();
    for doc in 0..reader.max_doc() {
        if !live.get(doc as usize).copied().unwrap_or(true) {
            continue;
        }
        let spans = query.spans(searcher, doc)?;
        if !spans.is_empty() {
            frequencies.push((doc, spans.len() as i32));
        }
    }

    let doc_freq = frequencies.len() as i64;
    let mut results = Vec::with_capacity(frequencies.len());
    for (doc, freq) in frequencies {
        let length = searcher.field_length(doc, field);
        let score =
            searcher
                .similarity()
                .score(freq as f32, length, average_length, doc_freq, doc_count);
        results.push((doc, score));
    }
    Ok(results)
}

/// Matches a single term as a one-position span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpanTermQuery {
    field: String,
    term: String,
}

impl SpanTermQuery {
    /// Creates a span query for `term` in `field`.
    pub fn new(field: impl Into<String>, term: impl Into<String>) -> Self {
        SpanTermQuery {
            field: field.into(),
            term: term.into(),
        }
    }
}

impl Query for SpanTermQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        score_span_query(searcher, self)
    }

    fn describe(&self) -> String {
        format!("spanTerm({}:{})", self.field, self.term)
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        vec![(self.field.clone(), self.term.clone())]
    }
}

impl SpanQuery for SpanTermQuery {
    fn field(&self) -> &str {
        &self.field
    }

    fn spans(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Span>> {
        Ok(searcher
            .reader()
            .postings_detailed(&self.field, &self.term)?
            .into_iter()
            .filter(|(posting_doc, _, _)| *posting_doc == doc)
            .flat_map(|(_, _, positions)| positions)
            .map(Span::term)
            .collect())
    }
}

/// Matches spans from several clauses that occur close together.
///
/// Lucene's `SpanNearQuery`: with `in_order` set (the default) the clauses must
/// appear in sequence, and the total gap between consecutive spans may not
/// exceed `slop`. Without it, the clauses may occur in any order.
#[derive(Debug)]
pub struct SpanNearQuery {
    clauses: Vec<Box<dyn SpanQuery>>,
    slop: usize,
    in_order: bool,
}

impl SpanNearQuery {
    /// Creates an in-order near query with slop `0` (adjacency).
    pub fn new(clauses: Vec<Box<dyn SpanQuery>>) -> Self {
        SpanNearQuery {
            clauses,
            slop: 0,
            in_order: true,
        }
    }

    /// Sets the maximum total gap between consecutive spans.
    pub fn with_slop(mut self, slop: usize) -> Self {
        self.slop = slop;
        self
    }

    /// Sets whether the clauses must appear in the given order.
    pub fn with_in_order(mut self, in_order: bool) -> Self {
        self.in_order = in_order;
        self
    }
}

impl Query for SpanNearQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        score_span_query(searcher, self)
    }

    fn describe(&self) -> String {
        let clauses: Vec<String> = self.clauses.iter().map(|query| query.describe()).collect();
        format!(
            "spanNear([{}], slop={}, inOrder={})",
            clauses.join(", "),
            self.slop,
            self.in_order
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.clauses
            .iter()
            .flat_map(|query| query.extract_terms())
            .collect()
    }
}

impl SpanQuery for SpanNearQuery {
    fn field(&self) -> &str {
        self.clauses
            .first()
            .map(|query| query.field())
            .unwrap_or("")
    }

    fn spans(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Span>> {
        let mut groups: Vec<Vec<Span>> = Vec::with_capacity(self.clauses.len());
        for clause in &self.clauses {
            groups.push(clause.spans(searcher, doc)?);
        }
        if groups.iter().any(Vec::is_empty) {
            return Ok(Vec::new());
        }

        let mut spans = Vec::new();
        if self.in_order {
            ordered_near(&groups, 0, None, 0, self.slop, &mut spans);
        } else {
            // Without order constraints, try every clause ordering.
            let order: Vec<usize> = (0..groups.len()).collect();
            permute(&order, &mut |permutation| {
                let reordered: Vec<Vec<Span>> =
                    permutation.iter().map(|&i| groups[i].clone()).collect();
                ordered_near(&reordered, 0, None, 0, self.slop, &mut spans);
            });
        }
        spans.sort_unstable();
        spans.dedup();
        Ok(spans)
    }
}

/// Extends an ordered partial match through `groups[index..]`.
fn ordered_near(
    groups: &[Vec<Span>],
    index: usize,
    last: Option<Span>,
    used_slop: usize,
    slop: usize,
    out: &mut Vec<Span>,
) {
    let Some(group) = groups.get(index) else {
        if let Some(span) = last {
            out.push(span);
        }
        return;
    };

    for &span in group {
        let (start, end, cost) = match last {
            None => (span.start, span.end, 0),
            Some(previous) => {
                if span.start < previous.end {
                    continue;
                }
                let gap = (span.start - previous.end) as usize;
                if used_slop + gap > slop {
                    continue;
                }
                (previous.start, span.end, used_slop + gap)
            }
        };
        let combined = Span::new(start, end);
        ordered_near(groups, index + 1, Some(combined), cost, slop, out);
    }
}

/// Calls `visit` with every permutation of `items`.
fn permute(items: &[usize], visit: &mut impl FnMut(&[usize])) {
    let mut current = items.to_vec();
    permute_from(&mut current, 0, visit);
}

/// Recursively swaps `data[at..]` to enumerate permutations.
fn permute_from(data: &mut [usize], at: usize, visit: &mut impl FnMut(&[usize])) {
    if at == data.len() {
        visit(data);
        return;
    }
    for i in at..data.len() {
        data.swap(at, i);
        permute_from(data, at + 1, visit);
        data.swap(at, i);
    }
}

/// Matches the union of several span clauses.
#[derive(Debug)]
pub struct SpanOrQuery {
    clauses: Vec<Box<dyn SpanQuery>>,
}

impl SpanOrQuery {
    /// Creates a disjunction of span clauses.
    pub fn new(clauses: Vec<Box<dyn SpanQuery>>) -> Self {
        SpanOrQuery { clauses }
    }
}

impl Query for SpanOrQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        score_span_query(searcher, self)
    }

    fn describe(&self) -> String {
        let clauses: Vec<String> = self.clauses.iter().map(|query| query.describe()).collect();
        format!("spanOr([{}])", clauses.join(", "))
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.clauses
            .iter()
            .flat_map(|query| query.extract_terms())
            .collect()
    }
}

impl SpanQuery for SpanOrQuery {
    fn field(&self) -> &str {
        self.clauses
            .first()
            .map(|query| query.field())
            .unwrap_or("")
    }

    fn spans(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Span>> {
        let mut spans = Vec::new();
        for clause in &self.clauses {
            spans.extend(clause.spans(searcher, doc)?);
        }
        spans.sort_unstable();
        spans.dedup();
        Ok(spans)
    }
}

/// Matches spans from `include` that do not overlap any span from `exclude`.
///
/// Lucene's `SpanNotQuery`, without its `pre`/`post` distance options.
#[derive(Debug)]
pub struct SpanNotQuery {
    include: Box<dyn SpanQuery>,
    exclude: Box<dyn SpanQuery>,
}

impl SpanNotQuery {
    /// Creates a query keeping `include` spans that avoid `exclude` spans.
    pub fn new(include: Box<dyn SpanQuery>, exclude: Box<dyn SpanQuery>) -> Self {
        SpanNotQuery { include, exclude }
    }
}

impl Query for SpanNotQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        score_span_query(searcher, self)
    }

    fn describe(&self) -> String {
        format!(
            "spanNot({}, {})",
            self.include.describe(),
            self.exclude.describe()
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        let mut terms = self.include.extract_terms();
        terms.extend(self.exclude.extract_terms());
        terms
    }
}

impl SpanQuery for SpanNotQuery {
    fn field(&self) -> &str {
        self.include.field()
    }

    fn spans(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Span>> {
        let excluded = self.exclude.spans(searcher, doc)?;
        Ok(self
            .include
            .spans(searcher, doc)?
            .into_iter()
            .filter(|span| !excluded.iter().any(|other| span.overlaps(other)))
            .collect())
    }
}
