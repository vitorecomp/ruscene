//! The infix suggester, Lucene's
//! `org.apache.lucene.search.suggest.analyzing.AnalyzingInfixSuggester`.
//!
//! Where [`AnalyzingSuggester`](super::AnalyzingSuggester) matches a query
//! against the *whole* analyzed form of a suggestion, this one matches it
//! against every word: typing `cat` finds `the cat in the hat`. It does that by
//! building a private index of the suggestions and searching it — each
//! suggestion becomes a document whose `text` field holds the surface form, a
//! `textgrams` field holds its leading character n-grams (so short prefixes are
//! indexed outright rather than scanned), an `exacttext` field supports
//! replacing a suggestion by its own text, and doc values carry the weight, the
//! payload and the contexts.
//!
//! A lookup analyzes the query and turns the tokens into a boolean query: every
//! token but the last becomes a term query, and the last becomes a prefix query
//! when the user is still typing that word (the query does not end in a
//! discarded character) or an exact term query when it does. Results come back
//! sorted by weight, descending, with an optional highlighted form and the
//! suggestion's payload and contexts.
//!
//! The index is ruscene's own [`IndexWriter`]/[`IndexReader`], and the nearest
//! equivalent of Lucene's near-real-time reader is to commit and reopen, so
//! [`refresh`](AnalyzingInfixSuggester::refresh) makes pending additions visible
//! by committing them first. Lookups see the same documents either way; only the
//! durability timing differs.
//!
//! Payloads are byte strings in Lucene. ruscene carries field values as strings,
//! so a non-empty payload must be valid UTF-8 here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::analysis::{Analyzer, EdgeNGramTokenFilter, FilteringAnalyzer, PerFieldAnalyzerWrapper};
use crate::document::{Document, Field, FieldType};
use crate::error::{Error, Result};
use crate::index::{
    DocValuesType, IndexOptions, IndexReader, IndexWriter, IndexWriterConfig, OpenMode,
};
use crate::search::{
    BooleanQuery, IndexSearcher, Occur, PrefixQuery, Query, Sort, SortField, TermQuery,
};
use crate::store::Directory;
use crate::suggest::{InputEntry, Lookup, LookupResult};

/// The field holding each suggestion's leading character n-grams.
pub const TEXTGRAMS_FIELD_NAME: &str = "textgrams";
/// The field holding each suggestion's analyzed surface form.
pub const TEXT_FIELD_NAME: &str = "text";
/// The field holding each suggestion's surface form as one exact term.
pub const EXACT_TEXT_FIELD_NAME: &str = "exacttext";
/// The field holding each suggestion's contexts.
pub const CONTEXTS_FIELD_NAME: &str = "contexts";
/// The doc-values field holding each suggestion's weight.
pub const WEIGHT_FIELD_NAME: &str = "weight";
/// The doc-values field holding each suggestion's payload.
pub const PAYLOADS_FIELD_NAME: &str = "payloads";

/// The number of leading characters a query may have before a prefix query is
/// used; shorter prefixes are indexed as character n-grams instead.
pub const DEFAULT_MIN_PREFIX_CHARS: usize = 4;
/// Whether every term of a query must match by default.
pub const DEFAULT_ALL_TERMS_REQUIRED: bool = true;
/// Whether results are highlighted by default.
pub const DEFAULT_HIGHLIGHT: bool = true;
/// Whether the index writer is closed once the dictionary has been built.
pub const DEFAULT_CLOSE_INDEX_WRITER_ON_BUILD: bool = true;

/// One suggestion, Lucene's `Lookup.LookupResult` as the infix suggester uses
/// it.
///
/// Unlike the crate's [`LookupResult`](crate::suggest::LookupResult), which
/// ranks a query key, this carries everything the searched document held: the
/// surface form, the highlighted form, the weight, the payload and the contexts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfixLookupResult {
    /// The suggestion's surface form.
    pub key: String,
    /// The surface form with the matched tokens marked up, when highlighting was
    /// requested.
    pub highlight_key: Option<String>,
    /// The suggestion's weight; higher means more popular.
    pub weight: i64,
    /// The suggestion's payload: `None` when no suggestion in the dictionary has
    /// one, and an empty byte string when this suggestion is the only one
    /// missing one.
    pub payload: Option<Vec<u8>>,
    /// The suggestion's contexts, or `None` when the dictionary has no contexts
    /// at all.
    pub contexts: Option<BTreeSet<String>>,
}

/// The per-hit material a hook's result assembly works from.
///
/// Mirrors the arguments Lucene passes to `createResults`: the searched
/// documents in rank order, the query the results are for, whether to highlight,
/// and the tokens the query matched.
pub struct HitContext<'a> {
    /// The searcher the hits came from.
    pub searcher: &'a IndexSearcher,
    /// The matching document ids, best first.
    pub hits: &'a [i32],
    /// The number of results the caller asked for.
    pub num: usize,
    /// The original query key.
    pub key: &'a str,
    /// Whether the results should be highlighted.
    pub do_highlight: bool,
    /// The query tokens that were matched as whole terms.
    pub matched_tokens: &'a BTreeSet<String>,
    /// The trailing token a prefix query was built from, if the query ended
    /// mid-word.
    pub prefix_token: Option<&'a str>,
}

/// The extension points a subclass needs, Lucene's `protected` methods.
///
/// A hook can widen the text field type — [`BlendedInfixSuggester`] adds term
/// vectors and payloads so it can score a match by where in the suggestion it
/// fell — and replace the result assembly.
///
/// [`BlendedInfixSuggester`]: super::BlendedInfixSuggester
pub trait InfixHook: fmt::Debug + Send + Sync {
    /// The field type of the indexed `text` and `textgrams` fields.
    fn text_field_type(&self, base: FieldType) -> FieldType {
        base
    }

