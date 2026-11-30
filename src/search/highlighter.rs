//! Keyword highlighting, Lucene's `org.apache.lucene.search.highlight`.
//!
//! Given a query and a stored field's text, a [`Highlighter`] re-analyzes the
//! text and wraps every token whose term the query looks for. This is a
//! simplified `Highlighter`: it does not fragment long text or score fragments,
//! but it produces the same marked-up spans.

use std::collections::BTreeSet;

use crate::analysis::Analyzer;

use super::Query;

/// Wraps the terms a query matches in stored text with configurable tags.
pub struct Highlighter {
    analyzer: Box<dyn Analyzer>,
    pre_tag: String,
    post_tag: String,
}

impl std::fmt::Debug for Highlighter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Highlighter")
            .field("analyzer", &self.analyzer)
            .field("pre_tag", &self.pre_tag)
            .field("post_tag", &self.post_tag)
            .finish()
    }
}

impl Highlighter {
    /// Creates a highlighter that wraps matches in `<b>` and `</b>`.
    pub fn new(analyzer: Box<dyn Analyzer>) -> Self {
        Highlighter {
            analyzer,
            pre_tag: "<b>".to_string(),
            post_tag: "</b>".to_string(),
        }
    }

    /// Replaces the tags used to mark matches.
    pub fn with_tags(mut self, pre_tag: impl Into<String>, post_tag: impl Into<String>) -> Self {
        self.pre_tag = pre_tag.into();
        self.post_tag = post_tag.into();
        self
    }

    /// Highlights the terms of `query` within `text` from `field`.
    ///
    /// `text` should be the stored, original field value; it is analyzed with
    /// the same analyzer the index used so the tokens line up.
    pub fn highlight(&self, field: &str, text: &str, query: &dyn Query) -> String {
        let terms: BTreeSet<String> = query
            .extract_terms()
            .into_iter()
            .filter(|(term_field, _)| term_field == field)
            .map(|(_, term)| term)
            .collect();
        if terms.is_empty() {
            return text.to_string();
        }

        let tokens = self.analyzer.analyze(field, text);
        let mut result = String::with_capacity(text.len());
        let mut cursor = 0usize;
        for token in tokens {
            // Skip tokens that overlap a span already emitted.
            if token.start_offset < cursor {
                continue;
            }
            if !terms.contains(&token.term) {
                continue;
            }
            result.push_str(&text[cursor..token.start_offset]);
            result.push_str(&self.pre_tag);
            result.push_str(&text[token.start_offset..token.end_offset]);
            result.push_str(&self.post_tag);
            cursor = token.end_offset;
        }
        result.push_str(&text[cursor..]);
        result
    }
}

impl Clone for Highlighter {
    fn clone(&self) -> Self {
        Highlighter {
            analyzer: self.analyzer.clone(),
            pre_tag: self.pre_tag.clone(),
            post_tag: self.post_tag.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::analysis::StandardAnalyzer;
    use crate::search::{PhraseQuery, TermQuery};

    use super::*;

    #[test]
    fn highlights_matching_terms() {
        let highlighter = Highlighter::new(Box::new(StandardAnalyzer::new()));
        let query = TermQuery::new("body", "fox");
        let marked = highlighter.highlight("body", "The quick brown fox", &query);
        assert_eq!(marked, "The quick brown <b>fox</b>");
    }

    #[test]
    fn uses_configured_tags_and_analyzed_terms() {
        let highlighter = Highlighter::new(Box::new(StandardAnalyzer::new())).with_tags("[", "]");
        let query = TermQuery::new("body", "quick");
        let marked = highlighter.highlight("body", "The Quick  Fox", &query);
        assert_eq!(marked, "The [Quick]  Fox");
    }

    #[test]
    fn unmatched_and_empty_queries_return_plain_text() {
        let highlighter = Highlighter::new(Box::new(StandardAnalyzer::new()));
        let query = TermQuery::new("body", "zelda");
        assert_eq!(
            highlighter.highlight("body", "The quick fox", &query),
            "The quick fox"
        );

        let phrase = PhraseQuery::new("body", vec!["quick".to_string(), "fox".to_string()]);
        assert_eq!(
            highlighter.highlight("body", "The quick fox", &phrase),
            "The <b>quick</b> <b>fox</b>"
        );
    }
}
