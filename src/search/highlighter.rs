//! Keyword highlighting, Lucene's `org.apache.lucene.search.highlight`.
//!
//! Given a query and a stored field's text, a [`Highlighter`] re-analyzes the
//! text and wraps every token whose term the query looks for. As in Lucene's
//! classic highlighter the pipeline is pluggable: an [`Encoder`] escapes the
//! text before markup, a [`Formatter`] wraps the matched terms, and a
//! [`Fragmenter`] splits a long field into snippets.
//!
//! [`Highlighter::highlight`] marks up the whole text;
//! [`Highlighter::get_best_fragments`] returns the most relevant snippets of a
//! long field, scoring each fragment by how many matched tokens it holds.

use std::collections::BTreeSet;
use std::fmt;

use crate::analysis::Analyzer;

use super::Query;

/// Escapes text before it is marked up, Lucene's `Encoder`.
pub trait Encoder: fmt::Debug + Send + Sync {
    /// Encodes `original_text`, for example escaping HTML metacharacters.
    fn encode_text(&self, original_text: &str) -> String;

    /// Duplicates this encoder.
    fn clone_box(&self) -> Box<dyn Encoder>;
}

impl Clone for Box<dyn Encoder> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Returns text unchanged, Lucene's `DefaultEncoder`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultEncoder;

impl DefaultEncoder {
    /// Creates a pass-through encoder.
    pub const fn new() -> Self {
        DefaultEncoder
    }
}

impl Encoder for DefaultEncoder {
    fn encode_text(&self, original_text: &str) -> String {
        original_text.to_string()
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(*self)
    }
}

/// Escapes HTML metacharacters, Lucene's `SimpleHTMLEncoder`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SimpleHTMLEncoder;

impl SimpleHTMLEncoder {
    /// Creates an HTML-escaping encoder.
    pub const fn new() -> Self {
        SimpleHTMLEncoder
    }
}

impl Encoder for SimpleHTMLEncoder {
    fn encode_text(&self, original_text: &str) -> String {
        html_encode(original_text)
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(*self)
    }
}

/// Escapes `"`, `&`, `<`, `>`, `'` and `/` as HTML entities.
pub fn html_encode(plain_text: &str) -> String {
    let mut result = String::with_capacity(plain_text.len());
    for ch in plain_text.chars() {
        match ch {
            '"' => result.push_str("&quot;"),
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '\'' => result.push_str("&#x27;"),
            '/' => result.push_str("&#x2F;"),
            _ => result.push(ch),
        }
    }
    result
}

/// Wraps matched terms in tags, Lucene's `Formatter`.
pub trait Formatter: fmt::Debug + Send + Sync {
    /// Returns `original_text` wrapped in tags.
    ///
    /// `total_score` is the summed score of the tokens sharing this span; a
    /// score of zero or less means the span did not match and is returned
    /// unchanged.
    fn highlight_term(&self, original_text: &str, total_score: f32) -> String;

    /// Duplicates this formatter.
    fn clone_box(&self) -> Box<dyn Formatter>;
}

impl Clone for Box<dyn Formatter> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Wraps matches in configurable tags, Lucene's `SimpleHTMLFormatter`.
#[derive(Clone, Debug)]
pub struct SimpleHTMLFormatter {
    pre_tag: String,
    post_tag: String,
}

impl Default for SimpleHTMLFormatter {
    /// The Lucene default tags, `<B>` and `</B>`.
    fn default() -> Self {
        SimpleHTMLFormatter {
            pre_tag: "<B>".to_string(),
            post_tag: "</B>".to_string(),
        }
    }
}

impl SimpleHTMLFormatter {
    /// Creates a formatter with the Lucene default tags.
    pub fn new() -> Self {
        SimpleHTMLFormatter::default()
    }

    /// Creates a formatter with explicit tags.
    pub fn with_tags(pre_tag: impl Into<String>, post_tag: impl Into<String>) -> Self {
        SimpleHTMLFormatter {
            pre_tag: pre_tag.into(),
            post_tag: post_tag.into(),
        }
    }

    /// The opening tag.
    pub fn pre_tag(&self) -> &str {
        &self.pre_tag
    }

    /// The closing tag.
    pub fn post_tag(&self) -> &str {
        &self.post_tag
    }
}

impl Formatter for SimpleHTMLFormatter {
    fn highlight_term(&self, original_text: &str, total_score: f32) -> String {
        if total_score <= 0.0 {
            return original_text.to_string();
        }
        format!("{}{}{}", self.pre_tag, original_text, self.post_tag)
    }