    /// How many hits to ask the search for, given the caller's `num`.
    ///
    /// The base suggester asks for exactly `num`. A hook that re-ranks the hits
    /// afterwards — [`BlendedInfixSuggester`] blends the weight with the match
    /// position — asks for more so it has candidates to choose from, and divides
    /// back in [`create_results`](Self::create_results).
    ///
    /// [`BlendedInfixSuggester`]: super::BlendedInfixSuggester
    fn search_count(&self, num: usize) -> usize {
        num
    }

    /// Assembles the results from the search hits.
    ///
    /// `base` runs the suggester's own assembly — collect the surface form,
    /// weight, payload and contexts of each hit and highlight it — which a hook
    /// can call, then re-rank or rewrite.
    ///
    /// # Errors
    ///
    /// Propagates any read failure.
    fn create_results(
        &self,
        context: &HitContext<'_>,
        base: &dyn Fn() -> Result<Vec<InfixLookupResult>>,
    ) -> Result<Vec<InfixLookupResult>> {
        let _ = context;
        base()
    }

    /// Duplicates this hook.
    fn clone_box(&self) -> Box<dyn InfixHook>;
}

impl Clone for Box<dyn InfixHook> {
    fn clone(&self) -> Self {
        (**self).clone_box()
    }
}

/// An infix suggester, Lucene's `AnalyzingInfixSuggester`.
pub struct AnalyzingInfixSuggester {
    query_analyzer: Box<dyn Analyzer>,
    index_analyzer: Box<dyn Analyzer>,
    directory: Box<dyn Directory>,
    min_prefix_chars: usize,
    commit_on_build: bool,
    all_terms_required: bool,
    highlight: bool,
    close_index_writer_on_build: bool,
    writer: Option<IndexWriter>,
    searcher: Option<IndexSearcher>,
    hook: Option<Box<dyn InfixHook>>,
}

impl fmt::Debug for AnalyzingInfixSuggester {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AnalyzingInfixSuggester")
            .field("min_prefix_chars", &self.min_prefix_chars)
            .field("commit_on_build", &self.commit_on_build)
            .field("all_terms_required", &self.all_terms_required)
            .field("highlight", &self.highlight)
            .field(
                "close_index_writer_on_build",
                &self.close_index_writer_on_build,
            )
            .field("writer", &self.writer.is_some())
            .field("reader", &self.searcher.is_some())
            .finish()
    }
}

impl AnalyzingInfixSuggester {
    /// Creates a suggester analyzing both sides with `analyzer`, Lucene's
    /// one-analyzer constructor.
    pub fn new(directory: Box<dyn Directory>, analyzer: Box<dyn Analyzer>) -> Self {
        Self::with_analyzers(
            directory,
            analyzer.clone_box(),
            analyzer,
            DEFAULT_MIN_PREFIX_CHARS,
            false,
        )
    }

    /// Creates a suggester with separate indexing and query analyzers, Lucene's
    /// `(dir, indexAnalyzer, queryAnalyzer, minPrefixChars, commitOnBuild)`.
    pub fn with_analyzers(
        directory: Box<dyn Directory>,
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        min_prefix_chars: usize,
        commit_on_build: bool,
    ) -> Self {
        Self::with_options(
            directory,
            index_analyzer,
            query_analyzer,
            min_prefix_chars,
            commit_on_build,
            DEFAULT_ALL_TERMS_REQUIRED,
            DEFAULT_HIGHLIGHT,
        )
    }

    /// Creates a suggester with every option set explicitly.
    ///
    /// Lucene rejects a negative prefix length here; a `usize` cannot be
    /// negative, so the check is structural.
    pub fn with_options(
        directory: Box<dyn Directory>,
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        min_prefix_chars: usize,
        commit_on_build: bool,
        all_terms_required: bool,
        highlight: bool,
    ) -> Self {
        Self::full(
            directory,
            index_analyzer,
            query_analyzer,
            min_prefix_chars,
            commit_on_build,
            all_terms_required,
            highlight,
            DEFAULT_CLOSE_INDEX_WRITER_ON_BUILD,
        )
    }

    /// Creates a suggester with every option set explicitly, Lucene's full
    /// constructor.
    #[allow(clippy::too_many_arguments)]
    pub fn full(
        directory: Box<dyn Directory>,
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        min_prefix_chars: usize,
        commit_on_build: bool,
        all_terms_required: bool,
        highlight: bool,
        close_index_writer_on_build: bool,
    ) -> Self {
        AnalyzingInfixSuggester {
            query_analyzer,
            index_analyzer,
            directory,
            min_prefix_chars,
            commit_on_build,
            all_terms_required,
            highlight,
            close_index_writer_on_build,
            writer: None,
            searcher: None,
            hook: None,
        }
    }

    /// The minimum prefix length indexed as n-grams rather than searched as a
    /// prefix.
    pub fn min_prefix_chars(&self) -> usize {
        self.min_prefix_chars
    }

    /// Whether every query term must match.
    pub fn all_terms_required(&self) -> bool {
        self.all_terms_required
    }

    /// Whether results are highlighted.
    pub fn highlight(&self) -> bool {
        self.highlight
    }

    /// Whether the index writer is closed once the dictionary is built.
    pub fn close_index_writer_on_build(&self) -> bool {
        self.close_index_writer_on_build
    }

