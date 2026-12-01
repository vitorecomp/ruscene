//! Queries, Lucene's `org.apache.lucene.search.Query` family.
//!
//! This port evaluates queries eagerly: [`Query::matches`] returns every
//! matching `(doc, score)` pair, which [`super::IndexSearcher`] then ranks.
//! Lucene streams through `Scorer`s instead; that interface can replace the
//! eager one without changing the query types.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::error::{Error, Result};
use crate::util::Regex;
use crate::util::automaton::{Automaton, RunAutomaton};
use crate::util::float16::{f16_bits_to_f32, f32_to_f16_bits};
use crate::util::numeric::{
    double_to_sortable_bytes, double_to_sortable_long, float_to_sortable_bytes,
    float_to_sortable_int, int_to_sortable_bytes, long_to_sortable_bytes,
};

use super::{Explanation, IndexSearcher, TermStats};

/// A query that can be evaluated against an [`IndexSearcher`].
pub trait Query: fmt::Debug + Send + Sync {
    /// Every matching document and its score, ascending by document id.
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>>;

    /// A human readable description, for debugging.
    fn describe(&self) -> String;

    /// Explains how `doc` scores against this query.
    ///
    /// The default implementation reports the score [`matches`](Query::matches)
    /// assigns; queries with a scoring model worth unpacking override it.
    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let score = self
            .matches(searcher)?
            .into_iter()
            .find(|(matched, _)| *matched == doc)
            .map(|(_, score)| score)
            .unwrap_or(0.0);
        Ok(Explanation::new(score, self.describe()))
    }

    /// The `(field, term)` pairs this query looks for.
    ///
    /// Used by highlighting and other term-driven rewrites. The default is
    /// empty; term-bearing queries override it.
    fn extract_terms(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// A query that matches terms by expansion rather than by a single term,
/// Lucene's `MultiTermQuery`.
///
/// The implementing queries ([`PrefixQuery`], [`WildcardQuery`],
/// [`FuzzyQuery`], [`RegexpQuery`], [`AutomatonQuery`] and
/// [`TermRangeQuery`]) each enumerate the terms they accept, which is what
/// [`SpanMultiTermQueryWrapper`](super::SpanMultiTermQueryWrapper) needs to turn
/// them into positional spans.
pub trait MultiTermQuery: Query {
    /// The field whose terms are expanded.
    fn field(&self) -> &str;

    /// Every indexed term of [`field`](MultiTermQuery::field) this query
    /// accepts.
    fn terms(&self, searcher: &IndexSearcher) -> Vec<String>;
}

/// Matches documents containing a single term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermQuery {
    field: String,
    term: String,
}

impl TermQuery {
    /// Creates a query for `term` in `field`.
    pub fn new(field: impl Into<String>, term: impl Into<String>) -> Self {
        TermQuery {
            field: field.into(),
            term: term.into(),
        }
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The term being searched.
    pub fn term(&self) -> &str {
        &self.term
    }
}

impl Query for TermQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let doc_freq = reader.doc_freq(&self.field, &self.term);
        if doc_freq == 0 {
            return Ok(Vec::new());
        }
        let doc_count = i64::from(reader.max_doc());
        let average_length = searcher.average_field_length(&self.field);
        let sum_total_term_freq = reader.field_length_sum(&self.field);
        let total_term_freq = reader.total_term_freq(&self.field, &self.term);

        Ok(reader
            .postings_detailed(&self.field, &self.term)?
            .into_iter()
            .map(|(doc, freq, _)| {
                let length = searcher.field_length(doc, &self.field);
                let score = searcher.similarity().score(
                    &TermStats::new(
                        freq as f32,
                        length,
                        average_length,
                        i64::from(doc_freq),
                        doc_count,
                    )
                    .with_totals(total_term_freq, sum_total_term_freq),
                );
                (doc, score)
            })
            .collect())
    }

    fn describe(&self) -> String {
        format!("{}:{}", self.field, self.term)
    }

    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let reader = searcher.reader();
        let doc_freq = i64::from(reader.doc_freq(&self.field, &self.term));
        if doc_freq == 0 {
            return Ok(Explanation::new(
                0.0,
                format!("no documents contain {}:{}", self.field, self.term),
            ));
        }
        let Some(freq) = reader
            .postings_detailed(&self.field, &self.term)?
            .into_iter()
            .find(|(matched, _, _)| *matched == doc)
            .map(|(_, freq, _)| freq)
        else {
            return Ok(Explanation::new(
                0.0,
                format!("{} does not contain {}:{}", doc, self.field, self.term),
            ));
        };

        let doc_count = i64::from(reader.max_doc());
        let average_length = searcher.average_field_length(&self.field);
        let length = searcher.field_length(doc, &self.field);
        let idf = searcher.similarity().idf(doc_freq, doc_count);
        let stats = TermStats::new(freq as f32, length, average_length, doc_freq, doc_count)
            .with_totals(
                reader.total_term_freq(&self.field, &self.term),
                reader.field_length_sum(&self.field),
            );
        let score = searcher.similarity().score(&stats);

        Ok(Explanation::with_details(
            score,
            format!("weight({}:{})", self.field, self.term),
            vec![
                Explanation::new(
                    idf,
                    format!(
                        "idf, computed as ln(1 + (N - n + 0.5)/(n + 0.5)) from n={doc_freq}, N={doc_count}"
                    ),
                ),
                Explanation::new(freq as f32, "term frequency in the document"),
                Explanation::new(length, "field length"),
                Explanation::new(average_length, "average field length"),
            ],
        ))
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        vec![(self.field.clone(), self.term.clone())]
    }
}

/// Matches documents that have at least one value for a field.
///
/// Lucene's `FieldExistsQuery`: a document matches when it indexed any term of
/// `field` or carries a doc value for it. Every match scores a constant `1.0`.
///
/// Numeric and binary doc values are padded for documents without a value (a
/// numeric value defaults to `0`, a binary one to empty), so they cannot be
/// tested for presence; use a sorted field to query existence on doc values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldExistsQuery {
    field: String,
}

impl FieldExistsQuery {
    /// Creates a query matching documents that have any value for `field`.
    pub fn new(field: impl Into<String>) -> Self {
        FieldExistsQuery {
            field: field.into(),
        }
    }

    /// The field whose presence is being tested.
    pub fn field(&self) -> &str {
        &self.field
    }
}

impl Query for FieldExistsQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let mut docs: BTreeSet<i32> = BTreeSet::new();

        // Indexed fields: any document in a term's postings has the field.
        for term in reader.terms(&self.field) {
            docs.extend(reader.postings(&self.field, &term)?);
        }

        // Doc values: a live document with a value for the field exists. A
        // single numeric value, a sorted term, a sorted numeric list and a
        // sorted set are all consulted; each reports presence on its own terms.
        for doc in 0..reader.max_doc() {
            if reader.is_deleted(doc) {
                continue;
            }
            let has_value = reader.numeric_doc_value(doc, &self.field).is_some()
                || reader.sorted_doc_value(doc, &self.field).is_some()
                || !reader
                    .sorted_numeric_doc_values(doc, &self.field)
                    .is_empty()
                || !reader.sorted_set_doc_values(doc, &self.field).is_empty();
            if has_value {
                docs.insert(doc);
            }
        }

        Ok(docs.into_iter().map(|doc| (doc, 1.0)).collect())
    }

    fn describe(&self) -> String {
        format!("FieldExistsQuery [field={}]", self.field)
    }
}

/// Matches documents containing an ordered sequence of terms.
///
/// With a slop of `0` the terms must be adjacent; a larger slop allows them to
/// be separated or transposed by up to that many positions, as in Lucene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhraseQuery {
    field: String,
    terms: Vec<String>,
    slop: usize,
}

impl PhraseQuery {
    /// Creates a phrase query for already-analyzed `terms`, requiring adjacency.
    pub fn new(field: impl Into<String>, terms: Vec<String>) -> Self {
        PhraseQuery {
            field: field.into(),
            terms,
            slop: 0,
        }
    }

    /// Allows the terms to be up to `slop` positions apart.
    pub fn with_slop(mut self, slop: usize) -> Self {
        self.slop = slop;
        self
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The phrase terms, in order.
    pub fn terms(&self) -> &[String] {
        &self.terms
    }

    /// The maximum allowed positional gap.
    pub fn slop(&self) -> usize {
        self.slop
    }
}

impl Query for PhraseQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.terms.is_empty() {
            return Ok(Vec::new());
        }
        let reader = searcher.reader();

        let mut positions_by_term: Vec<BTreeMap<i32, Vec<i32>>> =
            Vec::with_capacity(self.terms.len());
        let mut doc_freq = i64::MAX;
        for term in &self.terms {
            let postings = reader.postings_detailed(&self.field, term)?;
            doc_freq = doc_freq.min(postings.len() as i64);
            positions_by_term.push(
                postings
                    .into_iter()
                    .map(|(doc, _, positions)| (doc, positions))
                    .collect(),
            );
        }
        if doc_freq == 0 {
            return Ok(Vec::new());
        }

        let doc_count = i64::from(reader.max_doc());
        let average_length = searcher.average_field_length(&self.field);
        let sum_total_term_freq = reader.field_length_sum(&self.field);
        let total_term_freq: i64 = self
            .terms
            .iter()
            .map(|term| reader.total_term_freq(&self.field, term))
            .sum();

        let mut results = Vec::new();
        let Some(first) = positions_by_term.first() else {
            return Ok(results);
        };
        for (&doc, first_positions) in first {
            if !positions_by_term[1..]
                .iter()
                .all(|map| map.contains_key(&doc))
            {
                continue;
            }

            let mut phrase_freq = 0i32;
            for &start in first_positions {
                if phrase_matches(&positions_by_term, &doc, start, self.slop) {
                    phrase_freq += 1;
                }
            }

            if phrase_freq > 0 {
                let length = searcher.field_length(doc, &self.field);
                let score = searcher.similarity().score(
                    &TermStats::new(
                        phrase_freq as f32,
                        length,
                        average_length,
                        doc_freq,
                        doc_count,
                    )
                    .with_totals(total_term_freq, sum_total_term_freq),
                );
                results.push((doc, score));
            }
        }
        results.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        if self.slop == 0 {
            format!("{}:\"{}\"", self.field, self.terms.join(" "))
        } else {
            format!("{}:\"{}\"~{}", self.field, self.terms.join(" "), self.slop)
        }
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.terms
            .iter()
            .map(|term| (self.field.clone(), term.clone()))
            .collect()
    }
}

/// Whether the phrase terms after the first fit within `slop` of `start`.
fn phrase_matches(
    positions_by_term: &[BTreeMap<i32, Vec<i32>>],
    doc: &i32,
    start: i32,
    slop: usize,
) -> bool {
    let mut previous = start;
    let mut cost = 0i32;
    for (offset, positions) in positions_by_term.iter().enumerate().skip(1) {
        let expected = start + offset as i32;
        let Some(next) = positions[doc].iter().copied().find(|&p| p > previous) else {
            return false;
        };
        cost += (next - expected).max(0);
        if cost as usize > slop {
            return false;
        }
        previous = next;
    }
    true
}

