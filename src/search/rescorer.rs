//! Two-pass rescoring, Lucene's `org.apache.lucene.search.Rescorer` and
//! `QueryRescorer`.
//!
//! A first pass is cheap and recall-oriented: it returns the top `n` documents
//! with a coarse score. A rescorer then re-scores those hits — and only those
//! hits — with a more expensive model, combining the two scores. This port keeps
//! Lucene's shape: [`Rescorer`] is the contract, and [`QueryRescorer`] re-scores
//! with a second [`Query`], combining via a caller-supplied closure (Lucene
//! subclasses `QueryRescorer` and overrides `combine`).

use super::explanation::Explanation;
use super::index_searcher::IndexSearcher;
use super::query::Query;
use super::top_docs::TopDocs;
use crate::error::Result;

/// Re-ranks the hits of a first-pass query.
pub trait Rescorer {
    /// Re-ranks `first_pass`, returning at most `top_n` hits.
    ///
    /// The returned document carries the first pass's
    /// [`total_hits`](TopDocs::total_hits); only the scored hits are re-ordered
    /// and truncated. This mirrors Lucene's `rescore(searcher, topDocs, topN)`.
    fn rescore(
        &self,
        searcher: &IndexSearcher,
        first_pass: &TopDocs,
        top_n: usize,
    ) -> Result<TopDocs>;

    /// Explains the combined score of `doc` given its first-pass explanation.
    fn explain(
        &self,
        searcher: &IndexSearcher,
        first_pass: &Explanation,
        doc: i32,
    ) -> Result<Explanation>;
}

/// A [`Rescorer`] that re-scores hits with a second query.
///
/// Lucene's `QueryRescorer`. The second-pass score for a document is that
/// document's score under the rescore query, or a miss (`second_pass_matches`
/// `false`) when the query does not match it; `combine` then folds the two
/// first- and second-pass scores into the final score.
pub struct QueryRescorer {
    query: Box<dyn Query>,
    combine: Box<dyn Fn(f32, bool, f32) -> f32 + Send + Sync>,
}

impl QueryRescorer {
    /// Creates a rescorer using `combine(first_pass_score, second_pass_matches,
    /// second_pass_score)`, Lucene's abstract-constructor pattern.
    pub fn new(
        query: Box<dyn Query>,
        combine: impl Fn(f32, bool, f32) -> f32 + Send + Sync + 'static,
    ) -> Self {
        QueryRescorer {
            query,
            combine: Box::new(combine),
        }
    }

    /// Creates a rescorer that adds `weight * second_pass_score` to each hit the
    /// second query matches, Lucene's
    /// `QueryRescorer.rescore(searcher, topDocs, query, weight, topN)`.
    ///
    /// The addition is done in `f64` and narrowed once, exactly as Lucene's
    /// `score += weight * secondPassScore` promotes the `float` score to a
    /// `double`.
    pub fn with_weight(query: Box<dyn Query>, weight: f64) -> Self {
        QueryRescorer::new(query, move |first_pass, matches, second_pass| {
            if matches {
                (f64::from(first_pass) + weight * f64::from(second_pass)) as f32
            } else {
                first_pass
            }
        })
    }

    /// The rescore query.
    pub fn query(&self) -> &dyn Query {
        self.query.as_ref()
    }

    /// Scores every first-pass hit for the second query, keyed by document id.
    fn second_pass_scores(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        self.query.matches(searcher)
    }

    /// The combined score of one hit, given whether the second query matched it.
    fn combined(&self, first_pass: f32, second_pass: Option<f32>) -> f32 {
        match second_pass {
            Some(second_pass) => (self.combine)(first_pass, true, second_pass),
            None => (self.combine)(first_pass, false, 0.0),
        }
    }
}

impl std::fmt::Debug for QueryRescorer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("QueryRescorer")
            .field("query", &self.query.describe())
            .finish()
    }
}