    /// Installs a hook, replacing any previous one.
    ///
    /// Lucene's subclasses call their equivalent of this while constructing;
    /// ruscene exposes it so a custom blender can be installed on a plain
    /// suggester.
    pub fn set_hook(&mut self, hook: Box<dyn InfixHook>) {
        self.hook = Some(hook);
    }

    /// The analyzer the index is built with, Lucene's `getGramAnalyzer`.
    ///
    /// It is the index analyzer, with the `textgrams` field additionally run
    /// through an edge n-gram filter so a short prefix is a term of its own.
    fn gram_analyzer(&self) -> PerFieldAnalyzerWrapper {
        let gram = EdgeNGramTokenFilter::new(1, self.min_prefix_chars);
        let textgrams: Box<dyn Analyzer> = Box::new(FilteringAnalyzer::new(
            self.index_analyzer.clone_box(),
            Box::new(gram),
        ));
        PerFieldAnalyzerWrapper::new(self.index_analyzer.clone_box())
            .with_field(TEXTGRAMS_FIELD_NAME, textgrams)
    }

    /// The field type of the indexed text fields, Lucene's `getTextFieldType`.
    ///
    /// Frequencies are not indexed, so the text fields are position-only; the
    /// hook may widen it.
    fn text_field_type(&self) -> FieldType {
        let base = FieldType::new()
            .set_indexed(true)
            .set_tokenized(true)
            .set_index_options(IndexOptions::Docs)
            .set_omit_norms(true);
        match &self.hook {
            Some(hook) => hook.text_field_type(base),
            None => base,
        }
    }

    // PART2
    /// Builds the dictionary from `entries`, Lucene's `build`.
    ///
    /// Any previous index is discarded. On failure the half-built index is
    /// rolled back rather than left committed.
    ///
    /// # Errors
    ///
    /// Propagates any indexing failure, including a payload that is not valid
    /// UTF-8.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = InputEntry>,
    {
        self.close_writer()?;

        let config = IndexWriterConfig::new(self.gram_analyzer()).with_open_mode(OpenMode::Create);
        let mut writer = IndexWriter::create(config, self.directory.clone_box())?;

        for entry in entries {
            let document = match self.build_document(
                &entry.term,
                entry.contexts.as_ref(),
                entry.weight,
                entry.payload.as_deref(),
            ) {
                Ok(document) => document,
                Err(error) => {
                    writer.rollback();
                    return Err(error);
                }
            };
            if let Err(error) = writer.add_document(document) {
                writer.rollback();
                return Err(error);
            }
        }

        self.writer = Some(writer);

        if self.commit_on_build || self.close_index_writer_on_build {
            self.commit()?;
        }
        self.reopen_searcher()?;

        if self.close_index_writer_on_build {
            self.close_writer()?;
        }
        Ok(())
    }

    /// Adds a suggestion, Lucene's `add`.
    ///
    /// The suggestion is not visible to [`lookup_with`](Self::lookup_with)
    /// until [`refresh`](Self::refresh) is called.
    ///
    /// # Errors
    ///
    /// Propagates any indexing failure.
    pub fn add(
        &mut self,
        text: &str,
        contexts: Option<&BTreeSet<String>>,
        weight: i64,
        payload: Option<&[u8]>,
    ) -> Result<()> {
        self.ensure_open()?;
        let document = self.build_document(text, contexts, weight, payload)?;
        if let Some(writer) = self.writer.as_mut() {
            writer.add_document(document)?;
        }
        Ok(())
    }

    /// Replaces the suggestion whose text is exactly `text`, Lucene's `update`.
    ///
    /// # Errors
    ///
    /// Propagates any indexing failure.
    pub fn update(
        &mut self,
        text: &str,
        contexts: Option<&BTreeSet<String>>,
        weight: i64,
        payload: Option<&[u8]>,
    ) -> Result<()> {
        self.ensure_open()?;
        let document = self.build_document(text, contexts, weight, payload)?;
        if let Some(writer) = self.writer.as_mut() {
            writer.update_document(EXACT_TEXT_FIELD_NAME, text, document)?;
        }
        Ok(())
    }

    /// Commits pending changes, Lucene's `commit`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the writer was closed after the
    /// index was built, which is the state [`commit`](Self::commit) cannot apply
    /// to.
    pub fn commit(&mut self) -> Result<()> {
        match self.writer.as_mut() {
            Some(writer) => writer.commit(),
            None => {
                if self.searcher.is_none() || !self.close_index_writer_on_build {
                    return Err(Error::illegal_argument(
                        "Cannot commit on a closed writer. Add documents first",
                    ));
                }
                // No-op: the writer was committed and closed after the index was
                // built, so committing again is unnecessary.
                Ok(())
            }
        }
    }

    /// Reopens the underlying searcher so pending changes become visible,
    /// Lucene's `refresh`.
    ///
    /// ruscene's index writer has no near-real-time reader, so pending changes
    /// are committed before the searcher is reopened. Lookups see the same
    /// documents either way; only the durability timing differs.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the suggester was never built.
    pub fn refresh(&mut self) -> Result<()> {
        if self.searcher.is_none() {
            return Err(Error::illegal_argument("suggester was not built"));
        }
        if self.writer.is_some() {
            self.reopen_searcher()?;
        }
        Ok(())
    }

    /// The number of suggestions indexed, Lucene's `getCount`.
    pub fn get_count(&self) -> usize {
        self.searcher
            .as_ref()
            .map_or(0, |searcher| searcher.reader().num_docs() as usize)
    }

