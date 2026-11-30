//! "More like this" query construction, Lucene's `queries.mlt.MoreLikeThis`.
//!
//! Given a document already in the index, [`MoreLikeThis`] inspects its terms,
//! keeps the most informative ones by tf-idf, and builds a [BooleanQuery] of
//! optional (`Should`) term clauses. The result is a query biased toward
//! documents with similar vocabulary.

use std::collections::BTreeMap;

use crate::analysis::Analyzer;
use crate::error::Result;

use super::{BooleanQuery, IndexSearcher, Occur, Query, TermQuery};

/// Builds a related-documents query from a document's terms.
#[derive(Clone, Debug)]
pub struct MoreLikeThis {
    fields: Vec<String>,
    max_query_terms: usize,
    min_term_freq: i32,
    min_doc_freq: i32,
    boost: bool,
}

impl MoreLikeThis {
    /// Creates a builder over `fields`, using Lucene's default thresholds.
    pub fn new<I, S>(fields: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        MoreLikeThis {
            fields: fields.into_iter().map(Into::into).collect(),
            max_query_terms: 25,
            min_term_freq: 2,
            min_doc_freq: 5,
            boost: false,
        }
    }

    /// Caps the number of terms in the generated query.
    pub fn with_max_query_terms(mut self, max_query_terms: usize) -> Self {
        self.max_query_terms = max_query_terms;
        self
    }

    /// Ignores terms occurring fewer than `min_term_freq` times in the doc.
    pub fn with_min_term_freq(mut self, min_term_freq: i32) -> Self {
        self.min_term_freq = min_term_freq;
        self
    }

    /// Ignores terms appearing in fewer than `min_doc_freq` documents.
    pub fn with_min_doc_freq(mut self, min_doc_freq: i32) -> Self {
        self.min_doc_freq = min_doc_freq;
        self
    }

    /// Boosts each clause by its tf-idf score when enabled.
    pub fn with_boost(mut self, boost: bool) -> Self {
        self.boost = boost;
        self
    }

    /// Builds a query of terms from `doc_id`, or `None` if none qualify.
    pub fn like(&self, searcher: &IndexSearcher, doc_id: i32) -> Result<Option<Box<dyn Query>>> {
        let reader = searcher.reader();
        let doc_count = i64::from(reader.max_doc());

        let mut scored: BTreeMap<(String, String), f32> = BTreeMap::new();
        for field in &self.fields {
            for term in reader.terms(field) {
                let doc_freq = reader.doc_freq(field, &term);
                if doc_freq < self.min_doc_freq {
                    continue;
                }
                let Some(freq) = reader
                    .postings_detailed(field, &term)?
                    .into_iter()
                    .find(|(doc, _, _)| *doc == doc_id)
                    .map(|(_, freq, _)| freq)
                else {
                    continue;
                };
                if freq < self.min_term_freq {
                    continue;
                }
                let idf = searcher.similarity().idf(i64::from(doc_freq), doc_count);
                scored.insert((field.clone(), term), freq as f32 * idf);
            }
        }
        Ok(self.build(scored))
    }

    /// Builds a query of terms from free `text`, analyzed per field.
    pub fn like_text(
        &self,
        searcher: &IndexSearcher,
        analyzer: &dyn Analyzer,
        text: &str,
    ) -> Result<Option<Box<dyn Query>>> {
        let reader = searcher.reader();
        let doc_count = i64::from(reader.max_doc());

        let mut scored: BTreeMap<(String, String), f32> = BTreeMap::new();
        for field in &self.fields {
            let mut frequencies: BTreeMap<String, i32> = BTreeMap::new();
            for term in analyzer.terms(field, text) {
                *frequencies.entry(term).or_insert(0) += 1;
            }
            for (term, freq) in frequencies {
                if freq < self.min_term_freq {
                    continue;
                }
                let doc_freq = reader.doc_freq(field, &term);
                if doc_freq < self.min_doc_freq {
                    continue;
                }
                let idf = searcher.similarity().idf(i64::from(doc_freq), doc_count);
                scored.insert((field.clone(), term), freq as f32 * idf);
            }
        }
        Ok(self.build(scored))
    }

    /// Ranks the scored terms and turns the best into a boolean query.
    fn build(&self, scored: BTreeMap<(String, String), f32>) -> Option<Box<dyn Query>> {
        let mut ranked: Vec<((String, String), f32)> = scored.into_iter().collect();
        // Highest score first; ties resolved by (field, term) for determinism.
        ranked.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        ranked.truncate(self.max_query_terms);
        if ranked.is_empty() {
            return None;
        }

        let mut query = BooleanQuery::new();
        for ((field, term), score) in ranked {
            let clause: Box<dyn Query> = Box::new(TermQuery::new(field, term));
            let clause = if self.boost {
                Box::new(super::BoostQuery::new(clause, score)) as Box<dyn Query>
            } else {
                clause
            };
            query.add(Occur::Should, clause);
        }
        Some(Box::new(query))
    }
}

#[cfg(test)]
mod tests {
    use crate::analysis::StandardAnalyzer;
    use crate::document::{Document, Field};
    use crate::index::{IndexReader, IndexWriter, IndexWriterConfig};
    use crate::search::IndexSearcher;
    use crate::store::RamDirectory;

    use super::*;

    fn build_searcher() -> IndexSearcher {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        let bodies = [
            "the quick brown fox jumps over the lazy dog",
            "a quick brown dog outpaces a quick fox",
            "lorem ipsum dolor sit amet consectetur adipiscing elit",
            "the lazy dog sleeps all day in the warm sun",
        ];
        for body in bodies {
            let mut document = Document::new();
            document.add(Field::text("body", body));
            writer.add_document(document).unwrap();
        }
        writer.commit().unwrap();
        writer.close().unwrap();
        IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
    }

    #[test]
    fn like_finds_documents_sharing_vocabulary() {
        let searcher = build_searcher();
        let mlt = MoreLikeThis::new(["body"])
            .with_min_term_freq(1)
            .with_min_doc_freq(1)
            .with_max_query_terms(10);

        // Doc 0 is about a quick fox/dog; doc 3 is about a lazy dog.
        let query = mlt.like(&searcher, 0).unwrap().expect("a query");
        let mut docs = searcher.search(query.as_ref(), 10).unwrap().doc_ids();
        docs.sort_unstable();
        assert!(docs.contains(&1));
        // The unrelated lorem-ipsum doc should not appear.
        assert!(!docs.contains(&2));
    }

    #[test]
    fn like_text_builds_a_query_from_free_text() {
        let searcher = build_searcher();
        let mlt = MoreLikeThis::new(["body"])
            .with_min_term_freq(1)
            .with_min_doc_freq(1);
        let analyzer = StandardAnalyzer::new();
        let query = mlt
            .like_text(&searcher, &analyzer, "quick brown fox")
            .unwrap()
            .expect("a query");
        let mut docs = searcher.search(query.as_ref(), 10).unwrap().doc_ids();
        docs.sort_unstable();
        assert!(docs.contains(&0));
        assert!(docs.contains(&1));
        assert!(!docs.contains(&2));
    }

    #[test]
    fn no_qualifying_terms_yields_none() {
        let searcher = build_searcher();
        let mlt = MoreLikeThis::new(["body"]).with_min_doc_freq(1000);
        assert!(mlt.like(&searcher, 0).unwrap().is_none());
    }
}