impl Rescorer for QueryRescorer {
    fn rescore(
        &self,
        searcher: &IndexSearcher,
        first_pass: &TopDocs,
        top_n: usize,
    ) -> Result<TopDocs> {
        let second_pass = self.second_pass_scores(searcher)?;

        let mut rescored = first_pass.score_docs.clone();
        for hit in &mut rescored {
            let second = second_pass
                .binary_search_by_key(&hit.doc, |(doc, _)| *doc)
                .ok()
                .map(|index| second_pass[index].1);
            hit.score = self.combined(hit.score, second);
        }

        // Best score first, ties broken by ascending document id, then keep only
        // the requested number of hits.
        rescored.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.doc.cmp(&b.doc)));
        rescored.truncate(top_n);

        Ok(TopDocs {
            total_hits: first_pass.total_hits,
            score_docs: rescored,
        })
    }

    fn explain(
        &self,
        searcher: &IndexSearcher,
        first_pass: &Explanation,
        doc: i32,
    ) -> Result<Explanation> {
        let second_pass = self.query.explain(searcher, doc)?;
        let second_value = second_pass.is_match().then(|| second_pass.value());
        let score = self.combined(first_pass.value(), second_value);
        Ok(Explanation::with_details(
            score,
            "combined first and second pass score",
            vec![
                Explanation::with_details(
                    first_pass.value(),
                    "first pass score",
                    vec![first_pass.clone()],
                ),
                match second_value {
                    Some(value) => {
                        Explanation::with_details(value, "second pass score", vec![second_pass])
                    }
                    None => Explanation::new(0.0, "no second pass score"),
                },
            ],
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, Field};
    use crate::index::{IndexReader, IndexWriter, IndexWriterConfig};
    use crate::search::TermQuery;
    use crate::store::RamDirectory;

    /// Four documents that all match `body:x`; documents 1 and 3 also carry
    /// `title:high`.
    fn searcher() -> IndexSearcher {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        for doc in 0..4 {
            let mut document = Document::new();
            document.add(Field::text("body", "x"));
            if doc % 2 == 1 {
                document.add(Field::text("title", "high"));
            }
            writer.add_document(document).unwrap();
        }
        writer.commit().unwrap();
        writer.close().unwrap();
        IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
    }

    fn first_pass(searcher: &IndexSearcher) -> TopDocs {
        searcher.search(&TermQuery::new("body", "x"), 4).unwrap()
    }

    #[test]
    fn weight_promotes_hits_the_second_query_matches() {
        let searcher = searcher();
        let top = first_pass(&searcher);
        // The first pass ties on score, so it returns documents in id order.
        assert_eq!(top.doc_ids(), vec![0, 1, 2, 3]);

        let rescorer = QueryRescorer::with_weight(Box::new(TermQuery::new("title", "high")), 100.0);
        let rescored = rescorer.rescore(&searcher, &top, 4).unwrap();
        assert_eq!(rescored.doc_ids(), vec![1, 3, 0, 2]);
        assert_eq!(rescored.total_hits, top.total_hits);
        // The un-matched documents keep their first-pass score.
        assert_eq!(rescored.score_docs[2].score, top.score_docs[0].score);
        assert!(rescored.score_docs[0].score > rescored.score_docs[2].score);
    }

    #[test]
    fn rescore_truncates_to_the_requested_count() {
        let searcher = searcher();
        let top = first_pass(&searcher);
        let rescorer = QueryRescorer::with_weight(Box::new(TermQuery::new("title", "high")), 100.0);
        let rescored = rescorer.rescore(&searcher, &top, 2).unwrap();
        assert_eq!(rescored.doc_ids(), vec![1, 3]);
        // The total is the first pass's, not the truncated count.
        assert_eq!(rescored.total_hits, 4);

        // Requesting none of the hits yields no score docs but keeps the total.
        let none = rescorer.rescore(&searcher, &top, 0).unwrap();
        assert!(none.is_empty());
        assert_eq!(none.total_hits, 4);
    }

    #[test]
    fn a_custom_combine_replaces_the_default_arithmetic() {
        let searcher = searcher();
        let top = first_pass(&searcher);
        // Keep only the second-pass score, zeroing everything it does not match.
        let rescorer = QueryRescorer::new(
            Box::new(TermQuery::new("title", "high")),
            |first_pass, matches, second_pass| {
                if matches {
                    second_pass
                } else {
                    first_pass * 0.0
                }
            },
        );
        let rescored = rescorer.rescore(&searcher, &top, 4).unwrap();
        assert_eq!(rescored.doc_ids(), vec![1, 3, 0, 2]);
        // The matched documents carry only their second-pass score; the others
        // are zeroed out.
        let score = |doc: i32| {
            rescored
                .score_docs
                .iter()
                .find(|hit| hit.doc == doc)
                .unwrap()
                .score
        };
        assert!(score(1) > 0.0);
        assert_eq!(score(1), score(3));
        assert_eq!(score(0), 0.0);
        assert_eq!(score(2), 0.0);

        assert_eq!(
            rescorer.query().describe(),
            TermQuery::new("title", "high").describe()
        );
        assert!(format!("{rescorer:?}").contains("QueryRescorer"));
    }

    #[test]
    fn explain_folds_both_passes() {
        let searcher = searcher();
        let rescorer = QueryRescorer::with_weight(Box::new(TermQuery::new("title", "high")), 100.0);

        // Document 1 matches the rescore query: the second pass contributes.
        let first_pass = searcher.explain(&TermQuery::new("body", "x"), 1).unwrap();
        let explained = rescorer.explain(&searcher, &first_pass, 1).unwrap();
        assert_eq!(explained.details().len(), 2);
        assert_eq!(explained.details()[0].description(), "first pass score");
        assert_eq!(explained.details()[1].description(), "second pass score");
        assert!(explained.value() > first_pass.value());

        // Document 0 does not: the second pass is reported as a miss.
        let first_pass = searcher.explain(&TermQuery::new("body", "x"), 0).unwrap();
        let explained = rescorer.explain(&searcher, &first_pass, 0).unwrap();
        assert_eq!(explained.details()[1].description(), "no second pass score");
        assert!(!explained.details()[1].is_match());
        assert_eq!(explained.value(), first_pass.value());
    }
}