    /// Closes the writer and drops the searcher.
    ///
    /// The directory is left open: ruscene's directory handles are shared, so
    /// closing one would not mean what Lucene's would.
    ///
    /// # Errors
    ///
    /// Propagates a failure to commit or release the write lock.
    pub fn close(&mut self) -> Result<()> {
        self.searcher = None;
        self.close_writer()
    }

    /// Closes the index writer, releasing the write lock.
    fn close_writer(&mut self) -> Result<()> {
        if let Some(mut writer) = self.writer.take() {
            writer.close()?;
        }
        Ok(())
    }

    /// Commits pending changes and reopens the searcher over the directory.
    fn reopen_searcher(&mut self) -> Result<()> {
        if let Some(writer) = self.writer.as_mut() {
            writer.commit()?;
        }
        self.searcher = Some(IndexSearcher::new(IndexReader::open(
            self.directory.clone_box(),
        )?));
        Ok(())
    }

    /// Opens a writer, and a searcher over the directory, if none is open,
    /// Lucene's `ensureOpen`.
    fn ensure_open(&mut self) -> Result<()> {
        if self.writer.is_none() {
            let config = IndexWriterConfig::new(self.gram_analyzer())
                .with_open_mode(OpenMode::CreateOrAppend);
            self.writer = Some(IndexWriter::create(config, self.directory.clone_box())?);
            if self.searcher.is_none() {
                self.searcher = Some(IndexSearcher::new(IndexReader::open(
                    self.directory.clone_box(),
                )?));
            }
        }
        Ok(())
    }

    /// Builds the document for one suggestion, Lucene's `buildDocument`.
    ///
    /// The surface form is indexed twice over — analyzed in `text`, analyzed
    /// with leading n-grams in `textgrams` — and carried verbatim as the `text`
    /// field's doc value, which is how a hit gets its surface form back.
    fn build_document(
        &self,
        text: &str,
        contexts: Option<&BTreeSet<String>>,
        weight: i64,
        payload: Option<&[u8]>,
    ) -> Result<Document> {
        let mut document = Document::new();
        let text_type = self
            .text_field_type()
            .set_doc_values_type(DocValuesType::Binary);
        document.add(Field::with_type(TEXT_FIELD_NAME, text, text_type));
        if self.min_prefix_chars > 0 {
            document.add(Field::with_type(
                TEXTGRAMS_FIELD_NAME,
                text,
                self.text_field_type(),
            ));
        }
        document.add(Field::string(EXACT_TEXT_FIELD_NAME, text));
        document.add(Field::numeric(WEIGHT_FIELD_NAME, weight));
        if let Some(payload) = payload {
            let payload = std::str::from_utf8(payload).map_err(|_| {
                Error::illegal_argument("an infix suggester payload must be valid UTF-8")
            })?;
            document.add(Field::binary(PAYLOADS_FIELD_NAME, payload));
        }
        if let Some(contexts) = contexts {
            for context in contexts {
                document.add(Field::with_type(
                    CONTEXTS_FIELD_NAME,
                    context,
                    FieldType::string().set_doc_values_type(DocValuesType::SortedSet),
                ));
            }
        }
        Ok(document)
    }

    /// The clause for a trailing token the user may still be typing, Lucene's
    /// `getLastTokenQuery`.
    ///
    /// A token shorter than the n-gram length was indexed outright, so it is a
    /// term query; anything longer is a prefix query over the text field.
    fn last_token_query(&self, token: &str) -> Box<dyn Query> {
        if token.chars().count() < self.min_prefix_chars {
            Box::new(TermQuery::new(TEXTGRAMS_FIELD_NAME, token))
        } else {
            Box::new(PrefixQuery::new(TEXT_FIELD_NAME, token))
        }
    }

    /// Lookup with contexts whose clauses are all optional, Lucene's
    /// `lookup(key, Set<BytesRef>, num, allTermsRequired, doHighlight)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the suggester was never built,
    /// and propagates any search or read failure.
    pub fn lookup_with(
        &self,
        key: &str,
        contexts: Option<&BTreeSet<String>>,
        num: usize,
        all_terms_required: bool,
        do_highlight: bool,
    ) -> Result<Vec<InfixLookupResult>> {
        let context_info: Option<BTreeMap<String, Occur>> = contexts.map(|contexts| {
            contexts
                .iter()
                .map(|context| (context.clone(), Occur::Should))
                .collect()
        });
        self.lookup_advanced(
            key,
            context_info.as_ref(),
            num,
            all_terms_required,
            do_highlight,
        )
    }

