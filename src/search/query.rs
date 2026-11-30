//! Queries, Lucene's `org.apache.lucene.search.Query` family.
//!
//! This port evaluates queries eagerly: [`Query::matches`] returns every
//! matching `(doc, score)` pair, which [`super::IndexSearcher`] then ranks.
//! Lucene streams through `Scorer`s instead; that interface can replace the
//! eager one without changing the query types.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::error::Result;

use super::IndexSearcher;

/// A query that can be evaluated against an [`IndexSearcher`].
pub trait Query: fmt::Debug + Send + Sync {
    /// Every matching document and its score, ascending by document id.
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>>;

    /// A human readable description, for debugging.
    fn describe(&self) -> String;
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

        Ok(reader
            .postings_detailed(&self.field, &self.term)?
            .into_iter()
            .map(|(doc, freq, _)| {
                let length = searcher.field_length(doc, &self.field);
                let score = searcher.similarity().score(
                    freq as f32,
                    length,
                    average_length,
                    i64::from(doc_freq),
                    doc_count,
                );
                (doc, score)
            })
            .collect())
    }

    fn describe(&self) -> String {
        format!("{}:{}", self.field, self.term)
    }
}

/// Matches documents containing an ordered sequence of adjacent terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhraseQuery {
    field: String,
    terms: Vec<String>,
}

impl PhraseQuery {
    /// Creates a phrase query for already-analyzed `terms`.
    pub fn new(field: impl Into<String>, terms: Vec<String>) -> Self {
        PhraseQuery {
            field: field.into(),
            terms,
        }
    }

    /// The field being searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The phrase terms, in order.
    pub fn terms(&self) -> &[String] {
        &self.terms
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
                let ordered = positions_by_term
                    .iter()
                    .enumerate()
                    .skip(1)
                    .all(|(offset, map)| map[&doc].binary_search(&(start + offset as i32)).is_ok());
                if ordered {
                    phrase_freq += 1;
                }
            }

            if phrase_freq > 0 {
                let length = searcher.field_length(doc, &self.field);
                let score = searcher.similarity().score(
                    phrase_freq as f32,
                    length,
                    average_length,
                    doc_freq,
                    doc_count,
                );
                results.push((doc, score));
            }
        }
        results.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(results)
    }

    fn describe(&self) -> String {
        format!("{}:\"{}\"", self.field, self.terms.join(" "))
    }
}

/// How a boolean clause must, may, or must not match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occur {
    /// The clause must match; matching documents are intersected.
    Must,
    /// The clause may match; it contributes to the score.
    Should,
    /// The clause must not match; matching documents are excluded.
    MustNot,
}

/// A combination of sub-queries.
#[derive(Default)]
pub struct BooleanQuery {
    clauses: Vec<(Occur, Box<dyn Query>)>,
}

impl fmt::Debug for BooleanQuery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BooleanQuery")
            .field("clauses", &self.clauses.len())
            .finish()
    }
}

impl BooleanQuery {
    /// Creates an empty boolean query.
    pub fn new() -> Self {
        BooleanQuery::default()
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
}

impl Query for BooleanQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let mut must: Option<BTreeMap<i32, f32>> = None;
        let mut should: BTreeMap<i32, f32> = BTreeMap::new();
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
                Occur::Should => {
                    for (doc, score) in matches {
                        *should.entry(doc).or_insert(0.0) += score;
                    }
                }
                Occur::MustNot => {
                    must_not.extend(matches.into_iter().map(|(doc, _)| doc));
                }
            }
        }

        let mut results = match must {
            Some(must) => must
                .into_iter()
                .map(|(doc, score)| (doc, score + should.get(&doc).copied().unwrap_or(0.0)))
                .collect::<Vec<_>>(),
            None => should.into_iter().collect(),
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
