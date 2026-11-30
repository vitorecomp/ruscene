//! Executing queries against an index, Lucene's `IndexSearcher`.

use crate::error::Result;
use crate::index::IndexReader;

use super::{BM25Similarity, Explanation, Query, ScoreDoc, Sort, TopDocs};

/// Searches an [`IndexReader`] and ranks the results.
pub struct IndexSearcher {
    reader: IndexReader,
    similarity: BM25Similarity,
}

impl IndexSearcher {
    /// Creates a searcher using the default BM25 similarity.
    pub fn new(reader: IndexReader) -> Self {
        IndexSearcher {
            reader,
            similarity: BM25Similarity::new(),
        }
    }

    /// Creates a searcher with an explicit similarity.
    pub fn with_similarity(reader: IndexReader, similarity: BM25Similarity) -> Self {
        IndexSearcher { reader, similarity }
    }

    /// The underlying reader.
    pub fn reader(&self) -> &IndexReader {
        &self.reader
    }

    /// The scoring model in use.
    pub fn similarity(&self) -> &BM25Similarity {
        &self.similarity
    }

    /// The mean field length across the collection, at least `1.0`.
    pub fn average_field_length(&self, field: &str) -> f32 {
        let doc_count = self.reader.max_doc();
        if doc_count == 0 {
            return 1.0;
        }
        (self.reader.field_length_sum(field) as f32 / doc_count as f32).max(1.0)
    }

    /// The field length of one document, from its norms.
    pub fn field_length(&self, doc: i32, field: &str) -> f32 {
        self.reader.norms(doc, field).map(f32::from).unwrap_or(1.0)
    }

    /// Runs `query`, returning the best `top_n` documents.
    pub fn search(&self, query: &dyn Query, top_n: usize) -> Result<TopDocs> {
        let mut hits = query.matches(self)?;
        let total_hits = hits.len() as i64;
        hits.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        hits.truncate(top_n);

        let score_docs = hits
            .into_iter()
            .map(|(doc, score)| ScoreDoc { doc, score })
            .collect();
        Ok(TopDocs {
            total_hits,
            score_docs,
        })
    }

    /// Runs `query` and returns only the total number of matches.
    pub fn count(&self, query: &dyn Query) -> Result<i64> {
        Ok(query.matches(self)?.len() as i64)
    }

    /// Explains how `doc` scores against `query`.
    pub fn explain(&self, query: &dyn Query, doc: i32) -> Result<Explanation> {
        query.explain(self, doc)
    }

    /// Runs `query`, ordering the hits by `sort` instead of by score.
    ///
    /// Scores are still computed, so [`SortField::Score`](super::SortField::Score)
    /// can be mixed with doc values fields.
    pub fn search_sorted(&self, query: &dyn Query, top_n: usize, sort: &Sort) -> Result<TopDocs> {
        let hits = query.matches(self)?;
        let total_hits = hits.len() as i64;
        let mut score_docs: Vec<ScoreDoc> = hits
            .into_iter()
            .map(|(doc, score)| ScoreDoc { doc, score })
            .collect();
        score_docs.sort_by(|a, b| sort.compare(self, a, b));
        score_docs.truncate(top_n);
        Ok(TopDocs {
            total_hits,
            score_docs,
        })
    }
}