    /// Lookup with an explicit occurrence for each context, Lucene's
    /// `lookup(key, Map<BytesRef, Occur>, num, allTermsRequired, doHighlight)`.
    ///
    /// An empty or absent context map adds no context clause at all.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the suggester was never built,
    /// and propagates any search or read failure.
    pub fn lookup_advanced(
        &self,
        key: &str,
        context_info: Option<&BTreeMap<String, Occur>>,
        num: usize,
        all_terms_required: bool,
        do_highlight: bool,
    ) -> Result<Vec<InfixLookupResult>> {
        let searcher = self
            .searcher
            .as_ref()
            .ok_or_else(|| Error::illegal_argument("suggester was not built"))?;

        // A hook that re-ranks hits asks for more of them than it returns.
        let search_num = match &self.hook {
            Some(hook) => hook.search_count(num),
            None => num,
        };

        let occur = if all_terms_required {
            Occur::Must
        } else {
            Occur::Should
        };

        let mut query = BooleanQuery::new();
        let mut matched_tokens = BTreeSet::new();
        let mut prefix_token: Option<String> = None;
        let mut max_end_offset: Option<usize> = None;
        let mut last_token: Option<String> = None;

        for token in self.query_analyzer.analyze("", key) {
            if let Some(previous) = &last_token {
                matched_tokens.insert(previous.clone());
                query.add(
                    occur,
                    Box::new(TermQuery::new(TEXT_FIELD_NAME, previous.clone())),
                );
            }
            last_token = Some(token.term);
            max_end_offset = Some(match max_end_offset {
                Some(max) => max.max(token.end_offset),
                None => token.end_offset,
            });
        }

        if let Some(last) = &last_token {
            let last_query: Box<dyn Query> = if max_end_offset == Some(key.len()) {
                // The query did not end in discarded characters, so the user is
                // still typing the last word and it becomes a prefix match.
                prefix_token = Some(last.clone());
                self.last_token_query(last)
            } else {
                // Trailing characters were discarded, so the last word is
                // finished and only an exact match will do.
                matched_tokens.insert(last.clone());
                Box::new(TermQuery::new(TEXT_FIELD_NAME, last.clone()))
            };
            query.add(occur, last_query);
        }

        if let Some(context_info) = context_info.filter(|info| !info.is_empty()) {
            let all_must_not = context_info
                .values()
                .all(|clause| *clause == Occur::MustNot);
            let context_query = {
                let mut context_query = BooleanQuery::new();
                for (context, clause) in context_info {
                    context_query.add(
                        *clause,
                        Box::new(TermQuery::new(CONTEXTS_FIELD_NAME, context.clone())),
                    );
                }
                context_query
            };

            if all_must_not {
                // Nothing to intersect against, so the exclusions join the main
                // query directly.
                for (context, clause) in context_info {
                    query.add(
                        *clause,
                        Box::new(TermQuery::new(CONTEXTS_FIELD_NAME, context.clone())),
                    );
                }
            } else if !all_terms_required {
                // Should clauses are optional, so the context filter would not
                // restrict anything; it has to become a must clause of a query
                // that musts the original.
                let mut combined = BooleanQuery::new();
                combined.add(Occur::Must, Box::new(query));
                combined.add(Occur::Must, Box::new(context_query));
                query = combined;
            } else {
                query.add(Occur::Must, Box::new(context_query));
            }
        }

        // Score is ignored: Lucene sorts the hits by weight, descending.
        let sort = Sort::with_fields(vec![SortField::numeric(WEIGHT_FIELD_NAME).reversed()]);
        let hits = searcher.search_sorted(&query, search_num, &sort)?;

        let context = HitContext {
            searcher,
            hits: &hits.doc_ids(),
            num: search_num,
            key,
            do_highlight,
            matched_tokens: &matched_tokens,
            prefix_token: prefix_token.as_deref(),
        };
        match &self.hook {
            Some(hook) => hook.create_results(&context, &|| self.base_results(&context)),
            None => self.base_results(&context),
        }
    }

    /// Collects the surface form, weight, payload and contexts of each hit,
    /// Lucene's `createResults`.
    ///
    /// # Errors
    ///
    /// Propagates any read failure.
    pub fn base_results(&self, context: &HitContext<'_>) -> Result<Vec<InfixLookupResult>> {
        let reader = context.searcher.reader();
        let has_payloads = reader.field_info(PAYLOADS_FIELD_NAME).is_some();
        let has_contexts = reader.field_info(CONTEXTS_FIELD_NAME).is_some();

        let mut results = Vec::with_capacity(context.hits.len());
        for &doc in context.hits {
            let key = reader
                .binary_doc_value(doc, TEXT_FIELD_NAME)
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                .unwrap_or_default();
            let weight = reader
                .numeric_doc_value(doc, WEIGHT_FIELD_NAME)
                .unwrap_or(0);
            let payload = has_payloads.then(|| {
                reader
                    .binary_doc_value(doc, PAYLOADS_FIELD_NAME)
                    .unwrap_or(&[])
                    .to_vec()
            });
            let contexts = has_contexts.then(|| {
                reader
                    .sorted_set_doc_values(doc, CONTEXTS_FIELD_NAME)
                    .into_iter()
                    .map(str::to_string)
                    .collect()
            });
            let highlight_key = context
                .do_highlight
                .then(|| self.highlight_text(&key, context.matched_tokens, context.prefix_token));
            results.push(InfixLookupResult {
                key,
                highlight_key,
                weight,
                payload,
                contexts,
            });
        }
        Ok(results)
    }

    /// Marks up the matched tokens inside `text`, Lucene's `highlight`.
    ///
    /// The query analyzer runs over the suggestion and each token that matched a
    /// whole query term, or that begins with the prefix the user is typing, is
    /// wrapped; everything else is copied through unchanged.
    pub fn highlight_text(
        &self,
        text: &str,
        matched_tokens: &BTreeSet<String>,
        prefix_token: Option<&str>,
    ) -> String {
        let mut result = String::new();
        let mut upto = 0usize;
        let tokens = self.query_analyzer.analyze("text", text);
        for token in &tokens {
            let start = token.start_offset;
            let end = token.end_offset;
            if upto < start {
                result.push_str(&text[upto..start]);
                upto = start;
            } else if upto > start {
                // Overlapping token: already covered, as Lucene skips it.
                continue;
            }

            if matched_tokens.contains(&token.term) {
                add_whole_match(&mut result, &text[start..end]);
                upto = end;
            } else if let Some(prefix) = prefix_token
                && token.term.starts_with(prefix)
            {
                add_prefix_match(&mut result, &text[start..end], prefix);
                upto = end;
            }
        }

        let end_offset = tokens.last().map_or(0, |token| token.end_offset);
        if upto < end_offset {
            result.push_str(&text[upto..]);
        }
        result
    }
}