    fn clone_box(&self) -> Box<dyn Formatter> {
        Box::new(self.clone())
    }
}

/// Splits a long field into fragments, Lucene's `Fragmenter`.
pub trait Fragmenter: fmt::Debug + Send + Sync {
    /// Called once before the text is analyzed.
    fn start(&mut self, original_text: &str);

    /// Whether the token ending at `end_offset` begins a new fragment.
    fn is_new_fragment(&mut self, end_offset: usize) -> bool;

    /// Duplicates this fragmenter.
    fn clone_box(&self) -> Box<dyn Fragmenter>;
}

impl Clone for Box<dyn Fragmenter> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Splits text into fixed-size fragments, Lucene's `SimpleFragmenter`.
///
/// A new fragment begins at the first token that ends at or past the next
/// multiple of the fragment size, measured in characters.
#[derive(Clone, Debug)]
pub struct SimpleFragmenter {
    fragment_size: usize,
    current_num_frags: usize,
}

impl Default for SimpleFragmenter {
    /// Lucene's default fragment size of `100`.
    fn default() -> Self {
        SimpleFragmenter {
            fragment_size: 100,
            current_num_frags: 1,
        }
    }
}

impl SimpleFragmenter {
    /// Creates a fragmenter with the default size.
    pub fn new() -> Self {
        SimpleFragmenter::default()
    }

    /// Creates a fragmenter with an explicit size.
    ///
    /// # Panics
    ///
    /// Panics if `fragment_size` is zero.
    pub fn with_size(fragment_size: usize) -> Self {
        assert!(fragment_size > 0, "fragment size must be positive");
        SimpleFragmenter {
            fragment_size,
            current_num_frags: 1,
        }
    }

    /// The fragment size.
    pub fn fragment_size(&self) -> usize {
        self.fragment_size
    }
}

impl Fragmenter for SimpleFragmenter {
    fn start(&mut self, _original_text: &str) {
        self.current_num_frags = 1;
    }

    fn is_new_fragment(&mut self, end_offset: usize) -> bool {
        let is_new = end_offset >= self.fragment_size * self.current_num_frags;
        if is_new {
            self.current_num_frags += 1;
        }
        is_new
    }

    fn clone_box(&self) -> Box<dyn Fragmenter> {
        Box::new(self.clone())
    }
}

/// Never splits text, Lucene's `NullFragmenter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullFragmenter;

impl NullFragmenter {
    /// Creates a fragmenter that keeps the whole text as one fragment.
    pub const fn new() -> Self {
        NullFragmenter
    }
}

impl Fragmenter for NullFragmenter {
    fn start(&mut self, _original_text: &str) {}

    fn is_new_fragment(&mut self, _end_offset: usize) -> bool {
        false
    }

    fn clone_box(&self) -> Box<dyn Fragmenter> {
        Box::new(*self)
    }
}

/// A scored span of marked-up text, Lucene's `TextFragment`.
#[derive(Clone, Debug)]
pub struct TextFragment {
    marked_up_text: String,
    text_start_pos: usize,
    text_end_pos: usize,
    score: f32,
    frag_num: usize,
}

impl TextFragment {
    /// Creates a fragment spanning `[text_start_pos, text_end_pos)` of
    /// `marked_up_text`.
    pub fn new(
        marked_up_text: impl Into<String>,
        text_start_pos: usize,
        text_end_pos: usize,
        frag_num: usize,
    ) -> Self {
        TextFragment {
            marked_up_text: marked_up_text.into(),
            text_start_pos,
            text_end_pos,
            score: 0.0,
            frag_num,
        }
    }

    /// The fragment's relevance score.
    pub fn score(&self) -> f32 {
        self.score
    }

    /// The fragment's ordinal within the text.
    pub fn frag_num(&self) -> usize {
        self.frag_num
    }

    /// Where the fragment starts, in the marked-up text.
    pub fn text_start_pos(&self) -> usize {
        self.text_start_pos
    }

    /// Where the fragment ends, in the marked-up text.
    pub fn text_end_pos(&self) -> usize {
        self.text_end_pos
    }

    /// Extends this fragment to cover `other`, keeping the higher score.
    pub fn merge(&mut self, other: &TextFragment) {
        self.text_end_pos = other.text_end_pos;
        self.score = self.score.max(other.score);
    }

    /// Whether `other` begins exactly where this fragment ends.
    pub fn follows(&self, other: &TextFragment) -> bool {
        self.text_start_pos == other.text_end_pos
    }