/// Matches an ordered sequence where each position accepts several terms.
///
/// Lucene's `MultiPhraseQuery`. Within one position the alternatives are
/// interchangeable — for example the synonyms a synonym filter indexes at the
/// same offset — while positions stay ordered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiPhraseQuery {
    field: String,
    positions: Vec<Vec<String>>,
    slop: usize,
}

impl MultiPhraseQuery {
    /// Creates an empty multi-phrase query over `field`.
    pub fn new(field: impl Into<String>) -> Self {
        MultiPhraseQuery {
            field: field.into(),
            positions: Vec::new(),
            slop: 0,
        }
    }

    /// Adds the alternatives accepted at ordinal `position`.
    ///
    /// Missing ordinals in between are filled with an empty alternative set,
    /// which matches nothing.
    pub fn add<V, S>(&mut self, position: usize, terms: V)
    where
        V: IntoIterator<Item = S>,
        S: Into<String>,
    {
        if self.positions.len() <= position {
            self.positions.resize(position + 1, Vec::new());
        }
        self.positions[position] = terms.into_iter().map(Into::into).collect();
    }

    /// Adds a position and returns the query, for chaining.
    pub fn with_position<V, S>(mut self, terms: V) -> Self
    where
        V: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let position = self.positions.len();
        self.add(position, terms);
        self
    }

    /// Allows the positions to drift by up to `slop`.
    pub fn with_slop(mut self, slop: usize) -> Self {
        self.slop = slop;
        self
    }
}

impl Query for MultiPhraseQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.positions.is_empty() || self.positions.iter().any(Vec::is_empty) {
            return Ok(Vec::new());
        }
        let reader = searcher.reader();

        let mut maps: Vec<BTreeMap<i32, Vec<i32>>> = Vec::with_capacity(self.positions.len());
        let mut doc_freq = i64::MAX;
        for terms in &self.positions {
            let mut by_doc: BTreeMap<i32, BTreeSet<i32>> = BTreeMap::new();
            let mut freq = 0i64;
            for term in terms {
                let postings = reader.postings_detailed(&self.field, term)?;
                freq += postings.len() as i64;
                for (doc, _, positions) in postings {
                    by_doc.entry(doc).or_default().extend(positions);
                }
            }
            doc_freq = doc_freq.min(freq);
            maps.push(
                by_doc
                    .into_iter()
                    .map(|(doc, positions)| (doc, positions.into_iter().collect()))
                    .collect(),
            );
        }
        if doc_freq == 0 {
            return Ok(Vec::new());
        }

        let doc_count = i64::from(reader.max_doc());
        let average_length = searcher.average_field_length(&self.field);
        let sum_total_term_freq = reader.field_length_sum(&self.field);
        let total_term_freq: i64 = self
            .positions
            .iter()
            .flatten()
            .map(|term| reader.total_term_freq(&self.field, term))
            .sum();

        let mut results = Vec::new();
        for (&doc, first_positions) in &maps[0] {
            if !maps[1..].iter().all(|map| map.contains_key(&doc)) {
                continue;
            }
            let mut phrase_freq = 0i32;
            for &start in first_positions {
                if multi_phrase_matches(&maps, doc, start, self.slop) {
                    phrase_freq += 1;
                }
            }
            if phrase_freq > 0 {
                let length = searcher.field_length(doc, &self.field);
                let score = searcher.similarity().score(
                    &TermStats::new(
                        phrase_freq as f32,
                        length,
                        average_length,
                        doc_freq,
                        doc_count,
                    )
                    .with_totals(total_term_freq, sum_total_term_freq),
                );
                results.push((doc, score));
            }
        }
        results.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        let positions: Vec<String> = self.positions.iter().map(|terms| terms.join("|")).collect();
        format!("{}:\"{}\"", self.field, positions.join(" "))
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.positions
            .iter()
            .flatten()
            .map(|term| (self.field.clone(), term.clone()))
            .collect()
    }
}

/// Whether each position after the first fits within `slop` of `start`.
fn multi_phrase_matches(
    maps: &[BTreeMap<i32, Vec<i32>>],
    doc: i32,
    start: i32,
    slop: usize,
) -> bool {
    let mut previous = start;
    let mut cost = 0i32;
    for (offset, map) in maps.iter().enumerate().skip(1) {
        let expected = start + offset as i32;
        let Some(next) = map[&doc].iter().copied().find(|&p| p > previous) else {
            return false;
        };
        cost += (next - expected).max(0);
        if cost as usize > slop {
            return false;
        }
        previous = next;
    }
    true
}

/// Matches any of a fixed set of terms in one field.
///
/// Lucene's `TermInSetQuery`: scores like a disjunction of [`TermQuery`]s but
/// takes the terms as an explicit set rather than a rewrite rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermInSetQuery {
    field: String,
    terms: BTreeSet<String>,
}

impl TermInSetQuery {
    /// Creates a query matching any term in `terms`.
    pub fn new<I, S>(field: impl Into<String>, terms: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        TermInSetQuery {
            field: field.into(),
            terms: terms.into_iter().map(Into::into).collect(),
        }
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The terms being searched, in sorted order.
    pub fn terms(&self) -> Vec<&str> {
        self.terms.iter().map(String::as_str).collect()
    }
}

impl Query for TermInSetQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let terms: Vec<String> = self.terms.iter().cloned().collect();
        union_term_scores(searcher, &self.field, &terms)
    }

    fn describe(&self) -> String {
        let terms: Vec<&str> = self.terms.iter().map(String::as_str).collect();
        format!("{}:({})", self.field, terms.join(" "))
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.terms
            .iter()
            .map(|term| (self.field.clone(), term.clone()))
            .collect()
    }
}

/// Matches documents with any of a set of synonym terms in one field.
///
/// Lucene's `SynonymQuery`: the terms are alternatives for a single token, so a
/// document matches when it contains any of them and is scored **as if they were
/// one term**. The document frequency is the sum of the terms' frequencies, and
/// the term frequency is the sum of their frequencies in the document. That
/// differs from [`TermInSetQuery`], which scores each term separately and adds
/// the results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SynonymQuery {
    field: String,
    terms: BTreeSet<String>,
}

impl SynonymQuery {
    /// Creates a query treating `terms` as synonyms in `field`.
    pub fn new<I, S>(field: impl Into<String>, terms: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SynonymQuery {
            field: field.into(),
            terms: terms.into_iter().map(Into::into).collect(),
        }
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The synonym terms, in sorted order.
    pub fn terms(&self) -> Vec<&str> {
        self.terms.iter().map(String::as_str).collect()
    }
}

impl Query for SynonymQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.terms.is_empty() {
            return Ok(Vec::new());
        }
        let reader = searcher.reader();
        let doc_count = i64::from(reader.max_doc());
        let average_length = searcher.average_field_length(&self.field);
        let sum_total_term_freq = reader.field_length_sum(&self.field);

        // Sum the document frequencies and accumulate each document's combined
        // term frequency, as if every synonym were the same token.
        let mut combined_doc_freq = 0i64;
        let mut frequencies: BTreeMap<i32, f32> = BTreeMap::new();
        for term in &self.terms {
            let doc_freq = reader.doc_freq(&self.field, term);
            if doc_freq == 0 {
                continue;
            }
            combined_doc_freq += i64::from(doc_freq);
            for (doc, freq, _) in reader.postings_detailed(&self.field, term)? {
                *frequencies.entry(doc).or_insert(0.0) += freq as f32;
            }
        }
        let total_term_freq: i64 = self
            .terms
            .iter()
            .map(|term| reader.total_term_freq(&self.field, term))
            .sum();
        if combined_doc_freq == 0 {
            return Ok(Vec::new());
        }

        Ok(frequencies
            .into_iter()
            .map(|(doc, freq)| {
                let length = searcher.field_length(doc, &self.field);
                let score = searcher.similarity().score(
                    &TermStats::new(freq, length, average_length, combined_doc_freq, doc_count)
                        .with_totals(total_term_freq, sum_total_term_freq),
                );
                (doc, score)
            })
            .collect())
    }

    fn describe(&self) -> String {
        let terms: Vec<&str> = self.terms.iter().map(String::as_str).collect();
        format!("Synonym({}:{})", self.field, terms.join(" "))
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.terms
            .iter()
            .map(|term| (self.field.clone(), term.clone()))
            .collect()
    }
}

/// A query that treats several fields as if their values shared one field.
///
/// Lucene's `CombinedFieldQuery`. The query pretends a synthetic field holds the
/// union of the listed fields' values: the term's document frequency becomes the
/// largest across the fields, each field's length sum is scaled by its weight,
/// and a document's term frequency and length are the weighted sums over the
/// fields that contain it. Scoring then runs through the searcher's similarity,
/// so the fields must share an analyzer and agree on whether norms are indexed.
///
/// Build one with [`CombinedFieldQuery::builder`]; weights must be at least `1`.
#[derive(Clone, Debug, PartialEq)]
pub struct CombinedFieldQuery {
    fields: BTreeMap<String, f32>,
    term: String,
}

/// Builds a [`CombinedFieldQuery`].
#[derive(Clone, Debug)]
pub struct CombinedFieldQueryBuilder {
    fields: BTreeMap<String, f32>,
    term: String,
}

impl CombinedFieldQueryBuilder {
    /// Starts a query for `term`.
    pub fn new(term: impl Into<String>) -> Self {
        CombinedFieldQueryBuilder {
            fields: BTreeMap::new(),
            term: term.into(),
        }
    }

    /// Adds `field` with weight `1`.
    pub fn add_field(self, field: impl Into<String>) -> Self {
        self.add_weighted_field(field, 1.0)
    }

    /// Adds `field` with an explicit weight.
    ///
    /// # Panics
    ///
    /// Panics when `weight` is below `1`, matching Lucene's builder.
    pub fn add_weighted_field(mut self, field: impl Into<String>, weight: f32) -> Self {
        assert!(
            weight >= 1.0,
            "weight must be greater or equal to 1, got {weight}"
        );
        self.fields.insert(field.into(), weight);
        self
    }

    /// Finishes the query.
    pub fn build(self) -> CombinedFieldQuery {
        CombinedFieldQuery {
            fields: self.fields,
            term: self.term,
        }
    }
}

impl CombinedFieldQuery {
    /// Starts building a query for `term`.
    pub fn builder(term: impl Into<String>) -> CombinedFieldQueryBuilder {
        CombinedFieldQueryBuilder::new(term)
    }

    /// The fields and their weights, sorted by field name.
    pub fn fields(&self) -> Vec<(&str, f32)> {
        self.fields
            .iter()
            .map(|(field, weight)| (field.as_str(), *weight))
            .collect()
    }

    /// The term being searched.
    pub fn term(&self) -> &str {
        &self.term
    }
}