/// Appends a matched token wrapped in markers, Lucene's `addWholeMatch`.
fn add_whole_match(result: &mut String, surface: &str) {
    result.push_str("<b>");
    result.push_str(surface);
    result.push_str("</b>");
}

/// Appends a token whose prefix matched, marking up only the prefix, Lucene's
/// `addPrefixMatch`.
fn add_prefix_match(result: &mut String, surface: &str, prefix: &str) {
    if prefix.len() >= surface.len() || !surface.is_char_boundary(prefix.len()) {
        add_whole_match(result, surface);
        return;
    }
    result.push_str("<b>");
    result.push_str(&surface[..prefix.len()]);
    result.push_str("</b>");
    result.push_str(&surface[prefix.len()..]);
}

impl Lookup for AnalyzingInfixSuggester {
    fn count(&self) -> usize {
        self.get_count()
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        self.lookup_with(key, None, num, self.all_terms_required, self.highlight)
            .map(|results| {
                results
                    .into_iter()
                    .map(|result| LookupResult {
                        key: result.key,
                        weight: result.weight,
                    })
                    .collect()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{SimpleAnalyzer, StandardAnalyzer, WhitespaceAnalyzer};
    use crate::store::RamDirectory;

    /// The dictionary the oracle cases use, as `(text, weight)` pairs.
    const DICTIONARY: &[(&str, i64)] = &[
        ("the cat in the hat", 1),
        ("the cat", 2),
        ("cat", 3),
        ("catalog", 4),
        ("cathode", 5),
        ("a dog and a cat", 6),
    ];

    /// An `(weight, key)` pair, for order-sensitive comparison.
    fn pairs(results: &[InfixLookupResult]) -> Vec<(i64, String)> {
        results
            .iter()
            .map(|result| (result.weight, result.key.clone()))
            .collect()
    }

    /// The keys of `results`, in order.
    fn keys(results: &[InfixLookupResult]) -> Vec<String> {
        results.iter().map(|result| result.key.clone()).collect()
    }

    /// Builds a suggester over `DICTIONARY` with the default options.
    fn simple(min_prefix_chars: usize) -> AnalyzingInfixSuggester {
        let mut suggester = AnalyzingInfixSuggester::with_analyzers(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            min_prefix_chars,
            false,
        );
        let entries = DICTIONARY
            .iter()
            .map(|(text, weight)| InputEntry::new(*text, *weight));
        suggester.build(entries).unwrap();
        suggester
    }

    #[test]
    fn matches_any_word_not_just_a_prefix() {
        let suggester = simple(4);
        let results = suggester.lookup_with("cat", None, 10, true, false).unwrap();
        assert_eq!(
            pairs(&results),
            vec![
                (6, "a dog and a cat".to_string()),
                (5, "cathode".to_string()),
                (4, "catalog".to_string()),
                (3, "cat".to_string()),
                (2, "the cat".to_string()),
                (1, "the cat in the hat".to_string()),
            ]
        );
    }

    #[test]
    fn trailing_space_requires_an_exact_last_term() {
        let suggester = simple(4);
        // "cat " ends in discarded characters, so the last token is exact:
        // "cathode" and "catalog" no longer prefix-match.
        let results = suggester
            .lookup_with("cat ", None, 10, true, false)
            .unwrap();
        assert_eq!(
            keys(&results),
            vec!["a dog and a cat", "cat", "the cat", "the cat in the hat",]
        );
    }

    #[test]
    fn every_term_must_match_by_default() {
        let suggester = simple(4);
        assert_eq!(
            keys(
                &suggester
                    .lookup_with("cat in", None, 10, true, false)
                    .unwrap()
            ),
            vec!["the cat in the hat"]
        );
        // With allTermsRequired off, only one term must match.
        let any = suggester
            .lookup_with("cat dog", None, 10, false, false)
            .unwrap();
        assert!(!any.is_empty());
    }

    #[test]
    fn short_prefixes_are_indexed_as_character_grams() {
        let suggester = simple(4);
        // Two characters is shorter than minPrefixChars, so the query is a
        // term query over the textgrams field; every suggestion with a token
        // beginning "ca" matches.
        assert_eq!(
            keys(&suggester.lookup_with("ca", None, 10, true, false).unwrap()),
            vec![
                "a dog and a cat",
                "cathode",
                "catalog",
                "cat",
                "the cat",
                "the cat in the hat",
            ]
        );
        // Four characters reaches the prefix-query path.
        assert_eq!(
            keys(
                &suggester
                    .lookup_with("cata", None, 10, true, false)
                    .unwrap()
            ),
            vec!["catalog"]
        );
    }

    #[test]
    fn zero_min_prefix_chars_disables_the_textgrams_field() {
        let suggester = simple(0);
        assert_eq!(
            suggester
                .lookup_with("ca", None, 10, true, false)
                .unwrap()
                .len(),
            6
        );
        // No textgrams field is indexed at all.
        let searcher = suggester.searcher.as_ref().unwrap();
        assert!(searcher.reader().field_info(TEXTGRAMS_FIELD_NAME).is_none());
    }

    #[test]
    fn highlighting_marks_whole_and_prefix_matches() {
        let suggester = simple(4);
        let results = suggester.lookup_with("ca", None, 10, true, true).unwrap();
        let highlight = |key: &str| {
            results
                .iter()
                .find(|result| result.key == key)
                .unwrap()
                .highlight_key
                .clone()
                .unwrap()
        };
        assert_eq!(highlight("catalog"), "<b>ca</b>talog");
        assert_eq!(highlight("a dog and a cat"), "a dog and a <b>ca</b>t");
        // A whole-term match wraps the whole token.
        let whole = suggester.lookup_with("cat", None, 10, true, true).unwrap();
        let cat = whole.iter().find(|result| result.key == "cat").unwrap();
        assert_eq!(cat.highlight_key.as_deref(), Some("<b>cat</b>"));
    }

    #[test]
    fn highlighting_uses_utf8_offsets() {
        let mut suggester = AnalyzingInfixSuggester::with_analyzers(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            4,
            false,
        );
        suggester
            .build(vec![
                InputEntry::new("café noir", 2),
                InputEntry::new("café au lait", 1),
            ])
            .unwrap();
        let results = suggester.lookup_with("caf", None, 10, true, true).unwrap();
        assert_eq!(
            results[0].highlight_key.as_deref(),
            Some("<b>caf</b>é noir")
        );
    }

    #[test]
    fn results_are_sorted_by_weight_descending() {
        let suggester = simple(4);
        let results = suggester.lookup_with("cat", None, 2, true, false).unwrap();
        // Only the two heaviest matches come back.
        assert_eq!(
            pairs(&results),
            vec![
                (6, "a dog and a cat".to_string()),
                (5, "cathode".to_string()),
            ]
        );
    }

    #[test]
    fn a_single_result_returns_every_field() {
        let mut suggester = AnalyzingInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
        );
        suggester
            .build(vec![InputEntry {
                term: "apple".to_string(),
                weight: 5,
                payload: Some(b"61".to_vec()),
                contexts: Some(
                    ["fruit".to_string(), "red".to_string()]
                        .into_iter()
                        .collect(),
                ),
            }])
            .unwrap();
        let results = suggester.lookup_with("a", None, 10, true, true).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].key, "apple");
        assert_eq!(results[0].weight, 5);
        assert_eq!(results[0].payload.as_deref(), Some(b"61".as_slice()));
        assert_eq!(
            results[0]
                .contexts
                .as_ref()
                .unwrap()
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
            vec!["fruit", "red"]
        );
        assert_eq!(results[0].highlight_key.as_deref(), Some("<b>a</b>pple"));
    }