    /// The fragment's marked-up text.
    pub fn text(&self) -> &str {
        &self.marked_up_text[self.text_start_pos..self.text_end_pos]
    }
}

impl fmt::Display for TextFragment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.text())
    }
}

/// The default analysis cap, Lucene's `DEFAULT_MAX_CHARS_TO_ANALYZE`.
pub const DEFAULT_MAX_CHARS_TO_ANALYZE: usize = 100 * 1024;

/// Wraps the terms a query matches in stored text with configurable tags.
pub struct Highlighter {
    analyzer: Box<dyn Analyzer>,
    encoder: Box<dyn Encoder>,
    formatter: Box<dyn Formatter>,
    fragmenter: Box<dyn Fragmenter>,
    max_chars_to_analyze: usize,
}

impl fmt::Debug for Highlighter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Highlighter")
            .field("analyzer", &self.analyzer)
            .field("encoder", &self.encoder)
            .field("formatter", &self.formatter)
            .field("fragmenter", &self.fragmenter)
            .field("max_chars_to_analyze", &self.max_chars_to_analyze)
            .finish()
    }
}

impl Highlighter {
    /// Creates a highlighter that wraps matches in `<b>` and `</b>`.
    ///
    /// The encoder is [`DefaultEncoder`] (no escaping) and the fragmenter is
    /// [`NullFragmenter`], so the whole text is one fragment, as in Lucene's
    /// default `Highlighter`.
    pub fn new(analyzer: Box<dyn Analyzer>) -> Self {
        Highlighter {
            analyzer,
            encoder: Box::new(DefaultEncoder),
            formatter: Box::new(SimpleHTMLFormatter::with_tags("<b>", "</b>")),
            fragmenter: Box::new(NullFragmenter),
            max_chars_to_analyze: DEFAULT_MAX_CHARS_TO_ANALYZE,
        }
    }

    /// Replaces the tags used to mark matches.
    pub fn with_tags(self, pre_tag: impl Into<String>, post_tag: impl Into<String>) -> Self {
        self.with_formatter(SimpleHTMLFormatter::with_tags(pre_tag, post_tag))
    }

    /// Replaces the encoder that escapes text before markup.
    pub fn with_encoder(mut self, encoder: impl Encoder + 'static) -> Self {
        self.encoder = Box::new(encoder);
        self
    }

    /// Replaces the formatter that wraps matched terms.
    pub fn with_formatter(mut self, formatter: impl Formatter + 'static) -> Self {
        self.formatter = Box::new(formatter);
        self
    }

    /// Replaces the fragmenter that splits a long field.
    pub fn with_fragmenter(mut self, fragmenter: impl Fragmenter + 'static) -> Self {
        self.fragmenter = Box::new(fragmenter);
        self
    }

    /// Caps how many characters are analyzed, Lucene's
    /// `DEFAULT_MAX_CHARS_TO_ANALYZE` (100 KiB) by default.
    pub fn with_max_chars_to_analyze(mut self, max_chars: usize) -> Self {
        self.max_chars_to_analyze = max_chars;
        self
    }

    /// The analyzer used to line up tokens with the text.
    pub fn analyzer(&self) -> &dyn Analyzer {
        self.analyzer.as_ref()
    }