impl Query for CombinedFieldQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let doc_count = i64::from(reader.max_doc());
        if doc_count == 0 {
            return Ok(Vec::new());
        }

        // The synthetic field's statistics: the widest document frequency among
        // the real fields, and the weighted length sum.
        let mut doc_freq = 0i64;
        let mut weighted_length_sum = 0f64;
        for (field, weight) in &self.fields {
            doc_freq = doc_freq.max(i64::from(reader.doc_freq(field, &self.term)));
            weighted_length_sum += f64::from(*weight) * reader.field_length_sum(field) as f64;
        }
        if doc_freq == 0 {
            return Ok(Vec::new());
        }
        let average_length = (weighted_length_sum as f32 / doc_count as f32).max(1.0);
        let sum_total_term_freq = weighted_length_sum as i64;
        let mut total_term_freq = 0i64;
        for field in self.fields.keys() {
            total_term_freq += reader.total_term_freq(field, &self.term);
        }

        // Each field contributes its term frequency and its norms to every
        // document where it holds the term.
        let mut frequencies: BTreeMap<i32, f32> = BTreeMap::new();
        for (field, weight) in &self.fields {
            if reader.doc_freq(field, &self.term) == 0 {
                continue;
            }
            for (doc, freq, _) in reader.postings_detailed(field, &self.term)? {
                *frequencies.entry(doc).or_insert(0.0) += weight * freq as f32;
            }
        }

        Ok(frequencies
            .into_iter()
            .map(|(doc, freq)| {
                let mut length = 0.0f32;
                for (field, weight) in &self.fields {
                    length += weight * f32::from(reader.norms(doc, field).unwrap_or(0));
                }
                let score = searcher.similarity().score(
                    &TermStats::new(freq, length, average_length, doc_freq, doc_count)
                        .with_totals(total_term_freq, sum_total_term_freq),
                );
                (doc, score)
            })
            .collect())
    }

    fn describe(&self) -> String {
        let fields: Vec<String> = self
            .fields
            .iter()
            .map(|(field, weight)| {
                if *weight == 1.0 {
                    field.clone()
                } else {
                    format!("{field}^{weight}")
                }
            })
            .collect();
        format!("CombinedFieldQuery(({}):{})", fields.join(" "), self.term)
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.fields
            .keys()
            .map(|field| (field.clone(), self.term.clone()))
            .collect()
    }
}

/// How a boolean clause must, may, or must not match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occur {
    /// The clause must match; matching documents are intersected and the clause
    /// contributes to the score.
    Must,
    /// The clause must match, but contributes no score.
    ///
    /// Filter clauses restrict the result set exactly like must clauses while
    /// leaving the score to the other clauses, so a cheap filter can be applied
    /// without diluting the rank.
    Filter,
    /// The clause may match; it contributes to the score.
    ///
    /// When the query also has a must or filter clause, should clauses are
    /// optional; otherwise at least
    /// [`minimum_number_should_match`](BooleanQuery::minimum_number_should_match)
    /// must match.
    Should,
    /// The clause must not match; matching documents are excluded.
    MustNot,
}

/// A combination of sub-queries.
pub struct BooleanQuery {
    clauses: Vec<(Occur, Box<dyn Query>)>,
    minimum_number_should_match: usize,
}

impl Default for BooleanQuery {
    fn default() -> Self {
        BooleanQuery::new()
    }
}

impl fmt::Debug for BooleanQuery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BooleanQuery")
            .field("clauses", &self.clauses.len())
            .field(
                "minimum_number_should_match",
                &self.minimum_number_should_match,
            )
            .finish()
    }
}

impl BooleanQuery {
    /// Creates an empty boolean query.
    pub fn new() -> Self {
        BooleanQuery {
            clauses: Vec::new(),
            minimum_number_should_match: 1,
        }
    }

    /// Adds a clause.
    pub fn add(&mut self, occur: Occur, query: Box<dyn Query>) {
        self.clauses.push((occur, query));
    }

    /// Adds a clause and returns the query, for chaining.
    pub fn with(mut self, occur: Occur, query: Box<dyn Query>) -> Self {
        self.add(occur, query);
        self
    }

    /// The number of should clauses that must match when the query has no must
    /// or filter clause.
    pub fn minimum_number_should_match(&self) -> usize {
        self.minimum_number_should_match
    }

    /// Sets the number of should clauses that must match when the query has no
    /// must or filter clause.
    ///
    /// The value is ignored when the query has a must or filter clause, matching
    /// Lucene: a should clause is then optional.
    pub fn set_minimum_number_should_match(&mut self, minimum: usize) {
        self.minimum_number_should_match = minimum;
    }

    /// Sets the minimum number of should clauses and returns the query.
    pub fn with_minimum_number_should_match(mut self, minimum: usize) -> Self {
        self.set_minimum_number_should_match(minimum);
        self
    }
}

impl Query for BooleanQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        // Must clauses intersect and add to the score; filter clauses intersect
        // without scoring; should clauses add to the score and count for the
        // minimum-should-match rule; must-not clause documents are removed.
        let mut must: Option<BTreeMap<i32, f32>> = None;
        let mut filter: Option<BTreeSet<i32>> = None;
        let mut should: BTreeMap<i32, (usize, f32)> = BTreeMap::new();
        let mut must_not: BTreeSet<i32> = BTreeSet::new();

        for (occur, query) in &self.clauses {
            let matches = query.matches(searcher)?;
            match occur {
                Occur::Must => {
                    let map: BTreeMap<i32, f32> = matches.into_iter().collect();
                    must = Some(match must {
                        None => map,
                        Some(previous) => previous
                            .into_iter()
                            .filter_map(|(doc, score)| {
                                map.get(&doc).map(|other| (doc, score + other))
                            })
                            .collect(),
                    });
                }
                Occur::Filter => {
                    let docs: BTreeSet<i32> = matches.into_iter().map(|(doc, _)| doc).collect();
                    filter = Some(match filter {
                        None => docs,
                        Some(previous) => previous.intersection(&docs).copied().collect(),
                    });
                }
                Occur::Should => {
                    for (doc, score) in matches {
                        let entry = should.entry(doc).or_insert((0, 0.0));
                        entry.0 += 1;
                        entry.1 += score;
                    }
                }
                Occur::MustNot => {
                    must_not.extend(matches.into_iter().map(|(doc, _)| doc));
                }
            }
        }

        // A must or filter clause makes the query's document set explicit; the
        // should clauses then only contribute score. Without either, at least
        // `minimum_number_should_match` should clauses must match.
        let mut results: Vec<(i32, f32)> = if must.is_some() || filter.is_some() {
            let required: BTreeSet<i32> = match (must.as_ref(), filter.as_ref()) {
                (Some(must), Some(filter)) => must
                    .keys()
                    .copied()
                    .filter(|doc| filter.contains(doc))
                    .collect(),
                (Some(must), None) => must.keys().copied().collect(),
                (None, Some(filter)) => filter.iter().copied().collect(),
                (None, None) => unreachable!("one of must/filter is present"),
            };
            let must_scores = must.unwrap_or_default();
            required
                .into_iter()
                .map(|doc| {
                    let score = must_scores.get(&doc).copied().unwrap_or(0.0)
                        + should.get(&doc).map(|&(_, score)| score).unwrap_or(0.0);
                    (doc, score)
                })
                .collect()
        } else {
            should
                .iter()
                .filter(|&(_, &(count, _))| count >= self.minimum_number_should_match)
                .map(|(&doc, &(_, score))| (doc, score))
                .collect()
        };

        results.retain(|(doc, _)| !must_not.contains(doc));
        results.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        let clauses: Vec<String> = self
            .clauses
            .iter()
            .map(|(occur, query)| format!("{occur:?}({})", query.describe()))
            .collect();
        format!("BooleanQuery({})", clauses.join(", "))
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.clauses
            .iter()
            .flat_map(|(_, query)| query.extract_terms())
            .collect()
    }

    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let mut details = Vec::with_capacity(self.clauses.len());
        let mut must_failed = false;
        let mut must_not_matched = false;
        let mut should_matched = 0usize;
        for (occur, query) in &self.clauses {
            let explanation = query.explain(searcher, doc)?;
            match occur {
                Occur::Must | Occur::Filter if !explanation.is_match() => must_failed = true,
                Occur::MustNot if explanation.is_match() => must_not_matched = true,
                Occur::Should if explanation.is_match() => should_matched += 1,
                _ => {}
            }
            details.push(explanation);
        }

        // Should clauses gate the query only when no must or filter clause sets
        // the document set.
        let has_required = self
            .clauses
            .iter()
            .any(|(occur, _)| matches!(occur, Occur::Must | Occur::Filter));
        if !has_required && should_matched < self.minimum_number_should_match {
            must_failed = true;
        }

        if must_failed || must_not_matched {
            return Ok(Explanation::with_details(
                0.0,
                "failure to match boolean query",
                details,
            ));
        }

        // Filter clauses must match but never contribute to the score.
        let value = self
            .clauses
            .iter()
            .zip(&details)
            .filter(|((occur, _), explanation)| {
                !matches!(occur, Occur::Filter) && explanation.is_match()
            })
            .map(|(_, explanation)| explanation.value())
            .sum();
        Ok(Explanation::with_details(value, "sum of:", details))
    }
}

/// Matches every document with a constant score of `1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchAllDocsQuery;

impl Query for MatchAllDocsQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        Ok(searcher
            .reader()
            .live_docs()
            .into_iter()
            .enumerate()
            .filter(|&(_, alive)| alive)
            .map(|(doc, _)| (doc as i32, 1.0))
            .collect())
    }

    fn describe(&self) -> String {
        "*:*".to_string()
    }
}

/// Scores a document as the sum of several [`TermQuery`]s over one field.
///
/// Shared by the term-expanding queries (prefix, wildcard, fuzzy, range).
fn union_term_scores(
    searcher: &IndexSearcher,
    field: &str,
    terms: &[String],
) -> Result<Vec<(i32, f32)>> {
    let mut scores: BTreeMap<i32, f32> = BTreeMap::new();
    for term in terms {
        for (doc, score) in TermQuery::new(field, term.clone()).matches(searcher)? {
            *scores.entry(doc).or_insert(0.0) += score;
        }
    }
    Ok(scores.into_iter().collect())
}

/// Matches documents whose field contains a term starting with `prefix`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefixQuery {
    field: String,
    prefix: String,
}

impl PrefixQuery {
    /// Creates a prefix query.
    pub fn new(field: impl Into<String>, prefix: impl Into<String>) -> Self {
        PrefixQuery {
            field: field.into(),
            prefix: prefix.into(),
        }
    }
}

impl MultiTermQuery for PrefixQuery {
    fn field(&self) -> &str {
        &self.field
    }

    fn terms(&self, searcher: &IndexSearcher) -> Vec<String> {
        searcher
            .reader()
            .terms_with_prefix(&self.field, &self.prefix)
    }
}

impl Query for PrefixQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        union_term_scores(searcher, self.field(), &self.terms(searcher))
    }

    fn describe(&self) -> String {
        format!("{}:{}*", self.field, self.prefix)
    }
}

/// Matches documents whose field contains a term matching a `*`/`?` pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WildcardQuery {
    field: String,
    pattern: String,
}

