//! Search results, Lucene's `TopDocs` and `ScoreDoc`.

/// One scored document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScoreDoc {
    /// The global document id.
    pub doc: i32,
    /// The relevance score.
    pub score: f32,
}

/// The documents that matched a query, best first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TopDocs {
    /// The total number of matching documents (before truncation).
    pub total_hits: i64,
    /// The top-scoring documents, at most the requested count.
    pub score_docs: Vec<ScoreDoc>,
}

impl TopDocs {
    /// The number of documents returned.
    pub fn len(&self) -> usize {
        self.score_docs.len()
    }

    /// Whether no documents were returned.
    pub fn is_empty(&self) -> bool {
        self.score_docs.is_empty()
    }

    /// The document ids of the returned hits, best first.
    pub fn doc_ids(&self) -> Vec<i32> {
        self.score_docs.iter().map(|hit| hit.doc).collect()
    }
}
