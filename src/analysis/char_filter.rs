//! Character filters, Lucene's `org.apache.lucene.analysis.charfilter`.
//!
//! A [`CharFilter`] rewrites the raw field text before tokenization: stripping
//! markup, normalizing punctuation, expanding abbreviations. Because the text
//! is rewritten, the token offsets an analyzer reports for a char-filtered field
//! refer to the filtered text, not the original stored value.

use std::fmt;

use crate::error::Result;
use crate::util::Regex;

use super::tokenizer::Token;

/// Rewrites raw text before it reaches a tokenizer.
pub trait CharFilter: fmt::Debug + Send + Sync {
    /// Returns the rewritten form of `text`.
    fn filter(&self, text: &str) -> String;

    /// Duplicates this filter.
    fn clone_box(&self) -> Box<dyn CharFilter>;
}

impl Clone for Box<dyn CharFilter> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Strips `<...>` markup from the text.
///
/// Lucene's `HTMLStripCharFilter`; this port removes tags and a handful of
/// common entities, but does not fully parse HTML.
#[derive(Clone, Copy, Debug, Default)]
pub struct HTMLStripCharFilter;

impl HTMLStripCharFilter {
    /// Creates an HTML-stripping filter.
    pub const fn new() -> Self {
        HTMLStripCharFilter
    }
}

impl CharFilter for HTMLStripCharFilter {
    fn filter(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut in_tag = false;
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '<' => in_tag = true,
                '>' if in_tag => in_tag = false,
                _ if in_tag => {}
                '&' => {
                    let mut entity = String::new();
                    while let Some(&next) = chars.peek() {
                        if next == ';' {
                            chars.next();
                            break;
                        }
                        if entity.len() > 8 || next.is_whitespace() {
                            break;
                        }
                        entity.push(next);
                        chars.next();
                    }
                    match decode_entity(&entity) {
                        Some(replacement) => out.push_str(replacement),
                        None => {
                            out.push('&');
                            out.push_str(&entity);
                            if !entity.is_empty() {
                                out.push(';');
                            }
                        }
                    }
                }
                _ => out.push(ch),
            }
        }
        out
    }

    fn clone_box(&self) -> Box<dyn CharFilter> {
        Box::new(*self)
    }
}

/// Decodes a small set of HTML entities, or returns `None` if unknown.
fn decode_entity(entity: &str) -> Option<&str> {
    Some(match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        _ => return None,
    })
}

/// Replaces literal character sequences, longest match first.
///
/// Lucene's `MappingCharFilter`. Each key is matched greedily at the current
/// position; text with no matching key passes through unchanged.
#[derive(Clone, Debug, Default)]
pub struct MappingCharFilter {
    mappings: Vec<(String, String)>,
}

impl MappingCharFilter {
    /// Creates a filter applying `mappings` (from -> to).
    pub fn new<I, K, V>(mappings: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        MappingCharFilter::default().with_mappings(mappings)
    }

    /// Adds mappings, returning the filter for chaining.
    pub fn with_mappings<I, K, V>(mut self, mappings: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        self.mappings.extend(
            mappings
                .into_iter()
                .map(|(from, to)| (from.into(), to.into())),
        );
        self.sorted();
        self
    }

    /// Sorts mappings so the longest keys are tried first.
    fn sorted(&mut self) {
        self.mappings
            .sort_by_key(|left| std::cmp::Reverse(left.0.len()));
    }
}

impl CharFilter for MappingCharFilter {
    fn filter(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < text.len() {
            let rest = &text[i..];
            if let Some((from, to)) = self
                .mappings
                .iter()
                .find(|(from, _)| rest.starts_with(from.as_str()))
            {
                out.push_str(to);
                i += from.len();
            } else {
                let ch = rest.chars().next().expect("non-empty remainder");
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        out
    }

    fn clone_box(&self) -> Box<dyn CharFilter> {
        Box::new(self.clone())
    }
}

/// Rewrites text by replacing every match of a regular expression.
///
/// Lucene's `PatternReplaceCharFilter`; the replacement text is literal.
#[derive(Clone, Debug)]
pub struct PatternReplaceCharFilter {
    regex: Regex,
    replacement: String,
}

impl PatternReplaceCharFilter {
    /// Compiles `pattern` and replaces its matches with `replacement`.
    pub fn new(pattern: impl Into<String>, replacement: impl Into<String>) -> Result<Self> {
        let regex = Regex::new(&pattern.into())?;
        Ok(PatternReplaceCharFilter {
            regex,
            replacement: replacement.into(),
        })
    }
}

impl CharFilter for PatternReplaceCharFilter {
    fn filter(&self, text: &str) -> String {
        self.regex.replace_all(text, &self.replacement)
    }

    fn clone_box(&self) -> Box<dyn CharFilter> {
        Box::new(self.clone())
    }
}

/// Runs a chain of [`CharFilter`]s before another analyzer.
#[derive(Debug)]
pub struct CharFilteringAnalyzer {
    inner: Box<dyn super::Analyzer>,
    filters: Vec<Box<dyn CharFilter>>,
}

impl CharFilteringAnalyzer {
    /// Wraps `inner` with a chain of character filters.
    pub fn new(inner: Box<dyn super::Analyzer>, filters: Vec<Box<dyn CharFilter>>) -> Self {
        CharFilteringAnalyzer { inner, filters }
    }
}

impl super::Analyzer for CharFilteringAnalyzer {
    fn analyze(&self, field: &str, text: &str) -> Vec<Token> {
        let mut text = text.to_string();
        for filter in &self.filters {
            text = filter.filter(&text);
        }
        self.inner.analyze(field, &text)
    }

    fn clone_box(&self) -> Box<dyn super::Analyzer> {
        Box::new(CharFilteringAnalyzer {
            inner: self.inner.clone(),
            filters: self.filters.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::analysis::{Analyzer, StandardAnalyzer};

    use super::*;

    #[test]
    fn html_strip_removes_tags_and_entities() {
        let filter = HTMLStripCharFilter::new();
        assert_eq!(filter.filter("<b>bold</b> text"), "bold text");
        assert_eq!(filter.filter("a &amp; b"), "a & b");
        assert_eq!(filter.filter("no markup"), "no markup");
        assert_eq!(filter.filter("<p>unclosed"), "unclosed");
    }

    #[test]
    fn mapping_prefers_the_longest_match() {
        let filter = MappingCharFilter::new([("ph", "f"), ("phd", "doctor")]);
        assert_eq!(filter.filter("phd and phone"), "doctor and fone");
    }

    #[test]
    fn pattern_replace_rewrites_matches() {
        let filter = PatternReplaceCharFilter::new("[0-9]+", "#").unwrap();
        assert_eq!(filter.filter("order 12 item 345"), "order # item #");
        assert!(PatternReplaceCharFilter::new("[", "x").is_err());
    }

    #[test]
    fn analyzer_applies_char_filters_then_tokenizes() {
        let analyzer = CharFilteringAnalyzer::new(
            Box::new(StandardAnalyzer::new()),
            vec![Box::new(HTMLStripCharFilter::new())],
        );
        assert_eq!(
            analyzer.terms("body", "<h1>The Quick</h1> Fox!"),
            ["the", "quick", "fox"]
        );
    }
}