impl WildcardQuery {
    /// Creates a wildcard query. `*` matches any run of characters and `?`
    /// matches exactly one.
    pub fn new(field: impl Into<String>, pattern: impl Into<String>) -> Self {
        WildcardQuery {
            field: field.into(),
            pattern: pattern.into(),
        }
    }
}

impl MultiTermQuery for WildcardQuery {
    fn field(&self) -> &str {
        &self.field
    }

    fn terms(&self, searcher: &IndexSearcher) -> Vec<String> {
        let pattern: Vec<char> = self.pattern.chars().collect();
        searcher
            .reader()
            .terms(&self.field)
            .into_iter()
            .filter(|term| wildcard_match(&pattern, &term.chars().collect::<Vec<_>>()))
            .collect()
    }
}

impl Query for WildcardQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        union_term_scores(searcher, self.field(), &self.terms(searcher))
    }

    fn describe(&self) -> String {
        format!("{}:{}", self.field, self.pattern)
    }
}

/// Matches documents whose field contains a term within `max_edits` of `term`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyQuery {
    field: String,
    term: String,
    max_edits: usize,
}

impl FuzzyQuery {
    /// Creates a fuzzy query with the given edit-distance budget.
    pub fn new(field: impl Into<String>, term: impl Into<String>, max_edits: usize) -> Self {
        FuzzyQuery {
            field: field.into(),
            term: term.into(),
            max_edits,
        }
    }
}

impl MultiTermQuery for FuzzyQuery {
    fn field(&self) -> &str {
        &self.field
    }

    fn terms(&self, searcher: &IndexSearcher) -> Vec<String> {
        let needle: Vec<char> = self.term.chars().collect();
        searcher
            .reader()
            .terms(&self.field)
            .into_iter()
            .filter(|term| {
                let candidate: Vec<char> = term.chars().collect();
                within_edits(&needle, &candidate, self.max_edits)
            })
            .collect()
    }
}

impl Query for FuzzyQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        union_term_scores(searcher, self.field(), &self.terms(searcher))
    }

    fn describe(&self) -> String {
        format!("{}:{}~{}", self.field, self.term, self.max_edits)
    }
}

/// Matches documents whose field contains a term matching a regular expression.
///
/// Lucene's `RegexpQuery`; the pattern is matched against the whole term.
#[derive(Clone, Debug)]
pub struct RegexpQuery {
    field: String,
    pattern: String,
    regex: Regex,
}

impl RegexpQuery {
    /// Compiles `pattern` and creates a query over `field`.
    pub fn new(field: impl Into<String>, pattern: impl Into<String>) -> Result<Self> {
        let pattern = pattern.into();
        let regex = Regex::new(&pattern)?;
        Ok(RegexpQuery {
            field: field.into(),
            pattern,
            regex,
        })
    }
}

impl MultiTermQuery for RegexpQuery {
    fn field(&self) -> &str {
        &self.field
    }

    fn terms(&self, searcher: &IndexSearcher) -> Vec<String> {
        searcher
            .reader()
            .terms(&self.field)
            .into_iter()
            .filter(|term| self.regex.is_match(term))
            .collect()
    }
}

impl Query for RegexpQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        union_term_scores(searcher, self.field(), &self.terms(searcher))
    }

    fn describe(&self) -> String {
        format!("{}:/{}/", self.field, self.pattern)
    }
}

/// Matches documents whose field contains a term accepted by a finite-state
/// automaton, a port of Lucene's `org.apache.lucene.search.AutomatonQuery`.
///
/// The automaton runs over a term's Unicode code points, so a term matches when
/// the **whole** term is accepted from the initial state. Build one with
/// [`crate::util::automaton`] directly or from a pattern with
/// [`crate::util::regexp::compile`]. This is the general form of the
/// term-expanding queries ([`PrefixQuery`], [`RegexpQuery`], …).
///
/// The automaton must be deterministic (every state's transitions sorted and
/// disjoint, as produced by [`crate::util::automaton::operations`] and
/// `regexp::compile`); [`RunAutomaton`] debug-asserts this precondition.
///
/// Scoring does **not** match Lucene: Lucene's `AutomatonQuery` is a
/// `MultiTermQuery` rewritten to a constant score, whereas here a match scores
/// as the sum of the BM25 scores of the accepted terms, like the other
/// term-expanding queries in this module. The set of matched documents is
/// identical; only the scores and ranking differ.
///
/// An automaton whose initial state is accepting (e.g. `regexp::compile("a*")`)
/// accepts the empty string; if the field's analyzer indexes an empty term, that
/// term matches, as it does in Lucene.
#[derive(Clone, Debug)]
pub struct AutomatonQuery {
    field: String,
    automaton: RunAutomaton,
    description: String,
}

impl AutomatonQuery {
    /// Creates a query matching terms in `field` accepted by `automaton`.
    pub fn new(field: impl Into<String>, automaton: Automaton) -> Self {
        let field = field.into();
        let description = format!("{field}:automaton");
        AutomatonQuery {
            field,
            automaton: RunAutomaton::new(automaton),
            description,
        }
    }

    /// Creates a query whose [`describe`](Query::describe) reports `description`.
    pub fn with_description(
        field: impl Into<String>,
        automaton: Automaton,
        description: impl Into<String>,
    ) -> Self {
        AutomatonQuery {
            field: field.into(),
            automaton: RunAutomaton::new(automaton),
            description: description.into(),
        }
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// Whether `term` is accepted by the automaton.
    pub fn accepts(&self, term: &str) -> bool {
        let labels: Vec<i32> = term.chars().map(|ch| ch as i32).collect();
        self.automaton.run(&labels)
    }
}

impl MultiTermQuery for AutomatonQuery {
    fn field(&self) -> &str {
        &self.field
    }

    fn terms(&self, searcher: &IndexSearcher) -> Vec<String> {
        searcher
            .reader()
            .terms(&self.field)
            .into_iter()
            .filter(|term| self.accepts(term))
            .collect()
    }
}

impl Query for AutomatonQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        union_term_scores(searcher, self.field(), &self.terms(searcher))
    }

    fn describe(&self) -> String {
        self.description.clone()
    }
}

/// Matches documents whose field contains a term between two bounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermRangeQuery {
    field: String,
    lower: Option<String>,
    upper: Option<String>,
    include_lower: bool,
    include_upper: bool,
}

impl TermRangeQuery {
    /// Creates a range query; `None` bounds are treated as unbounded.
    pub fn new(
        field: impl Into<String>,
        lower: Option<String>,
        upper: Option<String>,
        include_lower: bool,
        include_upper: bool,
    ) -> Self {
        TermRangeQuery {
            field: field.into(),
            lower,
            upper,
            include_lower,
            include_upper,
        }
    }
}

impl MultiTermQuery for TermRangeQuery {
    fn field(&self) -> &str {
        &self.field
    }

    fn terms(&self, searcher: &IndexSearcher) -> Vec<String> {
        searcher
            .reader()
            .terms(&self.field)
            .into_iter()
            .filter(|term| {
                let above = match &self.lower {
                    None => true,
                    Some(lower) if self.include_lower => term >= lower,
                    Some(lower) => term > lower,
                };
                let below = match &self.upper {
                    None => true,
                    Some(upper) if self.include_upper => term <= upper,
                    Some(upper) => term < upper,
                };
                above && below
            })
            .collect()
    }
}

impl Query for TermRangeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        union_term_scores(searcher, self.field(), &self.terms(searcher))
    }

    fn describe(&self) -> String {
        let lower = self.lower.as_deref().unwrap_or("*");
        let upper = self.upper.as_deref().unwrap_or("*");
        format!(
            "{}:{}[{} TO {}]{}",
            self.field,
            if self.include_lower { "[" } else { "{" },
            lower,
            upper,
            if self.include_upper { "]" } else { "}" }
        )
    }
}

/// Glob match where `*` matches any run and `?` matches one character.
fn wildcard_match(pattern: &[char], text: &[char]) -> bool {
    let mut p = 0;
    let mut t = 0;
    let mut star: Option<usize> = None;
    let mut star_text = 0;

    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            star_text = t;
            p += 1;
        } else if let Some(s) = star {
            p = s + 1;
            star_text += 1;
            t = star_text;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

/// Whether the Levenshtein distance between `a` and `b` is at most `max_edits`.
pub(crate) fn within_edits(a: &[char], b: &[char], max_edits: usize) -> bool {
    if a.len().abs_diff(b.len()) > max_edits {
        return false;
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()] <= max_edits
}

/// Matches live documents whose field value falls within a range.
///
/// For a single-dimension points field this answers through the BKD tree, like
/// Lucene's `PointRangeQuery`. Otherwise it falls back to scanning the live
/// documents and checking each numeric doc value — fine at this port's scale,
/// and the same result Lucene's `NumericDocValuesField.newSlowRangeQuery`
/// produces. Both paths score every match a constant `1.0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericRangeQuery {
    field: String,
    min: Option<i64>,
    max: Option<i64>,
    include_min: bool,
    include_max: bool,
}

impl NumericRangeQuery {
    /// Creates a range query; `None` bounds are unbounded.
    pub fn new(
        field: impl Into<String>,
        min: Option<i64>,
        max: Option<i64>,
        include_min: bool,
        include_max: bool,
    ) -> Self {
        NumericRangeQuery {
            field: field.into(),
            min,
            max,
            include_min,
            include_max,
        }
    }
}

/// A single-dimension points field's closed packed-byte search range.
enum PackedRange {
    /// The inclusive packed range `[min, max]` to intersect.
    Range(Vec<u8>, Vec<u8>),
    /// Bounds that can never be honored, so no point matches.
    Empty,
}

/// Translates i64 `[min, max]` bounds into a single-dimension points field's
/// closed packed-byte range, the encoding Lucene's `PointRangeQuery` builds.
///
/// Exclusivity is applied first, with checked arithmetic so a bound that
/// overflows the i64 range matches nothing instead of panicking. The result is
/// then clamped to the field width (`4` bytes for an int, `8` for a long)
/// before the order-preserving encoding. Returns `None` for any other width,
/// signaling the caller to fall back to the doc-values scan.
fn packed_range(
    bytes_per_dim: usize,
    min: Option<i64>,
    max: Option<i64>,
    include_min: bool,
    include_max: bool,
) -> Option<PackedRange> {
    let lower = match (min, include_min) {
        (None, _) => None,
        (Some(min), true) => Some(min),
        (Some(min), false) => match min.checked_add(1) {
            Some(value) => Some(value),
            None => return Some(PackedRange::Empty),
        },
    };
    let upper = match (max, include_max) {
        (None, _) => None,
        (Some(max), true) => Some(max),
        (Some(max), false) => match max.checked_sub(1) {
            Some(value) => Some(value),
            None => return Some(PackedRange::Empty),
        },
    };

    match bytes_per_dim {
        4 => {
            // Clamp the lower bound up and the upper bound down: a bound
            // wholly outside the int width must not collapse toward the
            // opposite extreme, so a range entirely above or below i32 yields
            // an empty interval instead of a bogus one-ended range. Only a
            // `None` bound defaults to the field's own extreme.
            let low = lower
                .unwrap_or(i64::from(i32::MIN))
                .max(i64::from(i32::MIN));
            let high = upper
                .unwrap_or(i64::from(i32::MAX))
                .min(i64::from(i32::MAX));
            if low > high {
                return Some(PackedRange::Empty);
            }
            let low = low as i32;
            let high = high as i32;
            Some(PackedRange::Range(
                int_to_sortable_bytes(low).to_vec(),
                int_to_sortable_bytes(high).to_vec(),
            ))
        }
        8 => {
            let low = lower.unwrap_or(i64::MIN);
            let high = upper.unwrap_or(i64::MAX);
            if low > high {
                return Some(PackedRange::Empty);
            }
            Some(PackedRange::Range(
                long_to_sortable_bytes(low).to_vec(),
                long_to_sortable_bytes(high).to_vec(),
            ))
        }
        _ => None,
    }
}

