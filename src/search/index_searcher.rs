//! Executing queries against an index, Lucene's `IndexSearcher`.

use crate::error::Result;
use crate::index::IndexReader;

use super::{
    BM25Similarity, Collector, Explanation, Query, Rescorer, ScoreDoc, Similarity, Sort, TopDocs,
};

/// Searches an [`IndexReader`] and ranks the results.
pub struct IndexSearcher {
    reader: IndexReader,
    similarity: Box<dyn Similarity>,
}

impl IndexSearcher {
    /// Creates a searcher using the default BM25 similarity.
    pub fn new(reader: IndexReader) -> Self {
        IndexSearcher {
            reader,
            similarity: Box::new(BM25Similarity::new()),
        }
    }

    /// Creates a searcher with an explicit similarity.
    pub fn with_similarity(reader: IndexReader, similarity: impl Similarity + 'static) -> Self {
        IndexSearcher {
            reader,
            similarity: Box::new(similarity),
        }
    }

    /// Creates a searcher from an already boxed similarity.
    pub fn with_boxed_similarity(reader: IndexReader, similarity: Box<dyn Similarity>) -> Self {
        IndexSearcher { reader, similarity }
    }

    /// The underlying reader.
    pub fn reader(&self) -> &IndexReader {
        &self.reader
    }

    /// The scoring model in use.
    pub fn similarity(&self) -> &dyn Similarity {
        &*self.similarity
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
        let hits = self.ranked(query)?;
        Ok(top_docs_from(hits, top_n))
    }

    /// Re-ranks `top_docs` with `rescorer`, returning the best `top_n` hits.
    ///
    /// Lucene's `IndexSearcher.rescore`: the first pass gathers candidates
    /// cheaply, then the rescorer re-scores them with a more precise model.
    pub fn rescore(
        &self,
        rescorer: &dyn Rescorer,
        top_docs: &TopDocs,
        top_n: usize,
    ) -> Result<TopDocs> {
        rescorer.rescore(self, top_docs, top_n)
    }

    /// Runs `query`, returning the best documents ranked strictly after `after`.
    ///
    /// Pairs with a previous [`TopDocs`]: pass its last hit to page through the
    /// result set without re-returning earlier documents.
    pub fn search_after(
        &self,
        query: &dyn Query,
        after: &ScoreDoc,
        top_n: usize,
    ) -> Result<TopDocs> {
        let hits = self.ranked(query)?;
        let total_hits = hits.len() as i64;
        let score_docs = hits
            .into_iter()
            .filter(|hit| ranks_after(hit, after))
            .take(top_n)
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

    /// Feeds every match of `query` to `collector`, in ascending document order.
    ///
    /// The eager counterpart of Lucene's `IndexSearcher.search(Query, Collector)`.
    pub fn collect(&self, query: &dyn Query, collector: &mut dyn Collector) -> Result<()> {
        for (doc, score) in query.matches(self)? {
            collector.collect(doc, score);
            if collector.is_terminated() {
                break;
            }
        }
        Ok(())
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
        let hits = self.sorted(query, sort)?;
        Ok(top_docs_from(hits, top_n))
    }

    /// Runs `query` under `sort`, returning hits ranked strictly after `after`.
    pub fn search_sorted_after(
        &self,
        query: &dyn Query,
        after: &ScoreDoc,
        top_n: usize,
        sort: &Sort,
    ) -> Result<TopDocs> {
        let hits = self.sorted(query, sort)?;
        let total_hits = hits.len() as i64;
        let keys = sort.precompute_numeric(&self.reader);
        let score_docs = hits
            .into_iter()
            .filter(|hit| {
                sort.compare_precomputed(self, &keys, hit, after) == std::cmp::Ordering::Greater
            })
            .take(top_n)
            .collect();
        Ok(TopDocs {
            total_hits,
            score_docs,
        })
    }

    /// Every matching document, best first by score.
    fn ranked(&self, query: &dyn Query) -> Result<Vec<ScoreDoc>> {
        let mut hits = query.matches(self)?;
        hits.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(hits
            .into_iter()
            .map(|(doc, score)| ScoreDoc { doc, score })
            .collect())
    }

    /// Every matching document, ordered by `sort`.
    fn sorted(&self, query: &dyn Query, sort: &Sort) -> Result<Vec<ScoreDoc>> {
        let hits = query.matches(self)?;
        let mut score_docs: Vec<ScoreDoc> = hits
            .into_iter()
            .map(|(doc, score)| ScoreDoc { doc, score })
            .collect();
        let keys = sort.precompute_numeric(&self.reader);
        score_docs.sort_by(|a, b| sort.compare_precomputed(self, &keys, a, b));
        Ok(score_docs)
    }
}

/// Truncates ranked `hits` to `top_n`, keeping the full total.
fn top_docs_from(hits: Vec<ScoreDoc>, top_n: usize) -> TopDocs {
    let total_hits = hits.len() as i64;
    let score_docs = hits.into_iter().take(top_n).collect();
    TopDocs {
        total_hits,
        score_docs,
    }
}

/// Whether `hit` ranks strictly after `after` in score order.
fn ranks_after(hit: &ScoreDoc, after: &ScoreDoc) -> bool {
    hit.score < after.score || (hit.score == after.score && hit.doc > after.doc)
}