    /// Highlights the terms of `query` within `text` from `field`.
    ///
    /// `text` should be the stored, original field value; it is analyzed with
    /// the same analyzer the index used so the tokens line up. The encoder
    /// escapes the whole text and the formatter wraps each matched span.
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
            result.push_str(&self.encoder.encode_text(&text[cursor..token.start_offset]));
            result.push_str(
                &self.formatter.highlight_term(
                    &self
                        .encoder
                        .encode_text(&text[token.start_offset..token.end_offset]),
                    1.0,
                ),
            );
            cursor = token.end_offset;
        }
        result.push_str(&self.encoder.encode_text(&text[cursor..]));
        result
    }

    /// The single most relevant fragment of `text` for `query`, if any.
    pub fn get_best_fragment(&self, field: &str, text: &str, query: &dyn Query) -> Option<String> {
        self.get_best_fragments(field, text, query, 1)
            .into_iter()
            .next()
    }

    /// The `max_num_fragments` most relevant fragments of `text` for `query`.
    ///
    /// Only fragments containing a matched term are returned, best first.
    pub fn get_best_fragments(
        &self,
        field: &str,
        text: &str,
        query: &dyn Query,
        max_num_fragments: usize,
    ) -> Vec<String> {
        self.best_text_fragments(field, text, query, true, max_num_fragments)
            .into_iter()
            .map(|fragment| fragment.text().to_string())
            .collect()
    }

    /// The best fragments as [`TextFragment`]s, merging contiguous ones.
    pub fn get_best_text_fragments(
        &self,
        field: &str,
        text: &str,
        query: &dyn Query,
        max_num_fragments: usize,
    ) -> Vec<TextFragment> {
        self.best_text_fragments(field, text, query, true, max_num_fragments)
    }

    /// Marks up `text` and returns its best fragments, best first.
    fn best_text_fragments(
        &self,
        field: &str,
        text: &str,
        query: &dyn Query,
        merge_contiguous: bool,
        max_num_fragments: usize,
    ) -> Vec<TextFragment> {
        let terms: BTreeSet<String> = query
            .extract_terms()
            .into_iter()
            .filter(|(term_field, _)| term_field == field)
            .map(|(_, term)| term)
            .collect();
        if terms.is_empty() || max_num_fragments == 0 {
            return Vec::new();
        }

        let tokens = self.analyzer.analyze(field, text);
        let mut fragmenter = self.fragmenter.clone_box();
        fragmenter.start(text);

        let mut marked_up = String::with_capacity(text.len());
        // (start, end, score, fragment number) spans of the marked-up text.
        let mut spans: Vec<(usize, usize, f32, usize)> = Vec::new();
        let mut fragment_start = 0usize;
        let mut fragment_score = 0.0f32;
        let mut fragment_num = 0usize;
        let mut last_end = 0usize;
        // Tokens sharing a span (for example synonyms) form one group.
        let mut group: Option<(usize, usize, f32)> = None;

        for token in &tokens {
            if token.start_offset >= self.max_chars_to_analyze {
                break;
            }
            if let Some((start, end, score)) = group
                && (token.start_offset != start || token.end_offset != end)
            {
                self.append_marked(&mut marked_up, text, last_end, start, end, score);
                last_end = last_end.max(end);
                if fragmenter.is_new_fragment(token.end_offset) {
                    spans.push((
                        fragment_start,
                        marked_up.len(),
                        fragment_score,
                        fragment_num,
                    ));
                    fragment_num += 1;
                    fragment_start = marked_up.len();
                    fragment_score = 0.0;
                }
                group = None;
            }
            let token_score = if terms.contains(&token.term) {
                1.0
            } else {
                0.0
            };
            fragment_score += token_score;
            group = Some(match group {
                Some((start, end, score)) => (start, end, score + token_score),
                None => (token.start_offset, token.end_offset, token_score),
            });
        }

        if let Some((start, end, score)) = group {
            self.append_marked(&mut marked_up, text, last_end, start, end, score);
            last_end = last_end.max(end);
        }
        if last_end < text.len() && text.len() <= self.max_chars_to_analyze {
            marked_up.push_str(&self.encoder.encode_text(&text[last_end..]));
        }
        spans.push((
            fragment_start,
            marked_up.len(),
            fragment_score,
            fragment_num,
        ));

        let mut fragments: Vec<TextFragment> = spans
            .into_iter()
            .filter(|(_, _, score, _)| *score > 0.0)
            .map(|(start, end, score, frag_num)| TextFragment {
                marked_up_text: marked_up.clone(),
                text_start_pos: start,
                text_end_pos: end,
                score,
                frag_num,
            })
            .collect();

        if merge_contiguous {
            // Merge a fragment into the one it follows, in text order.
            fragments.sort_by_key(|fragment| fragment.frag_num);
            let mut merged: Vec<TextFragment> = Vec::new();
            for fragment in fragments {
                match merged.last_mut() {
                    Some(last) if fragment.follows(last) => last.merge(&fragment),
                    _ => merged.push(fragment),
                }
            }
            fragments = merged;
        }

        fragments.sort_by(|left, right| {
            right
                .score
                .total_cmp(&left.score)
                .then(left.frag_num.cmp(&right.frag_num))
        });
        fragments.truncate(max_num_fragments);
        fragments
    }

    /// Appends the text between `last_end` and the matched span, marking the
    /// span with the formatter.
    fn append_marked(
        &self,
        marked_up: &mut String,
        text: &str,
        last_end: usize,
        start: usize,
        end: usize,
        score: f32,
    ) {
        if start > last_end {
            marked_up.push_str(&self.encoder.encode_text(&text[last_end..start]));
        }
        let token_text = &text[start..end];
        marked_up.push_str(
            &self
                .formatter
                .highlight_term(&self.encoder.encode_text(token_text), score),
        );
    }
}