/// The `(doc, 1.0)` matches of a single-dimension points field inside a packed
/// range, sorted ascending and deduplicated by document.
///
/// Range queries all score matches `1.0`, Lucene's constant score for a
/// `PointRangeQuery`.
fn points_range_matches(
    reader: &crate::index::IndexReader,
    field: &str,
    range: PackedRange,
) -> Vec<(i32, f32)> {
    let (min, max) = match range {
        PackedRange::Empty => return Vec::new(),
        PackedRange::Range(min, max) => (min, max),
    };
    let mut results = Vec::new();
    reader.points_intersect(field, &min, &max, &mut |doc, _| {
        results.push((doc, 1.0));
        true
    });
    results.sort_unstable_by_key(|&(doc, _)| doc);
    results.dedup_by_key(|(doc, _)| *doc);
    results
}

impl Query for NumericRangeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();

        // A single-dimension points field answers through the BKD tree.
        if let Some(config) = reader.points_config(&self.field)
            && config.num_dims == 1
            && let Some(range) = packed_range(
                config.bytes_per_dim,
                self.min,
                self.max,
                self.include_min,
                self.include_max,
            )
        {
            return Ok(points_range_matches(reader, &self.field, range));
        }

        // Fallback: scan every live document's numeric doc value.
        let mut results = Vec::new();
        for (doc, alive) in reader.live_docs().into_iter().enumerate() {
            if !alive {
                continue;
            }
            let doc = doc as i32;
            let Some(value) = reader.numeric_doc_value(doc, &self.field) else {
                continue;
            };
            let above = match self.min {
                None => true,
                Some(min) if self.include_min => value >= min,
                Some(min) => value > min,
            };
            let below = match self.max {
                None => true,
                Some(max) if self.include_max => value <= max,
                Some(max) => value < max,
            };
            if above && below {
                results.push((doc, 1.0));
            }
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        let min = self.min.map_or("*".to_string(), |min| min.to_string());
        let max = self.max.map_or("*".to_string(), |max| max.to_string());
        format!(
            "{}:{} TO {}{}",
            self.field,
            if self.include_min {
                min
            } else {
                format!("({min}")
            },
            max,
            if self.include_max { "]" } else { ")" }
        )
    }
}

/// A range query over a single-dimension `f32` points field.
///
/// Lucene's `FloatPoint.newRangeQuery`. The float bounds are encoded through
/// [`float_to_sortable_int`](crate::util::numeric::float_to_sortable_int), so a
/// range answers off the BKD points index written by
/// [`Field::float_point`](crate::document::Field::float_point). An exclusive
/// bound steps one sortable unit — one ULP — away from the float bound.
#[derive(Clone, Debug)]
pub struct FloatPointRangeQuery {
    field: String,
    min: Option<f32>,
    max: Option<f32>,
    include_min: bool,
    include_max: bool,
}

impl FloatPointRangeQuery {
    /// Creates a range query; `None` bounds are unbounded.
    pub fn new(
        field: impl Into<String>,
        min: Option<f32>,
        max: Option<f32>,
        include_min: bool,
        include_max: bool,
    ) -> Self {
        FloatPointRangeQuery {
            field: field.into(),
            min,
            max,
            include_min,
            include_max,
        }
    }
}

impl Query for FloatPointRangeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let Some(config) = reader.points_config(&self.field) else {
            return Ok(Vec::new());
        };
        if config.num_dims != 1 || config.bytes_per_dim != 4 {
            return Ok(Vec::new());
        }
        // A 4-byte float point packs through the sortable-int transform, so the
        // integer packed-range path builds exactly the right bytes.
        let min = self
            .min
            .map(|value| i64::from(float_to_sortable_int(value)));
        let max = self
            .max
            .map(|value| i64::from(float_to_sortable_int(value)));
        let Some(range) = packed_range(4, min, max, self.include_min, self.include_max) else {
            return Ok(Vec::new());
        };
        Ok(points_range_matches(reader, &self.field, range))
    }

    fn describe(&self) -> String {
        let min = self.min.map_or("*".to_string(), |min| min.to_string());
        let max = self.max.map_or("*".to_string(), |max| max.to_string());
        format!(
            "{}:{} TO {}{}",
            self.field,
            if self.include_min {
                min
            } else {
                format!("({min}")
            },
            max,
            if self.include_max { "]" } else { ")" }
        )
    }
}

/// A range query over a single-dimension `f64` points field.
///
/// Lucene's `DoublePoint.newRangeQuery`. The float bounds are encoded through
/// [`double_to_sortable_long`](crate::util::numeric::double_to_sortable_long),
/// so a range answers off the BKD points index written by
/// [`Field::double_point`](crate::document::Field::double_point). An exclusive
/// bound steps one sortable unit — one ULP — away from the float bound.
#[derive(Clone, Debug)]
pub struct DoublePointRangeQuery {
    field: String,
    min: Option<f64>,
    max: Option<f64>,
    include_min: bool,
    include_max: bool,
}

impl DoublePointRangeQuery {
    /// Creates a range query; `None` bounds are unbounded.
    pub fn new(
        field: impl Into<String>,
        min: Option<f64>,
        max: Option<f64>,
        include_min: bool,
        include_max: bool,
    ) -> Self {
        DoublePointRangeQuery {
            field: field.into(),
            min,
            max,
            include_min,
            include_max,
        }
    }
}

impl Query for DoublePointRangeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let Some(config) = reader.points_config(&self.field) else {
            return Ok(Vec::new());
        };
        if config.num_dims != 1 || config.bytes_per_dim != 8 {
            return Ok(Vec::new());
        }
        let min = self.min.map(double_to_sortable_long);
        let max = self.max.map(double_to_sortable_long);
        let Some(range) = packed_range(8, min, max, self.include_min, self.include_max) else {
            return Ok(Vec::new());
        };
        Ok(points_range_matches(reader, &self.field, range))
    }

    fn describe(&self) -> String {
        let min = self.min.map_or("*".to_string(), |min| min.to_string());
        let max = self.max.map_or("*".to_string(), |max| max.to_string());
        format!(
            "{}:{} TO {}{}",
            self.field,
            if self.include_min {
                min
            } else {
                format!("({min}")
            },
            max,
            if self.include_max { "]" } else { ")" }
        )
    }
}

/// Matches documents whose points field holds a value inside a packed box.
///
/// Lucene's `PointRangeQuery`, the query behind every numeric point field's
/// `newExactQuery`/`newRangeQuery`, `LatLonPoint.newBoxQuery`, and
/// `InetAddressPoint.newRangeQuery`. A document matches when any of its points
/// lies inside the inclusive `[min, max]` box, each bound being a packed
/// `num_dims * bytes_per_dim` value; the bounds are compared dimension by
/// dimension, bytewise. Every match scores a constant `1.0`.
///
/// The box is answered through the BKD tree. Querying a points field whose
/// dimension count differs from the query's is an error, Lucene's
/// `numIndexDimensions` check; querying a field that does not exist matches
/// nothing.
#[derive(Clone, Debug)]
pub struct PointRangeQuery {
    field: String,
    num_dims: usize,
    min: Vec<u8>,
    max: Vec<u8>,
}

impl PointRangeQuery {
    /// Creates a query from already packed bounds, Lucene's
    /// `PointRangeQuery(String, byte[], byte[], int)`.
    ///
    /// Both bounds must be the field's full `num_dims * bytes_per_dim` packed
    /// value.
    pub fn new(field: impl Into<String>, num_dims: usize, min: Vec<u8>, max: Vec<u8>) -> Self {
        PointRangeQuery {
            field: field.into(),
            num_dims,
            min,
            max,
        }
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The number of dimensions the packed bounds carry.
    pub fn num_dims(&self) -> usize {
        self.num_dims
    }

    /// The inclusive lower bound.
    pub fn min(&self) -> &[u8] {
        &self.min
    }

    /// The inclusive upper bound.
    pub fn max(&self) -> &[u8] {
        &self.max
    }
}

impl Query for PointRangeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        let Some(config) = reader.points_config(&self.field) else {
            return Ok(Vec::new());
        };
        if config.num_dims != self.num_dims {
            return Err(Error::illegal_argument(format!(
                "field=\"{}\" was indexed with numIndexDimensions={} but this query has \
                 numDims={}",
                self.field, config.num_dims, self.num_dims
            )));
        }
        let width = config.bytes_per_point();
        let query_width = self.min.len();
        if query_width != width || self.max.len() != query_width {
            return Err(Error::illegal_argument(format!(
                "field=\"{}\" was indexed with bytesPerDim={} but this query has bytesPerDim={}",
                self.field,
                config.bytes_per_dim,
                query_width / self.num_dims.max(1)
            )));
        }
        if self.min > self.max {
            return Ok(Vec::new());
        }
        let mut results = Vec::new();
        reader.points_intersect(&self.field, &self.min, &self.max, &mut |doc, _| {
            results.push((doc, 1.0));
            true
        });
        results.sort_unstable_by_key(|&(doc, _)| doc);
        results.dedup_by_key(|(doc, _)| *doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        format!(
            "{}:[{} TO {}]",
            self.field,
            to_hex(&self.min),
            to_hex(&self.max)
        )
    }
}

/// Lowercase hex of a packed value, for a query description.
fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Matches documents whose points field holds one of a set of values.
///
/// Lucene's `PointInSetQuery`, the query behind `IntPoint.newSetQuery`,
/// `LongPoint.newSetQuery`, `FloatPoint.newSetQuery` and
/// `DoublePoint.newSetQuery`: a document matches when any of its points equals
/// a value in the set. The set is answered off the BKD points index by visiting
/// the field's points and keeping the packed values that are present.
#[derive(Clone, Debug)]
pub struct PointInSetQuery {
    field: String,
    /// Packed points, each `num_dims * bytes_per_dim` bytes.
    points: BTreeSet<Vec<u8>>,
}

impl PointInSetQuery {
    /// Creates a query from already packed points.
    ///
    /// Each point must be the field's full `num_dims * bytes_per_dim` packed
    /// value; a point of any other length never matches.
    pub fn new<I>(field: impl Into<String>, points: I) -> Self
    where
        I: IntoIterator<Item = Vec<u8>>,
    {
        PointInSetQuery {
            field: field.into(),
            points: points.into_iter().collect(),
        }
    }