    #[test]
    fn a_payloadless_document_gets_an_empty_payload() {
        let mut suggester = AnalyzingInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
        );
        suggester
            .build(vec![
                InputEntry {
                    term: "apple".to_string(),
                    weight: 5,
                    payload: Some(b"61".to_vec()),
                    contexts: None,
                },
                InputEntry {
                    term: "apricot".to_string(),
                    weight: 3,
                    payload: None,
                    contexts: None,
                },
            ])
            .unwrap();
        let results = suggester.lookup_with("ap", None, 10, true, false).unwrap();
        // The field exists because one document has a payload, so the other
        // document's payload is empty rather than absent.
        assert_eq!(results[0].payload.as_deref(), Some(b"61".as_slice()));
        assert_eq!(results[1].payload.as_deref(), Some(b"".as_slice()));
        // No contexts field exists at all.
        assert!(results[0].contexts.is_none());
    }

    #[test]
    fn contexts_filter_by_occurrence() {
        let mut suggester = AnalyzingInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
        );
        let entry = |text: &str, weight: i64, contexts: &[&str]| InputEntry {
            term: text.to_string(),
            weight,
            payload: None,
            contexts: Some(contexts.iter().map(|c| (*c).to_string()).collect()),
        };
        suggester
            .build(vec![
                entry("apple", 5, &["fruit", "red"]),
                entry("apricot", 3, &["fruit", "orange"]),
                entry("cherry", 2, &["fruit", "red"]),
                entry("carrot", 4, &["vegetable", "orange"]),
            ])
            .unwrap();

        let should = |contexts: &[&str]| {
            contexts
                .iter()
                .map(|c| ((*c).to_string(), Occur::Should))
                .collect::<BTreeMap<_, _>>()
        };
        // SHOULD: at least one context must be present.
        let results = suggester
            .lookup_advanced("", Some(&should(&["red"])), 10, true, false)
            .unwrap();
        assert_eq!(keys(&results), vec!["apple", "cherry"]);
        // MUST: the context is required.
        let mut must = BTreeMap::new();
        must.insert("red".to_string(), Occur::Must);
        let results = suggester
            .lookup_advanced("", Some(&must), 10, true, false)
            .unwrap();
        assert_eq!(keys(&results), vec!["apple", "cherry"]);
        // MUST_NOT: the context excludes its documents.
        let mut must_not = BTreeMap::new();
        must_not.insert("red".to_string(), Occur::MustNot);
        let results = suggester
            .lookup_advanced("a", Some(&must_not), 10, true, false)
            .unwrap();
        assert_eq!(keys(&results), vec!["apricot"]);
        // ONLY MUST_NOT clauses and no positive clause: nothing matches, as in
        // Lucene, where a BooleanQuery needs a MUST or SHOULD to admit a doc.
        let results = suggester
            .lookup_advanced("", Some(&must_not), 10, true, false)
            .unwrap();
        assert!(results.is_empty());
    }

    #[test]
    fn a_must_not_context_joins_the_main_query() {
        // With allTermsRequired off, a SHOULD-only context filter is worthless,
        // so Lucene upgrades it to a MUST sub-query; a MUST_NOT joins directly.
        let mut suggester = AnalyzingInfixSuggester::with_options(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            4,
            false,
            false,
            false,
        );
        let entry = |text: &str, weight: i64, contexts: &[&str]| InputEntry {
            term: text.to_string(),
            weight,
            payload: None,
            contexts: Some(contexts.iter().map(|c| (*c).to_string()).collect()),
        };
        suggester
            .build(vec![
                entry("apple", 5, &["red"]),
                entry("apricot", 3, &["orange"]),
            ])
            .unwrap();
        let mut must_not = BTreeMap::new();
        must_not.insert("red".to_string(), Occur::MustNot);
        let results = suggester
            .lookup_advanced("a", Some(&must_not), 10, false, false)
            .unwrap();
        assert_eq!(keys(&results), vec!["apricot"]);
    }

    #[test]
    fn add_is_invisible_until_refresh() {
        let mut suggester = AnalyzingInfixSuggester::full(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            4,
            false,
            true,
            false,
            false,
        );
        suggester.build(vec![InputEntry::new("alpha", 1)]).unwrap();
        assert_eq!(
            keys(&suggester.lookup_with("al", None, 10, true, false).unwrap()),
            vec!["alpha"]
        );
        suggester.add("alphabet", None, 2, None).unwrap();
        // The addition is not visible until the searcher is reopened.
        assert_eq!(
            keys(&suggester.lookup_with("al", None, 10, true, false).unwrap()),
            vec!["alpha"]
        );
        suggester.refresh().unwrap();
        assert_eq!(
            keys(&suggester.lookup_with("al", None, 10, true, false).unwrap()),
            vec!["alphabet", "alpha"]
        );
        assert_eq!(suggester.get_count(), 2);
    }

    #[test]
    fn update_replaces_the_suggestion_with_the_same_text() {
        let mut suggester = AnalyzingInfixSuggester::full(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            4,
            false,
            true,
            false,
            false,
        );
        suggester
            .build(vec![
                InputEntry::new("alpha", 1),
                InputEntry::new("alphabet", 2),
            ])
            .unwrap();
        suggester.update("alpha", None, 20, None).unwrap();
        suggester.refresh().unwrap();
        assert_eq!(suggester.get_count(), 2);
        assert_eq!(
            pairs(&suggester.lookup_with("al", None, 10, true, false).unwrap()),
            vec![(20, "alpha".to_string()), (2, "alphabet".to_string())]
        );
    }

    #[test]
    fn lookup_counts_and_fails_before_build() {
        let mut suggester = AnalyzingInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(SimpleAnalyzer::new()),
        );
        assert_eq!(suggester.get_count(), 0);
        assert!(suggester.lookup_with("cat", None, 10, true, false).is_err());
        assert!(suggester.refresh().is_err());
        // The `Lookup` trait reports an empty dictionary without erroring.
        assert_eq!(Lookup::count(&suggester), 0);
    }

    #[test]
    fn the_lookup_trait_returns_keys_and_weights() {
        let suggester = simple(4);
        let results = Lookup::lookup(&suggester, "cat", 3).unwrap();
        assert_eq!(
            results,
            vec![
                LookupResult {
                    key: "a dog and a cat".to_string(),
                    weight: 6,
                },
                LookupResult {
                    key: "cathode".to_string(),
                    weight: 5,
                },
                LookupResult {
                    key: "catalog".to_string(),
                    weight: 4,
                },
            ]
        );
    }

    #[test]
    fn whitespace_analyzer_keeps_stop_words() {
        let mut suggester = AnalyzingInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(WhitespaceAnalyzer::new()),
        );
        suggester
            .build(vec![
                InputEntry::new("the cat sat", 1),
                InputEntry::new("a cat nap", 2),
                InputEntry::new("cats and dogs", 3),
            ])
            .unwrap();
        // "the" is a token of its own, so "the cat" requires both.
        assert_eq!(
            keys(
                &suggester
                    .lookup_with("the cat", None, 10, true, false)
                    .unwrap()
            ),
            vec!["the cat sat"]
        );
        assert_eq!(
            keys(&suggester.lookup_with("cat", None, 10, true, false).unwrap()),
            vec!["cats and dogs", "a cat nap", "the cat sat"]
        );
    }

    #[test]
    fn standard_analyzer_lowercases_but_keeps_stop_words() {
        let mut suggester = AnalyzingInfixSuggester::new(
            Box::new(RamDirectory::new()),
            Box::new(StandardAnalyzer::new()),
        );
        suggester
            .build(vec![
                InputEntry::new("the cat sat", 1),
                InputEntry::new("a cat nap", 2),
                InputEntry::new("cats and dogs", 3),
            ])
            .unwrap();
        // Lucene's default StandardAnalyzer has an empty stop word set, so
        // "the" and "and" are tokens of their own: "the cat" requires both.
        assert_eq!(
            keys(
                &suggester
                    .lookup_with("the cat", None, 10, true, false)
                    .unwrap()
            ),
            vec!["the cat sat"]
        );
        // The trailing token is still a prefix, so "cat" reaches "cats" too.
        assert_eq!(
            keys(&suggester.lookup_with("cat", None, 10, true, false).unwrap()),
            vec!["cats and dogs", "a cat nap", "the cat sat"]
        );
        // "cats" is a whole word; a trailing space makes the last term exact.
        assert_eq!(
            keys(
                &suggester
                    .lookup_with("cats", None, 10, true, false)
                    .unwrap()
            ),
            vec!["cats and dogs"]
        );
        assert_eq!(
            keys(
                &suggester
                    .lookup_with("cat ", None, 10, true, false)
                    .unwrap()
            ),
            vec!["a cat nap", "the cat sat"]
        );
    }
}
