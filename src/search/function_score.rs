//! Score modification from field values, Lucene's `FunctionScoreQuery`.
//!
//! [`FunctionScoreQuery`] wraps another query and adjusts each match's score
//! using a numeric doc values field, the way Lucene's `FunctionScoreQuery`
//! combines a `DoubleValuesSource` with a wrapped query.

use crate::error::Result;

use super::{Explanation, IndexSearcher, Query};

/// How a per-document field value combines with the wrapped query's score.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreMode {
    /// The field value replaces the wrapped query's score.
    Replace,
    /// The wrapped query's score is multiplied by the field value.
    Multiply,
    /// The field value is added to the wrapped query's score.
    Sum,
    /// The smaller of the score and the field value.
    Min,
    /// The larger of the score and the field value.
    Max,
}

impl ScoreMode {
    /// Combines a query `score` with a document's field `value`.
    fn combine(self, score: f32, value: f32) -> f32 {
        match self {
            ScoreMode::Replace => value,
            ScoreMode::Multiply => score * value,
            ScoreMode::Sum => score + value,
            ScoreMode::Min => score.min(value),
            ScoreMode::Max => score.max(value),
        }
    }
}

/// Re-scores a wrapped query's matches using a numeric doc values field.
#[derive(Debug)]
pub struct FunctionScoreQuery {
    inner: Box<dyn Query>,
    field: String,
    mode: ScoreMode,
    missing: f32,
}

impl FunctionScoreQuery {
    /// Multiplies the score by `field`'s value, using `1.0` when it is absent.
    pub fn new(inner: Box<dyn Query>, field: impl Into<String>) -> Self {
        FunctionScoreQuery {
            inner,
            field: field.into(),
            mode: ScoreMode::Multiply,
            missing: 1.0,
        }
    }

    /// Sets how the field value combines with the score.
    pub fn with_mode(mut self, mode: ScoreMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the value used when a document has no value for the field.
    pub fn with_missing_value(mut self, missing: f32) -> Self {
        self.missing = missing;
        self
    }

    /// The field whose value drives the score.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The combination mode.
    pub fn mode(&self) -> ScoreMode {
        self.mode
    }

    /// The value used for documents without the field.
    pub fn missing_value(&self) -> f32 {
        self.missing
    }

    /// The wrapped query.
    pub fn inner(&self) -> &dyn Query {
        self.inner.as_ref()
    }
}

impl Query for FunctionScoreQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let reader = searcher.reader();
        Ok(self
            .inner
            .matches(searcher)?
            .into_iter()
            .map(|(doc, score)| {
                let value = reader
                    .numeric_doc_value(doc, &self.field)
                    .map(|value| value as f32)
                    .unwrap_or(self.missing);
                (doc, self.mode.combine(score, value))
            })
            .collect())
    }

    fn describe(&self) -> String {
        format!(
            "FunctionScore({}, {:?}, {})",
            self.inner.describe(),
            self.mode,
            self.field
        )
    }

    fn extract_terms(&self) -> Vec<(String, String)> {
        self.inner.extract_terms()
    }

    fn explain(&self, searcher: &IndexSearcher, doc: i32) -> Result<Explanation> {
        let inner = self.inner.explain(searcher, doc)?;
        if !inner.is_match() {
            return Ok(Explanation::with_details(
                0.0,
                "no match on wrapped query",
                vec![inner],
            ));
        }
        let value = searcher
            .reader()
            .numeric_doc_value(doc, &self.field)
            .map(|value| value as f32)
            .unwrap_or(self.missing);
        let score = self.mode.combine(inner.value(), value);
        Ok(Explanation::with_details(
            score,
            format!(
                "{:?}(score={}, {}={})",
                self.mode,
                inner.value(),
                self.field,
                value
            ),
            vec![inner],
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::document::{Document, Field};
    use crate::index::{IndexReader, IndexWriter, IndexWriterConfig};
    use crate::store::RamDirectory;

    use super::*;
    use crate::search::{IndexSearcher, TermQuery};

    fn searcher() -> IndexSearcher {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        for (body, boost) in [("fox", 2), ("fox", 5), ("dog", 9)] {
            let mut document = Document::new();
            document.add(Field::text("body", body));
            document.add(Field::numeric("boost", boost));
            writer.add_document(document).unwrap();
        }
        writer.commit().unwrap();
        writer.close().unwrap();
        IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
    }

    #[test]
    fn multiplies_score_by_field_value() {
        let searcher = searcher();
        let base = searcher.search(&TermQuery::new("body", "fox"), 10).unwrap();
        let boosted = FunctionScoreQuery::new(Box::new(TermQuery::new("body", "fox")), "boost");
        let top = searcher.search(&boosted, 10).unwrap();
        assert_eq!(top.total_hits, 2);
        // Doc 1 has boost 5, Doc 0 boost 2, so Doc 1 now leads.
        assert_eq!(top.doc_ids(), vec![1, 0]);
        assert!(top.score_docs[0].score > base.score_docs[0].score);
    }

    #[test]
    fn modes_change_the_combination() {
        let searcher = searcher();
        let inner = || Box::new(TermQuery::new("body", "fox")) as Box<dyn Query>;

        let replaced = FunctionScoreQuery::new(inner(), "boost").with_mode(ScoreMode::Replace);
        let top = searcher.search(&replaced, 10).unwrap();
        assert!(
            top.score_docs
                .iter()
                .all(|hit| hit.score == 2.0 || hit.score == 5.0)
        );

        let summed = FunctionScoreQuery::new(inner(), "boost").with_mode(ScoreMode::Sum);
        let top = searcher.search(&summed, 10).unwrap();
        assert_eq!(top.total_hits, 2);

        // A missing value falls back to the configured default.
        let missing = FunctionScoreQuery::new(inner(), "absent").with_missing_value(0.5);
        let top = searcher.search(&missing, 10).unwrap();
        assert!(top.score_docs[0].score > 0.0);
        assert_eq!(top.total_hits, 2);
    }
}