    /// Creates a query over the given `i32` values, Lucene's
    /// `IntPoint.newSetQuery`.
    pub fn ints<I>(field: impl Into<String>, values: I) -> Self
    where
        I: IntoIterator<Item = i32>,
    {
        PointInSetQuery::new(
            field,
            values
                .into_iter()
                .map(|value| int_to_sortable_bytes(value).to_vec()),
        )
    }

    /// Creates a query over the given `i64` values, Lucene's
    /// `LongPoint.newSetQuery`.
    pub fn longs<I>(field: impl Into<String>, values: I) -> Self
    where
        I: IntoIterator<Item = i64>,
    {
        PointInSetQuery::new(
            field,
            values
                .into_iter()
                .map(|value| long_to_sortable_bytes(value).to_vec()),
        )
    }

    /// Creates a query over the given `f32` values, Lucene's
    /// `FloatPoint.newSetQuery`.
    pub fn floats<I>(field: impl Into<String>, values: I) -> Self
    where
        I: IntoIterator<Item = f32>,
    {
        PointInSetQuery::new(
            field,
            values
                .into_iter()
                .map(|value| float_to_sortable_bytes(value).to_vec()),
        )
    }

    /// Creates a query over the given `f64` values, Lucene's
    /// `DoublePoint.newSetQuery`.
    pub fn doubles<I>(field: impl Into<String>, values: I) -> Self
    where
        I: IntoIterator<Item = f64>,
    {
        PointInSetQuery::new(
            field,
            values
                .into_iter()
                .map(|value| double_to_sortable_bytes(value).to_vec()),
        )
    }

    /// The field being matched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The number of packed points in the set.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Whether the set is empty, in which case nothing matches.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

impl Query for PointInSetQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.points.is_empty() {
            return Ok(Vec::new());
        }
        let reader = searcher.reader();
        let Some(config) = reader.points_config(&self.field) else {
            return Ok(Vec::new());
        };
        let width = config.bytes_per_point();
        let mut results = Vec::new();
        for (doc, value) in reader.points(&self.field) {
            if value.len() == width && self.points.contains(&value) {
                results.push((doc, 1.0));
            }
        }
        results.sort_unstable_by_key(|&(doc, _)| doc);
        results.dedup_by_key(|(doc, _)| *doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        let points: Vec<String> = self
            .points
            .iter()
            .map(|point| {
                point
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            })
            .collect();
        format!("{}:({})", self.field, points.join(" "))
    }
}

/// Finds the `k` nearest-neighbour documents to a query vector.
///
/// Lucene's `KnnFloatVectorQuery`. Each segment is searched through its HNSW
/// graph when one was written, using an `ef_search` beam, and by a flat scan
/// otherwise; either way the field's similarity function scores the candidates
/// and the best `k` documents are returned.
///
/// An optional [`with_filter`](KnnFloatVectorQuery::with_filter) query restricts
/// the candidates, mirroring Lucene's filtered KNN: the graph is still walked
/// through excluded documents, but only documents the filter matches are scored.
///
/// The field must be a dense vector field (see
/// [`Field::vector`](crate::document::Field::vector)). A query vector whose
/// length does not match the field's dimensions is an error.
#[derive(Debug)]
pub struct KnnFloatVectorQuery {
    field: String,
    query_vector: Vec<f32>,
    k: usize,
    ef_search: usize,
    filter: Option<Box<dyn Query>>,
}

/// The default search beam width (`efSearch`) for a graph-backed KNN query.
pub const DEFAULT_EF_SEARCH: usize = 100;

impl KnnFloatVectorQuery {
    /// Creates a query for the `k` documents nearest `query_vector` in `field`.
    pub fn new(field: impl Into<String>, query_vector: Vec<f32>, k: usize) -> Self {
        KnnFloatVectorQuery {
            field: field.into(),
            query_vector,
            k,
            ef_search: DEFAULT_EF_SEARCH,
            filter: None,
        }
    }

    /// Sets the search beam width (`efSearch`) used when a graph is available.
    ///
    /// A larger beam explores more of the graph and improves recall at the cost
    /// of speed; it is raised to at least `k`.
    pub fn with_ef_search(mut self, ef_search: usize) -> Self {
        self.ef_search = ef_search;
        self
    }

    /// Restricts the search to documents `filter` matches.
    ///
    /// The filter is evaluated once per search and only matching documents are
    /// scored, mirroring Lucene's filtered KNN. The graph walk still travels
    /// through excluded documents, so a selective filter does not degrade to a
    /// full scan.
    pub fn with_filter(mut self, filter: impl Query + 'static) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// The filter restricting the candidates, if one was set.
    pub fn filter(&self) -> Option<&dyn Query> {
        self.filter.as_deref()
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The query vector.
    pub fn query_vector(&self) -> &[f32] {
        &self.query_vector
    }

    /// The number of neighbours to return.
    pub fn k(&self) -> usize {
        self.k
    }

    /// The search beam width.
    pub fn ef_search(&self) -> usize {
        self.ef_search
    }
}

impl Query for KnnFloatVectorQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        match &self.filter {
            Some(filter) => {
                // Evaluate the filter once, then restrict the vector search to
                // the documents it matches.
                let allowed: BTreeSet<i32> = filter
                    .matches(searcher)?
                    .into_iter()
                    .map(|(doc, _)| doc)
                    .collect();
                searcher.reader().knn_search_filtered(
                    &self.field,
                    &self.query_vector,
                    self.k,
                    self.ef_search,
                    Some(&allowed),
                )
            }
            None => searcher.reader().knn_search(
                &self.field,
                &self.query_vector,
                self.k,
                self.ef_search,
            ),
        }
    }

    fn describe(&self) -> String {
        let filter = match &self.filter {
            Some(filter) => format!(", filter={}", filter.describe()),
            None => String::new(),
        };
        format!(
            "KnnFloatVectorQuery [field={}, k={}, dims={}{filter}]",
            self.field,
            self.k,
            self.query_vector.len()
        )
    }
}

/// Finds the `k` nearest-neighbour documents to a query **byte** vector.
///
/// Lucene's `KnnByteVectorQuery`. It behaves exactly like
/// [`KnnFloatVectorQuery`] except that the field's samples are signed 8-bit
/// integers and the comparison uses Lucene's integer byte arithmetic, so the
/// scores differ from the float path even for the same field shape.
///
/// The field must be a dense byte-vector field (see
/// [`Field::byte_vector`](crate::document::Field::byte_vector)). A query vector
/// whose length does not match the field's dimensions is an error.
#[derive(Debug)]
pub struct KnnByteVectorQuery {
    field: String,
    query_vector: Vec<i8>,
    k: usize,
    ef_search: usize,
    filter: Option<Box<dyn Query>>,
}

impl KnnByteVectorQuery {
    /// Creates a query for the `k` documents nearest `query_vector` in `field`.
    pub fn new(field: impl Into<String>, query_vector: Vec<i8>, k: usize) -> Self {
        KnnByteVectorQuery {
            field: field.into(),
            query_vector,
            k,
            ef_search: DEFAULT_EF_SEARCH,
            filter: None,
        }
    }

    /// Sets the search beam width (`efSearch`) used when a graph is available.
    pub fn with_ef_search(mut self, ef_search: usize) -> Self {
        self.ef_search = ef_search;
        self
    }

    /// Restricts the search to documents `filter` matches.
    pub fn with_filter(mut self, filter: impl Query + 'static) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// The filter restricting the candidates, if one was set.
    pub fn filter(&self) -> Option<&dyn Query> {
        self.filter.as_deref()
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The query vector.
    pub fn query_vector(&self) -> &[i8] {
        &self.query_vector
    }

    /// The number of neighbours to return.
    pub fn k(&self) -> usize {
        self.k
    }

    /// The search beam width.
    pub fn ef_search(&self) -> usize {
        self.ef_search
    }
}

impl Query for KnnByteVectorQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        match &self.filter {
            Some(filter) => {
                let allowed: BTreeSet<i32> = filter
                    .matches(searcher)?
                    .into_iter()
                    .map(|(doc, _)| doc)
                    .collect();
                searcher.reader().knn_byte_search_filtered(
                    &self.field,
                    &self.query_vector,
                    self.k,
                    self.ef_search,
                    Some(&allowed),
                )
            }
            None => searcher.reader().knn_byte_search(
                &self.field,
                &self.query_vector,
                self.k,
                self.ef_search,
            ),
        }
    }

    fn describe(&self) -> String {
        let filter = match &self.filter {
            Some(filter) => format!(", filter={}", filter.describe()),
            None => String::new(),
        };
        format!(
            "KnnByteVectorQuery [field={}, k={}, dims={}{filter}]",
            self.field,
            self.k,
            self.query_vector.len()
        )
    }
}

/// Finds the `k` nearest-neighbour documents to a query **half-precision**
/// vector.
///
/// Lucene's `KnnFloat16VectorQuery`. It behaves exactly like
/// [`KnnFloatVectorQuery`] — the samples are compared with float arithmetic —
/// except that the field stores each sample in 16 bits, so a query sample is
/// narrowed to a half before scoring and the field's stored samples are widened
/// back on read.
///
/// The field must be a dense half-vector field (see
/// [`Field::float16_vector`](crate::document::Field::float16_vector)). A query
/// vector whose length does not match the field's dimensions is an error.
#[derive(Debug)]
pub struct KnnFloat16VectorQuery {
    field: String,
    query_vector: Vec<f32>,
    k: usize,
    ef_search: usize,
    filter: Option<Box<dyn Query>>,
}

impl KnnFloat16VectorQuery {
    /// Creates a query for the `k` documents nearest `query_vector` in `field`.
    pub fn new(field: impl Into<String>, query_vector: Vec<f32>, k: usize) -> Self {
        KnnFloat16VectorQuery {
            field: field.into(),
            query_vector,
            k,
            ef_search: DEFAULT_EF_SEARCH,
            filter: None,
        }
    }

    /// Sets the search beam width (`efSearch`) used when a graph is available.
    pub fn with_ef_search(mut self, ef_search: usize) -> Self {
        self.ef_search = ef_search;
        self
    }

    /// Restricts the search to documents `filter` matches.
    pub fn with_filter(mut self, filter: impl Query + 'static) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// The filter restricting the candidates, if one was set.
    pub fn filter(&self) -> Option<&dyn Query> {
        self.filter.as_deref()
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The query vector.
    pub fn query_vector(&self) -> &[f32] {
        &self.query_vector
    }

    /// The number of neighbours to return.
    pub fn k(&self) -> usize {
        self.k
    }

    /// The search beam width.
    pub fn ef_search(&self) -> usize {
        self.ef_search
    }
}

impl Query for KnnFloat16VectorQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        match &self.filter {
            Some(filter) => {
                let allowed: BTreeSet<i32> = filter
                    .matches(searcher)?
                    .into_iter()
                    .map(|(doc, _)| doc)
                    .collect();
                searcher.reader().knn_float16_search_filtered(
                    &self.field,
                    &self.query_vector,
                    self.k,
                    self.ef_search,
                    Some(&allowed),
                )
            }
            None => searcher.reader().knn_float16_search(
                &self.field,
                &self.query_vector,
                self.k,
                self.ef_search,
            ),
        }
    }