impl Clone for Highlighter {
    fn clone(&self) -> Self {
        Highlighter {
            analyzer: self.analyzer.clone(),
            encoder: self.encoder.clone_box(),
            formatter: self.formatter.clone_box(),
            fragmenter: self.fragmenter.clone_box(),
            max_chars_to_analyze: self.max_chars_to_analyze,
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

    #[test]
    fn html_encoder_escapes_metacharacters() {
        assert_eq!(
            html_encode(r#"<a href="b">c & d'e/f</a>"#),
            "&lt;a href=&quot;b&quot;&gt;c &amp; d&#x27;e&#x2F;f&lt;&#x2F;a&gt;"
        );
        assert_eq!(html_encode(""), "");
        // The pass-through encoder leaves the text alone.
        assert_eq!(DefaultEncoder.encode_text("<b>"), "<b>");
    }

    #[test]
    fn formatter_only_marks_positive_scores() {
        let formatter = SimpleHTMLFormatter::new();
        assert_eq!(formatter.highlight_term("fox", 1.0), "<B>fox</B>");
        assert_eq!(formatter.highlight_term("fox", 0.0), "fox");
        assert_eq!(formatter.pre_tag(), "<B>");
        assert_eq!(formatter.post_tag(), "</B>");

        let custom = SimpleHTMLFormatter::with_tags("[", "]");
        assert_eq!(custom.highlight_term("fox", 2.0), "[fox]");
    }

    #[test]
    fn simple_fragmenter_marks_boundaries() {
        let mut fragmenter = SimpleFragmenter::with_size(5);
        fragmenter.start("text");
        assert_eq!(fragmenter.fragment_size(), 5);
        assert!(!fragmenter.is_new_fragment(4));
        assert!(fragmenter.is_new_fragment(5));
        assert!(!fragmenter.is_new_fragment(9));
        assert!(fragmenter.is_new_fragment(10));

        let mut null = NullFragmenter::new();
        null.start("text");
        assert!(!null.is_new_fragment(1_000));
    }

    #[test]
    fn fragments_merge_when_contiguous() {
        let mut first = TextFragment::new("hello world!", 0, 11, 0);
        first.score = 1.0;
        let mut second = TextFragment::new("hello world!", 11, 12, 1);
        second.score = 2.0;

        assert!(second.follows(&first));
        first.merge(&second);
        assert_eq!(first.score(), 2.0);
        assert_eq!(first.text_start_pos(), 0);
        assert_eq!(first.text_end_pos(), 12);
        assert_eq!(first.text(), "hello world!");
        assert_eq!(first.to_string(), "hello world!");
        assert_eq!(first.frag_num(), 0);
    }

    #[test]
    fn best_fragment_returns_the_whole_text_when_unfragmented() {
        let highlighter = Highlighter::new(Box::new(StandardAnalyzer::new()));
        let query = TermQuery::new("body", "fox");
        assert_eq!(
            highlighter.get_best_fragment("body", "The quick brown fox", &query),
            Some("The quick brown <b>fox</b>".to_string())
        );

        let none = TermQuery::new("body", "zelda");
        assert_eq!(
            highlighter.get_best_fragment("body", "The quick fox", &none),
            None
        );
        assert!(
            highlighter
                .get_best_fragments("body", "The quick fox", &none, 3)
                .is_empty()
        );
    }

    #[test]
    fn simple_fragments_pick_the_relevant_snippet() {
        let text = "alpha beta gamma delta epsilon zeta fox eta theta";
        let highlighter = Highlighter::new(Box::new(StandardAnalyzer::new()))
            .with_fragmenter(SimpleFragmenter::with_size(20));
        let query = TermQuery::new("body", "fox");

        let fragments = highlighter.get_best_text_fragments("body", text, &query, 5);
        assert_eq!(fragments.len(), 1);
        assert!(fragments[0].score() >= 1.0);
        assert!(fragments[0].text().contains("<b>fox</b>"));

        let strings = highlighter.get_best_fragments("body", text, &query, 5);
        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0], fragments[0].text());
    }

    #[test]
    fn html_encoder_escapes_unmatched_text_too() {
        let highlighter = Highlighter::new(Box::new(StandardAnalyzer::new()))
            .with_encoder(SimpleHTMLEncoder)
            .with_tags("<b>", "</b>");
        let query = TermQuery::new("body", "fox");
        let marked = highlighter.highlight("body", "a<b> fox", &query);
        assert_eq!(marked, "a&lt;b&gt; <b>fox</b>");
    }
}