    fn describe(&self) -> String {
        let filter = match &self.filter {
            Some(filter) => format!(", filter={}", filter.describe()),
            None => String::new(),
        };
        format!(
            "KnnFloat16VectorQuery [field={}, k={}, dims={}{filter}]",
            self.field,
            self.k,
            self.query_vector.len()
        )
    }
}

/// Matches no documents.///
/// Useful as the analyzed form of an empty query, and as a placeholder in
/// boolean rewrites.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchNoDocsQuery;

impl Query for MatchNoDocsQuery {
    fn matches(&self, _searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        Ok(Vec::new())
    }

    fn describe(&self) -> String {
        "<no docs>".to_string()
    }
}

/// Wraps a query, giving every match the same constant score.
///
/// Lucene's `ConstantScoreQuery`: the wrapped query decides which documents
/// match, but relevance is a fixed `boost` (default `1.0`).
#[derive(Debug)]
pub struct ConstantScoreQuery {
    inner: Box<dyn Query>,
    boost: f32,
}

impl ConstantScoreQuery {
    /// Creates a constant-score query with boost `1.0`.
    pub fn new(inner: Box<dyn Query>) -> Self {
        ConstantScoreQuery { inner, boost: 1.0 }
    }

    /// Sets the constant score returned for each match.
    pub fn with_boost(mut self, boost: f32) -> Self {
        self.boost = boost;
        self
    }
}

impl Query for ConstantScoreQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        Ok(self
            .inner
            .matches(searcher)?
            .into_iter()
            .map(|(doc, _)| (doc, self.boost))
            .collect())
    }

    fn describe(&self) -> String {
        format!("ConstantScore({})^ {}", self.inner.describe(), self.boost)
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.inner.extract_terms()
    }

    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let inner = self.inner.explain(searcher, doc)?;
        if !inner.is_match() {
            return Ok(Explanation::with_details(
                0.0,
                "no match on required clause of constant score query",
                vec![inner],
            ));
        }
        Ok(Explanation::with_details(
            self.boost,
            format!("ConstantScore({})^ {}", self.inner.describe(), self.boost),
            vec![inner],
        ))
    }
}

/// Wraps a query, multiplying every match's score by `boost`.
///
/// Lucene's `BoostQuery`.
#[derive(Debug)]
pub struct BoostQuery {
    inner: Box<dyn Query>,
    boost: f32,
}

impl BoostQuery {
    /// Creates a boost query.
    pub fn new(inner: Box<dyn Query>, boost: f32) -> Self {
        BoostQuery { inner, boost }
    }
}

impl Query for BoostQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        Ok(self
            .inner
            .matches(searcher)?
            .into_iter()
            .map(|(doc, score)| (doc, score * self.boost))
            .collect())
    }

    fn describe(&self) -> String {
        format!("{}^ {}", self.inner.describe(), self.boost)
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.inner.extract_terms()
    }

    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let inner = self.inner.explain(searcher, doc)?;
        Ok(Explanation::with_details(
            inner.value() * self.boost,
            format!("boost {} * {}", self.boost, inner.description()),
            vec![inner],
        ))
    }
}

/// Adds a context query's score to documents that match a main query.
///
/// Lucene's `BoostingQuery`: a document must match `match_query`, and when it
/// also matches `context_query` its score gains `boost` times the context
/// score. A positive `boost` promotes context matches; a negative `boost`
/// demotes them.
#[derive(Debug)]
pub struct BoostingQuery {
    match_query: Box<dyn Query>,
    context_query: Box<dyn Query>,
    boost: f32,
}

impl BoostingQuery {
    /// Creates a boosting query with the Lucene default `boost` of `0.5`.
    pub fn new(match_query: Box<dyn Query>, context_query: Box<dyn Query>) -> Self {
        BoostingQuery {
            match_query,
            context_query,
            boost: 0.5,
        }
    }

    /// Sets the weight applied to documents that match the context.
    pub fn with_boost(mut self, boost: f32) -> Self {
        self.boost = boost;
        self
    }
}

impl Query for BoostingQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let mut scores: BTreeMap<i32, f32> =
            self.match_query.matches(searcher)?.into_iter().collect();
        for (doc, score) in self.context_query.matches(searcher)? {
            if let Some(entry) = scores.get_mut(&doc) {
                *entry += self.boost * score;
            }
        }
        Ok(scores.into_iter().collect())
    }

    fn describe(&self) -> String {
        format!(
            "BoostingQuery(match={}, context={}, boost={})",
            self.match_query.describe(),
            self.context_query.describe(),
            self.boost
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        let mut terms = self.match_query.extract_terms();
        terms.extend(self.context_query.extract_terms());
        terms
    }
}

/// Scores a document as the maximum across sub-queries, plus a tie-breaker.
///
/// Lucene's `DisjunctionMaxQuery`: for each document, the score is the highest
/// sub-query score plus `tie_breaker` times the sum of the others.
#[derive(Debug)]
pub struct DisjunctionMaxQuery {
    queries: Vec<Box<dyn Query>>,
    tie_breaker: f32,
}

impl DisjunctionMaxQuery {
    /// Creates a disjunction-max query with tie-breaker `0.0`.
    pub fn new(queries: Vec<Box<dyn Query>>) -> Self {
        DisjunctionMaxQuery {
            queries,
            tie_breaker: 0.0,
        }
    }

    /// Sets the tie-breaker weight for non-maximum matches.
    pub fn with_tie_breaker(mut self, tie_breaker: f32) -> Self {
        self.tie_breaker = tie_breaker;
        self
    }
}

impl Query for DisjunctionMaxQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let mut best: BTreeMap<i32, f32> = BTreeMap::new();
        let mut total: BTreeMap<i32, f32> = BTreeMap::new();
        for query in &self.queries {
            for (doc, score) in query.matches(searcher)? {
                best.entry(doc)
                    .and_modify(|current| *current = current.max(score))
                    .or_insert(score);
                *total.entry(doc).or_insert(0.0) += score;
            }
        }
        Ok(best
            .into_iter()
            .map(|(doc, max)| {
                let sum = total[&doc];
                (doc, max + self.tie_breaker * (sum - max))
            })
            .collect())
    }

    fn describe(&self) -> String {
        let clauses: Vec<String> = self.queries.iter().map(|query| query.describe()).collect();
        format!(
            "DisjunctionMax({})~{}",
            clauses.join(", "),
            self.tie_breaker
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.queries
            .iter()
            .flat_map(|query| query.extract_terms())
            .collect()
    }

    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let mut details = Vec::with_capacity(self.queries.len());
        let mut best = 0.0f32;
        let mut sum = 0.0f32;
        for query in &self.queries {
            let explanation = query.explain(searcher, doc)?;
            best = best.max(explanation.value());
            sum += explanation.value();
            details.push(explanation);
        }
        if best == 0.0 {
            return Ok(Explanation::with_details(
                0.0,
                "no matching clause",
                details,
            ));
        }
        let value = best + self.tie_breaker * (sum - best);
        Ok(Explanation::with_details(
            value,
            format!("max of: (tie break {})", self.tie_breaker),
            details,
        ))
    }
}

/// Evaluates an optional filter once and returns the set of documents it
/// matches, or `None` when there is no filter.
fn filter_docs(
    filter: &Option<Box<dyn Query>>,
    searcher: &IndexSearcher,
) -> Result<Option<BTreeSet<i32>>> {
    match filter {
        Some(filter) => Ok(Some(
            filter
                .matches(searcher)?
                .into_iter()
                .map(|(doc, _)| doc)
                .collect(),
        )),
        None => Ok(None),
    }
}

/// Returns every document whose vector is similar enough to a query vector.
///
/// Lucene's `FloatVectorSimilarityQuery`. Instead of the `k` nearest
/// neighbours it keeps every document whose similarity to `target` is at least
/// `result_similarity`, scored by that similarity. The scan is exact — the HNSW
/// graph is not consulted — so the result set is complete.
///
/// The field must be a dense vector field (see
/// [`Field::vector`](crate::document::Field::vector)). A target whose length
/// does not match the field's dimensions is an error.
#[derive(Debug)]
pub struct FloatVectorSimilarityQuery {
    field: String,
    target: Vec<f32>,
    result_similarity: f32,
    filter: Option<Box<dyn Query>>,
}

impl FloatVectorSimilarityQuery {
    /// Creates a query keeping documents that score at least
    /// `result_similarity`.
    ///
    /// # Panics
    ///
    /// Panics if `result_similarity` is `NaN`.
    pub fn new(field: impl Into<String>, target: Vec<f32>, result_similarity: f32) -> Self {
        assert!(
            !result_similarity.is_nan(),
            "resultSimilarity must have a valid value"
        );
        FloatVectorSimilarityQuery {
            field: field.into(),
            target,
            result_similarity,
            filter: None,
        }
    }

    /// Restricts the search to documents `filter` matches.
    pub fn with_filter(mut self, filter: impl Query + 'static) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// The filter restricting the candidates, if one was set.
    pub fn filter(&self) -> Option<&dyn Query> {
        self.filter.as_deref()
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The query vector.
    pub fn target(&self) -> &[f32] {
        &self.target
    }

    /// The similarity a document must reach to be returned.
    pub fn result_similarity(&self) -> f32 {
        self.result_similarity
    }
}

impl Query for FloatVectorSimilarityQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let allowed = filter_docs(&self.filter, searcher)?;
        searcher.reader().vector_similarity_search(
            &self.field,
            &self.target,
            self.result_similarity,
            allowed.as_ref(),
        )
    }

    fn describe(&self) -> String {
        let filter = match &self.filter {
            Some(filter) => format!(", filter={}", filter.describe()),
            None => String::new(),
        };
        format!(
            "FloatVectorSimilarityQuery [field={}, dims={}, resultSimilarity={}{filter}]",
            self.field,
            self.target.len(),
            self.result_similarity
        )
    }
}

/// Returns every document whose **byte** vector is similar enough to a query
/// vector, Lucene's `ByteVectorSimilarityQuery`.
///
/// Behaves like [`FloatVectorSimilarityQuery`] except that the field's samples
/// are signed 8-bit integers compared with Lucene's integer byte arithmetic,
/// so the scores differ from the float path even for the same field shape.
#[derive(Debug)]
pub struct ByteVectorSimilarityQuery {
    field: String,
    target: Vec<i8>,
    result_similarity: f32,
    filter: Option<Box<dyn Query>>,
}

impl ByteVectorSimilarityQuery {
    /// Creates a query keeping documents that score at least
    /// `result_similarity`.
    ///
    /// # Panics
    ///
    /// Panics if `result_similarity` is `NaN`.
    pub fn new(field: impl Into<String>, target: Vec<i8>, result_similarity: f32) -> Self {
        assert!(
            !result_similarity.is_nan(),
            "resultSimilarity must have a valid value"
        );
        ByteVectorSimilarityQuery {
            field: field.into(),
            target,
            result_similarity,
            filter: None,
        }
    }

    /// Restricts the search to documents `filter` matches.
    pub fn with_filter(mut self, filter: impl Query + 'static) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// The filter restricting the candidates, if one was set.
    pub fn filter(&self) -> Option<&dyn Query> {
        self.filter.as_deref()
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The query vector.
    pub fn target(&self) -> &[i8] {
        &self.target
    }

    /// The similarity a document must reach to be returned.
    pub fn result_similarity(&self) -> f32 {
        self.result_similarity
    }
}

impl Query for ByteVectorSimilarityQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let allowed = filter_docs(&self.filter, searcher)?;
        let target: Vec<f32> = self
            .target
            .iter()
            .map(|&sample| f32::from(sample))
            .collect();
        searcher.reader().vector_similarity_search(
            &self.field,
            &target,
            self.result_similarity,
            allowed.as_ref(),
        )
    }

    fn describe(&self) -> String {
        let filter = match &self.filter {
            Some(filter) => format!(", filter={}", filter.describe()),
            None => String::new(),
        };
        format!(
            "ByteVectorSimilarityQuery [field={}, dims={}, resultSimilarity={}{filter}]",
            self.field,
            self.target.len(),
            self.result_similarity
        )
    }
}

/// Returns every document whose **half-precision** vector is similar enough to
/// a query vector, Lucene's `Float16VectorSimilarityQuery`.
///
/// The target is narrowed to a half before the comparison, so the query uses
/// the same precision the field stores.
#[derive(Debug)]
pub struct Float16VectorSimilarityQuery {
    field: String,
    target: Vec<f32>,
    result_similarity: f32,
    filter: Option<Box<dyn Query>>,
}

impl Float16VectorSimilarityQuery {
    /// Creates a query keeping documents that score at least
    /// `result_similarity`.
    ///
    /// # Panics
    ///
    /// Panics if `result_similarity` is `NaN`.
    pub fn new(field: impl Into<String>, target: Vec<f32>, result_similarity: f32) -> Self {
        assert!(
            !result_similarity.is_nan(),
            "resultSimilarity must have a valid value"
        );
        Float16VectorSimilarityQuery {
            field: field.into(),
            target,
            result_similarity,
            filter: None,
        }
    }

    /// Restricts the search to documents `filter` matches.
    pub fn with_filter(mut self, filter: impl Query + 'static) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// The filter restricting the candidates, if one was set.
    pub fn filter(&self) -> Option<&dyn Query> {
        self.filter.as_deref()
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The query vector.
    pub fn target(&self) -> &[f32] {
        &self.target
    }

    /// The similarity a document must reach to be returned.
    pub fn result_similarity(&self) -> f32 {
        self.result_similarity
    }
}

impl Query for Float16VectorSimilarityQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let allowed = filter_docs(&self.filter, searcher)?;
        let target: Vec<f32> = self
            .target
            .iter()
            .map(|&sample| f16_bits_to_f32(f32_to_f16_bits(sample)))
            .collect();
        searcher.reader().vector_similarity_search(
            &self.field,
            &target,
            self.result_similarity,
            allowed.as_ref(),
        )
    }

    fn describe(&self) -> String {
        let filter = match &self.filter {
            Some(filter) => format!(", filter={}", filter.describe()),
            None => String::new(),
        };
        format!(
            "Float16VectorSimilarityQuery [field={}, dims={}, resultSimilarity={}{filter}]",
            self.field,
            self.target.len(),
            self.result_similarity
        )
    }
}

/// How a [`BlendedTermQuery`] merges the per-term scores, Lucene's
/// `BlendedTermQuery.RewriteMethod`.
#[derive(Clone, Debug, PartialEq)]
pub enum BlendedRewrite {
    /// Sum the per-term scores, so several decent matches can beat one good one.
    Boolean,
    /// Take the best score plus `tie` times the rest, so one good match beats
    /// several average ones.
    DisjunctionMax {
        /// The weight given to the non-maximum matches.
        tie: f32,
    },
}

impl BlendedRewrite {
    /// The default rewrite, Lucene's `DISJUNCTION_MAX_REWRITE` with a tie of
    /// `0.01`.
    pub const DEFAULT: BlendedRewrite = BlendedRewrite::DisjunctionMax { tie: 0.01 };
}

/// One term of a [`BlendedTermQuery`]: its field, its text and its boost.
#[derive(Clone, Debug, PartialEq)]
pub struct BlendedTerm {
    field: String,
    term: String,
    boost: f32,
}

impl BlendedTerm {
    /// The term's field.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The term's text.
    pub fn term(&self) -> &str {
        &self.term
    }

    /// The term's boost.
    pub fn boost(&self) -> f32 {
        self.boost
    }
}

/// Builds a [`BlendedTermQuery`].
///
/// Lucene's `BlendedTermQuery.Builder`.
#[derive(Clone, Debug)]
pub struct BlendedTermQueryBuilder {
    terms: Vec<BlendedTerm>,
    rewrite: BlendedRewrite,
}

impl Default for BlendedTermQueryBuilder {
    fn default() -> Self {
        BlendedTermQueryBuilder {
            terms: Vec::new(),
            rewrite: BlendedRewrite::DEFAULT,
        }
    }
}

impl BlendedTermQueryBuilder {
    /// Creates an empty builder using the default rewrite.
    pub fn new() -> Self {
        BlendedTermQueryBuilder::default()
    }

    /// Adds a term with boost `1`.
    pub fn add(mut self, field: impl Into<String>, term: impl Into<String>) -> Self {
        self.terms.push(BlendedTerm {
            field: field.into(),
            term: term.into(),
            boost: 1.0,
        });
        self
    }

    /// Adds a term with an explicit boost.
    pub fn add_weighted(
        mut self,
        field: impl Into<String>,
        term: impl Into<String>,
        boost: f32,
    ) -> Self {
        self.terms.push(BlendedTerm {
            field: field.into(),
            term: term.into(),
            boost,
        });
        self
    }

    /// Selects how the per-term scores are merged.
    pub fn set_rewrite(mut self, rewrite: BlendedRewrite) -> Self {
        self.rewrite = rewrite;
        self
    }

    /// Builds the query, sorting the terms so equality ignores insertion order.
    pub fn build(mut self) -> BlendedTermQuery {
        self.terms
            .sort_by(|left, right| (&left.field, &left.term).cmp(&(&right.field, &right.term)));
        BlendedTermQuery {
            terms: self.terms,
            rewrite: self.rewrite,
        }
    }
}

/// A query that blends index statistics across several terms, Lucene's
/// `BlendedTermQuery`.
///
/// Every term is scored as if it occurred in as many documents as the *most*
/// common of the terms — the artificial document frequency is the maximum
/// across the terms — so synonyms or cross-field terms produce comparable
/// scores instead of the rarer term winning by default. Each term carries a
/// boost and the merged score follows the chosen [`BlendedRewrite`].
#[derive(Clone, Debug, PartialEq)]
pub struct BlendedTermQuery {
    terms: Vec<BlendedTerm>,
    rewrite: BlendedRewrite,
}

impl BlendedTermQuery {
    /// Starts building a blended term query.
    pub fn builder() -> BlendedTermQueryBuilder {
        BlendedTermQueryBuilder::new()
    }

    /// The blended terms, sorted by field then text.
    pub fn terms(&self) -> &[BlendedTerm] {
        &self.terms
    }

    /// How the per-term scores are merged.
    pub fn rewrite(&self) -> &BlendedRewrite {
        &self.rewrite
    }
}

impl Query for BlendedTermQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        if self.terms.is_empty() {
            return Ok(Vec::new());
        }
        let reader = searcher.reader();
        let doc_count = i64::from(reader.max_doc());

        // The artificial document frequency is the largest across the terms, so
        // the rarest term's idf is pulled down to the commonest term's.
        let mut artificial_df = 0i64;
        for term in &self.terms {
            artificial_df = artificial_df.max(i64::from(reader.doc_freq(&term.field, &term.term)));
        }
        if artificial_df == 0 {
            return Ok(Vec::new());
        }

        let mut best: BTreeMap<i32, f32> = BTreeMap::new();
        let mut total: BTreeMap<i32, f32> = BTreeMap::new();
        for term in &self.terms {
            let average_length = searcher.average_field_length(&term.field);
            let sum_total_term_freq = reader.field_length_sum(&term.field);
            let total_term_freq = reader.total_term_freq(&term.field, &term.term);
            for (doc, freq, _) in reader.postings_detailed(&term.field, &term.term)? {
                let length = searcher.field_length(doc, &term.field);
                let score = searcher.similarity().score(
                    &TermStats::new(
                        freq as f32,
                        length,
                        average_length,
                        artificial_df,
                        doc_count,
                    )
                    .with_totals(total_term_freq, sum_total_term_freq),
                ) * term.boost;
                best.entry(doc)
                    .and_modify(|current| *current = current.max(score))
                    .or_insert(score);
                *total.entry(doc).or_insert(0.0) += score;
            }
        }

        Ok(best
            .into_iter()
            .map(|(doc, max)| {
                let sum = total[&doc];
                let score = match self.rewrite {
                    BlendedRewrite::Boolean => sum,
                    BlendedRewrite::DisjunctionMax { tie } => max + tie * (sum - max),
                };
                (doc, score)
            })
            .collect())
    }

    fn describe(&self) -> String {
        let parts: Vec<String> = self
            .terms
            .iter()
            .map(|term| {
                if term.boost == 1.0 {
                    format!("{}:{}", term.field, term.term)
                } else {
                    format!("{}:{}^{}", term.field, term.term, term.boost)
                }
            })
            .collect();
        format!("Blended({})", parts.join(" "))
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.terms
            .iter()
            .map(|term| (term.field.clone(), term.term.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    #[test]
    fn wildcard_matches_globs() {
        assert!(wildcard_match(&chars("*"), &chars("anything")));
        assert!(wildcard_match(&chars("f?x"), &chars("fox")));
        assert!(wildcard_match(&chars("*ox"), &chars("fox")));
        assert!(wildcard_match(&chars("fo*"), &chars("fox")));
        assert!(wildcard_match(&chars("f*x"), &chars("foobarx")));
        assert!(wildcard_match(&chars("fox"), &chars("fox")));
        assert!(!wildcard_match(&chars("f?x"), &chars("fx")));
        assert!(!wildcard_match(&chars("fox"), &chars("foxy")));
        assert!(!wildcard_match(&chars("b?x"), &chars("fox")));
    }

    #[test]
    fn edit_distance_respects_budget() {
        assert!(within_edits(&chars("fox"), &chars("fox"), 0));
        assert!(within_edits(&chars("quik"), &chars("quick"), 1));
        assert!(within_edits(&chars("fox"), &chars("fix"), 1));
        assert!(!within_edits(&chars("fox"), &chars("fix"), 0));
        assert!(!within_edits(&chars("fox"), &chars("dog"), 1));
        // Length difference larger than the budget short-circuits.
        assert!(!within_edits(&chars("fox"), &chars("foxes"), 1));
    }
}
