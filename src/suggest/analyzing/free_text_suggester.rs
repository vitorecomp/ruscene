//! Free-text n-gram suggester, Lucene's `suggest.analyzing.FreeTextSuggester`.
//!
//! Instead of a hand-written dictionary, the suggester learns an n-gram
//! language model from example phrases: each suggestion is analyzed, a
//! [`ShingleFilter`] joins neighbouring tokens into 1- to `grams`-token
//! n-grams, and every distinct n-gram is counted. The counts live in a weighted
//! [`Fst`], so the model is compact and a lookup is one prefix walk plus a
//! best-first completion search.
//!
//! A query is analyzed the same way; the text accumulates a "last n-gram" of
//! each size, and the lookup walks the model from the longest n-gram down,
//! backing off (multiplying the score by [`ALPHA`]) whenever a longer n-gram was
//! never seen. It is a port of Lucene's `FreeTextSuggester`.
//!
//! ## Divergences from Lucene
//!
//! Lucene builds a throwaway index and reads the n-gram counts back through its
//! `TermsEnum`. This port counts the n-grams as it analyzes the suggestions —
//! the same counts, in memory — because a suggester's dictionary is small and
//! the intermediate index never escapes [`build`](FreeTextSuggester::build).
//! The completion search enumerates the separator-free completions and keeps
//! the best, rather than Lucene's bounded queue; the results are the same.
//!
//! A query that starts with a dropped word leaves a leading filler, whose
//! context is the empty n-gram. Lucene dereferences the missing output and
//! throws a `NullPointerException`; this port skips that model and backs off
//! instead, so the query still answers.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use crate::analysis::{Analyzer, ShingleFilter, Token};
use crate::codecs::codec_util::{check_header, write_header};
use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::util::IntsRef;
use crate::util::fst::{Fst, FstCompiler, PositiveIntOutputs, prefix_node};

use crate::suggest::{Lookup, LookupResult};

/// The n-gram size used when none is given: a bigram model.
pub const DEFAULT_GRAMS: usize = 2;

/// The backoff weight applied when a longer n-gram was never seen, Lucene's
/// `ALPHA`.
pub const ALPHA: f64 = 0.4;

/// The byte joining the tokens of one n-gram. It is the ASCII record separator,
/// which ordinary text never contains.
pub const DEFAULT_SEPARATOR: u8 = 0x1e;

/// The codec name stored in a serialized model.
const CODEC_NAME: &str = "FreeTextSuggester";

/// The original on-disk version, Lucene's `VERSION_START`.
const VERSION_START: i32 = 0;

/// An analyzer with a [`ShingleFilter`] appended, Lucene's private
/// `addShingles` wrapper.
#[derive(Clone, Debug)]
struct ShingleAnalyzer {
    inner: Box<dyn Analyzer>,
    shingles: ShingleFilter,
}

impl Analyzer for ShingleAnalyzer {
    fn analyze(&self, field: &str, text: &str) -> Vec<Token> {
        self.analyze_with_end(field, text).0
    }

    fn analyze_with_end(&self, field: &str, text: &str) -> (Vec<Token>, i32) {
        let (tokens, end) = self.inner.analyze_with_end(field, text);
        // The trailing fillers land at the end of the analyzed text, which is
        // where Lucene's `end()`-time offset points.
        self.shingles.filter_with_end(tokens, end, text.len())
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// An n-gram language-model suggester built from example phrases.
///
/// Mirrors Lucene's `FreeTextSuggester`: [`build`](Self::build) learns the
/// model from a corpus of surface forms, and [`lookup`](Self::lookup) completes
/// a query by backing off from longer to shorter n-grams.
pub struct FreeTextSuggester {
    fst: Option<Fst<i64>>,
    index_analyzer: Box<dyn Analyzer>,
    query_analyzer: Box<dyn Analyzer>,
    grams: usize,
    separator: u8,
    tot_tokens: i64,
    count: i64,
}

impl fmt::Debug for FreeTextSuggester {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FreeTextSuggester")
            .field("grams", &self.grams)
            .field("separator", &self.separator)
            .field("count", &self.count)
            .field("tot_tokens", &self.tot_tokens)
            .field("nodes", &self.fst.as_ref().map_or(0, Fst::node_count))
            .finish()
    }
}

impl FreeTextSuggester {
    /// Creates a suggester using `analyzer` for both indexing and lookup, with
    /// Lucene's default bigram model and separator.
    pub fn new(analyzer: Box<dyn Analyzer>) -> Self {
        FreeTextSuggester::with_analyzers(analyzer.clone(), analyzer, DEFAULT_GRAMS)
            .expect("default grams and separator are valid")
    }

    /// Creates a suggester with an index-time and a query-time analyzer and the
    /// default bigram model.
    pub fn with_analyzers(
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        grams: usize,
    ) -> Result<Self> {
        FreeTextSuggester::with_separator(index_analyzer, query_analyzer, grams, DEFAULT_SEPARATOR)
    }

    /// Creates a suggester with an explicit model size and separator.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `grams` is zero or `separator` is
    /// not a 7-bit-clean ASCII byte, as Lucene's constructor rejects them.
    pub fn with_separator(
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        grams: usize,
        separator: u8,
    ) -> Result<Self> {
        if grams < 1 {
            return Err(Error::illegal_argument("grams must be >= 1"));
        }
        if separator & 0x80 != 0 {
            return Err(Error::illegal_argument(
                "separator must be a simple ascii character",
            ));
        }
        let (index_analyzer, query_analyzer) = if grams == 1 {
            (index_analyzer, query_analyzer)
        } else {
            let shingles =
                ShingleFilter::new(2, grams).with_separator(char::from(separator).to_string());
            (
                Box::new(ShingleAnalyzer {
                    inner: index_analyzer,
                    shingles: shingles.clone(),
                }) as Box<dyn Analyzer>,
                Box::new(ShingleAnalyzer {
                    inner: query_analyzer,
                    shingles,
                }) as Box<dyn Analyzer>,
            )
        };
        Ok(FreeTextSuggester {
            fst: None,
            index_analyzer,
            query_analyzer,
            grams,
            separator,
            tot_tokens: 0,
            count: 0,
        })
    }

    /// The model size, in tokens.
    pub fn grams(&self) -> usize {
        self.grams
    }

    /// The byte joining the tokens of an n-gram.
    pub fn separator(&self) -> u8 {
        self.separator
    }

    /// Learns the model from `suggestions`, replacing any previous one.
    ///
    /// The suggestions' own weights are ignored: the popularity of an n-gram is
    /// how often it occurs across the corpus.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when there are no suggestions, or when
    /// a produced token contains the separator byte (which would make the n-gram
    /// size ambiguous).
    pub fn build<I, S>(&mut self, suggestions: I) -> Result<()>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let separator = self.separator;
        let mut counts: BTreeMap<Vec<u8>, i64> = BTreeMap::new();
        let mut count = 0i64;
        let mut saw_any = false;
        for suggestion in suggestions {
            count += 1;
            let tokens = self.index_analyzer.analyze("", suggestion.as_ref());
            for token in &tokens {
                let bytes = token.term.as_bytes();
                if bytes.is_empty() {
                    continue;
                }
                saw_any = true;
                if count_grams(bytes, separator) > self.grams {
                    return Err(Error::illegal_argument(format!(
                        "tokens must not contain the separator byte; got token={}",
                        token.term
                    )));
                }
                *counts.entry(bytes.to_vec()).or_insert(0) += 1;
            }
        }
        if !saw_any {
            return Err(Error::illegal_argument("need at least one suggestion"));
        }

        // Unigrams carry the token total the scores are normalized against.
        self.tot_tokens = counts
            .iter()
            .filter(|(term, _)| count_grams(term, self.separator) == 1)
            .map(|(_, count)| *count)
            .sum();

        let mut compiler = FstCompiler::new(Arc::new(PositiveIntOutputs::new()));
        for (term, count) in &counts {
            let labels: Vec<i32> = term.iter().map(|&byte| i32::from(byte)).collect();
            compiler.add(&IntsRef::new(labels), encode_weight(*count))?;
        }
        self.fst = Some(compiler.compile()?);
        self.count = count;
        Ok(())
    }

    /// The number of suggestions the model was built from.
    pub fn entry_count(&self) -> i64 {
        self.count
    }

    /// The total number of unigram tokens seen while building.
    pub fn total_tokens(&self) -> i64 {
        self.tot_tokens
    }

    /// Writes the model to `out`.
    ///
    /// # Errors
    ///
    /// Returns an error when the suggester has not been built yet.
    pub fn store(&self, out: &mut dyn DataOutput) -> Result<()> {
        let Some(fst) = &self.fst else {
            return Err(Error::Other(
                "FreeTextSuggester.store called before build".to_string(),
            ));
        };
        write_header(out, CODEC_NAME, VERSION_START)?;
        out.write_vlong(self.count)?;
        out.write_byte(self.separator)?;
        out.write_vint(self.grams as i32)?;
        out.write_vlong(self.tot_tokens)?;
        fst.write_to(out)
    }

    /// Reads a model written by [`store`](Self::store) into this suggester,
    /// which must already carry the same analyzers, model size and separator.
    ///
    /// # Errors
    ///
    /// Returns an error when the stream is not a free-text model, when its
    /// separator or model size differs from this suggester's, or when it is
    /// corrupt.
    pub fn load(&mut self, input: &mut dyn DataInput) -> Result<()> {
        check_header(input, CODEC_NAME, VERSION_START, VERSION_START)?;
        let count = input.read_vlong()?;
        if count < 0 {
            return Err(Error::corrupt(format!(
                "negative suggestion count: {count}"
            )));
        }
        let separator = input.read_byte()?;
        if separator != self.separator {
            return Err(Error::Other(format!(
                "separator={} is incorrect: original model was built with separator={separator}",
                self.separator
            )));
        }
        let grams = input.read_vint()?;
        if grams < 0 || grams as usize != self.grams {
            return Err(Error::Other(format!(
                "grams={} is incorrect: original model was built with grams={grams}",
                self.grams
            )));
        }
        let tot_tokens = input.read_vlong()?;
        let fst = Fst::read_from(input, Arc::new(PositiveIntOutputs::new()))?;
        self.fst = Some(fst);
        self.count = count;
        self.tot_tokens = tot_tokens;
        Ok(())
    }

    /// Looks up `num` suggestions for `key`, best first.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when no analyzer token survives, or
    /// when a token's separator count disagrees with its n-gram size.
    pub fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        let Some(fst) = &self.fst else {
            return Err(Error::Other(
                "FreeTextSuggester.lookup called before build".to_string(),
            ));
        };
        if num == 0 {
            return Ok(Vec::new());
        }

        let (tokens, end_increment) = self.query_analyzer.analyze_with_end("", key);
        let mut last_tokens: Vec<Option<Vec<u8>>> = vec![None; self.grams];
        let mut max_end_offset: i64 = -1;
        let mut saw_real_token = false;
        for token in &tokens {
            let bytes = token.term.as_bytes();
            saw_real_token |= !bytes.is_empty();
            let gram_count = token.position_length.max(1) as usize;
            if gram_count > self.grams {
                return Err(Error::illegal_argument(format!(
                    "token {} has n-gram size {gram_count}, above the model's {}",
                    token.term, self.grams
                )));
            }
            if count_grams(bytes, self.separator) != gram_count {
                return Err(Error::illegal_argument(format!(
                    "tokens must not contain the separator byte; got token={} but n-gram size={gram_count}",
                    token.term
                )));
            }
            max_end_offset = max_end_offset.max(token.end_offset as i64);
            last_tokens[gram_count - 1] = Some(bytes.to_vec());
        }
        if !saw_real_token {
            return Err(Error::illegal_argument(
                "no tokens produced by analyzer, or the only tokens were empty strings",
            ));
        }

        // The analyzer's `end()`-time offset is the end of the whole query, so a
        // query that ended in whitespace or dropped words fills the whole chain
        // of last tokens and predicts the next gram.
        let last_token_ended = (key.len() as i64) > max_end_offset || end_increment > 0;
        if last_token_ended {
            for i in (1..self.grams).rev() {
                if let Some(token) = &last_tokens[i - 1] {
                    let mut upgraded = token.clone();
                    upgraded.push(self.separator);
                    last_tokens[i] = Some(upgraded);
                }
            }
            last_tokens[0] = Some(Vec::new());
        }

        let mut backoff = 1.0f64;
        let mut results: Vec<LookupResult> = Vec::new();
        let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();

        for gram in (0..self.grams).rev() {
            let Some(token) = last_tokens[gram].clone() else {
                continue;
            };
            // A unigram prediction from an empty query is meaningless.
            if token.is_empty() && !key.is_empty() {
                continue;
            }
            if end_increment > 0 && gram as i32 <= end_increment {
                // Only holes are left; Lucene's `ShingleFilter` never emits an
                // "only hole" n-gram, so there is nothing to predict.
                break;
            }

            let labels: Vec<i32> = token.iter().map(|&byte| i32::from(byte)).collect();
            let Some((node, prefix_output)) = prefix_node(fst, &labels) else {
                backoff *= ALPHA;
                continue;
            };

            // The denominator is the count of the context: the n-gram that is
            // `token` minus its last fragment, or every token for a unigram.
            let mut context_count = Some(self.tot_tokens);
            for i in (0..token.len()).rev() {
                if token[i] == self.separator {
                    let context_labels: Vec<i32> =
                        token[..i].iter().map(|&byte| i32::from(byte)).collect();
                    context_count = fst.get(&IntsRef::new(context_labels))?.map(decode_weight);
                    break;
                }
            }
            // A shingle that begins with a filler names a context the model
            // never stored — Lucene dereferences the missing output and crashes
            // with a null pointer. Skip that model instead of panicking.
            let Some(context_count) = context_count else {
                backoff *= ALPHA;
                continue;
            };

            // Completions must stay inside the current model, so they never
            // cross a separator; the best `num` are taken, as Lucene's search
            // keeps its queue bounded.
            let mut completions = Vec::new();
            collect_completions(
                fst,
                node,
                prefix_output,
                &mut Vec::new(),
                self.separator,
                &mut completions,
            );
            completions
                .sort_by(|left, right| left.1.cmp(&right.1).then_with(|| left.0.cmp(&right.0)));

            let mut accepted: Vec<(Vec<u8>, i64)> = Vec::new();
            for (suffix, output) in completions {
                let mut completed = token.clone();
                completed.extend_from_slice(&suffix);
                if !seen.contains(&last_fragment(&completed, self.separator)) {
                    accepted.push((completed, output));
                    if accepted.len() == num {
                        break;
                    }
                }
            }

            for (completed, output) in accepted {
                let last_token = last_fragment(&completed, self.separator);
                if seen.contains(&last_token) {
                    continue;
                }
                seen.insert(last_token);
                let score = (i64::MAX as f64 * backoff * (decode_weight(output) as f64)
                    / context_count as f64) as i64;
                results.push(LookupResult {
                    key: String::from_utf8_lossy(&completed).into_owned(),
                    weight: score,
                });
            }
            backoff *= ALPHA;
        }

        results.sort_by(|left, right| {
            right
                .weight
                .cmp(&left.weight)
                .then_with(|| left.key.cmp(&right.key))
        });
        results.truncate(num);
        Ok(results)
    }
}

impl Lookup for FreeTextSuggester {
    fn count(&self) -> usize {
        self.count.max(0) as usize
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        FreeTextSuggester::lookup(self, key, num)
    }
}

/// The number of tokens in the n-gram `term`: one plus its separator bytes.
fn count_grams(term: &[u8], separator: u8) -> usize {
    1 + term.iter().filter(|&&byte| byte == separator).count()
}

/// The bytes of `token` after its last separator, or all of it when it has none.
fn last_fragment(token: &[u8], separator: u8) -> Vec<u8> {
    match token.iter().rposition(|&byte| byte == separator) {
        Some(index) => token[index + 1..].to_vec(),
        None => token.to_vec(),
    }
}

/// A count encoded as an FST cost, so larger counts sort first. Lucene's
/// `encodeWeight`.
fn encode_weight(count: i64) -> i64 {
    i64::MAX - count
}

/// A cost decoded back into a count. Lucene's `decodeWeight` truncates to 32
/// bits before widening again; the quirk is reproduced.
fn decode_weight(output: i64) -> i64 {
    (i64::MAX - output) as i32 as i64
}

/// Collects every separator-free completion below `node`, depth first.
///
/// `accumulated` is the output carried to `node`; each completion's output is
/// the total along its path, as Lucene's additive relation computes it.
fn collect_completions(
    fst: &Fst<i64>,
    node: usize,
    accumulated: i64,
    suffix: &mut Vec<u8>,
    separator: u8,
    out: &mut Vec<(Vec<u8>, i64)>,
) {
    let outputs = fst.outputs();
    if fst.node_is_terminal(node) {
        out.push((
            suffix.clone(),
            outputs.add(&accumulated, fst.node_final_output(node)),
        ));
    }
    for arc in fst.node_arcs(node) {
        let label = arc.label;
        if label < 0 || label as u8 == separator {
            continue;
        }
        suffix.push(label as u8);
        let child = outputs.add(&accumulated, &arc.output);
        collect_completions(fst, arc.target, child, suffix, separator, out);
        suffix.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{SimpleAnalyzer, StopAnalyzer, WhitespaceAnalyzer};
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    /// A suggester over `SimpleAnalyzer`, built from `suggestions`.
    fn simple(grams: usize, suggestions: &[&str]) -> FreeTextSuggester {
        let mut suggester = FreeTextSuggester::with_analyzers(
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            grams,
        )
        .unwrap();
        suggester.build(suggestions.iter()).unwrap();
        suggester
    }

    fn keys(results: &[LookupResult]) -> Vec<&str> {
        results.iter().map(|result| result.key.as_str()).collect()
    }

    #[test]
    fn a_bigram_model_completes_the_next_word() {
        let suggester = simple(2, &["foo bar", "foo baz", "foo qux"]);
        let results = suggester.lookup("foo ", 10).unwrap();
        // The trailing space makes the model predict what follows "foo".
        assert_eq!(
            keys(&results),
            ["foo\u{1e}bar", "foo\u{1e}baz", "foo\u{1e}qux"]
        );
        assert_eq!(suggester.entry_count(), 3);
        // Unigram counts: foo appears three times, and each tail once.
        assert_eq!(suggester.total_tokens(), 6);
    }

    #[test]
    fn weights_are_the_ngram_count_over_the_context_count() {
        // "a" occurs twice, once before "b" and once before "c", so
        // totTokens is 4 and the context "a" is 2. A bigram seen once scores
        // (2^63) * 1 / 2 = 2^62, the value Lucene's arithmetic produces too.
        let suggester = simple(2, &["a b", "a c"]);
        let results = suggester.lookup("a ", 10).unwrap();
        assert_eq!(keys(&results), ["a\u{1e}b", "a\u{1e}c"]);
        assert_eq!(results[0].weight, 4611686018427387904);
        assert_eq!(results[1].weight, 4611686018427387904);
    }

    #[test]
    fn a_phrase_seen_twice_outranks_a_one_off() {
        let suggester = simple(2, &["the cat", "the cat", "the dog"]);
        let results = suggester.lookup("the ", 10).unwrap();
        assert_eq!(keys(&results), ["the\u{1e}cat", "the\u{1e}dog"]);
        assert!(results[0].weight > results[1].weight);
    }

    #[test]
    fn no_match_yields_no_suggestions() {
        let suggester = simple(2, &["foo bar", "foo baz"]);
        assert!(suggester.lookup("zzz", 10).unwrap().is_empty());
    }

    #[test]
    fn a_unigram_model_needs_no_shingling() {
        let suggester = simple(1, &["foo", "foo", "bar"]);
        let results = suggester.lookup("fo", 10).unwrap();
        assert_eq!(keys(&results), ["foo"]);
        assert_eq!(suggester.total_tokens(), 3);
    }

    #[test]
    fn a_custom_separator_appears_in_the_keys() {
        let mut suggester = FreeTextSuggester::with_separator(
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            2,
            b' ',
        )
        .unwrap();
        suggester.build(["foo bar"].iter()).unwrap();
        let results = suggester.lookup("foo ", 10).unwrap();
        assert_eq!(keys(&results), ["foo bar"]);
    }

    #[test]
    fn results_are_truncated_to_the_requested_count() {
        let suggester = simple(2, &["foo aa", "foo bb", "foo cc", "foo dd"]);
        let results = suggester.lookup("foo ", 2).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(keys(&results), ["foo\u{1e}aa", "foo\u{1e}bb"]);
    }

    #[test]
    fn a_trigram_query_backs_off_to_the_bigram_model() {
        // "bar" was never followed by anything in the corpus, so the trigram
        // model misses and the score carries the ALPHA backoff.
        let suggester = simple(3, &["foo bar baz", "foo bar qux"]);
        let results = suggester.lookup("foo bar ", 10).unwrap();
        assert_eq!(
            keys(&results),
            ["foo\u{1e}bar\u{1e}baz", "foo\u{1e}bar\u{1e}qux"]
        );
    }

    #[test]
    fn a_model_survives_a_store_and_load() {
        let suggester = simple(2, &["foo bar", "foo baz", "foo qux"]);
        let before = suggester.lookup("foo ", 10).unwrap();

        let mut out = ByteArrayDataOutput::new();
        suggester.store(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let mut restored = FreeTextSuggester::with_analyzers(
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            2,
        )
        .unwrap();
        restored.load(&mut input).unwrap();
        assert_eq!(restored.entry_count(), suggester.entry_count());
        assert_eq!(restored.total_tokens(), suggester.total_tokens());
        assert_eq!(restored.lookup("foo ", 10).unwrap(), before);
    }

    #[test]
    fn load_rejects_a_mismatched_separator() {
        let suggester = simple(2, &["foo bar"]);
        let mut out = ByteArrayDataOutput::new();
        suggester.store(&mut out).unwrap();

        let mut other = FreeTextSuggester::with_separator(
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            2,
            b' ',
        )
        .unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert!(other.load(&mut input).is_err());
    }

    #[test]
    fn construction_rejects_bad_parameters() {
        let analyzer = || Box::new(SimpleAnalyzer::new()) as Box<dyn Analyzer>;
        assert!(FreeTextSuggester::with_separator(analyzer(), analyzer(), 0, 0x1e).is_err());
        // A separator with the high bit set would break UTF-8 keys.
        assert!(FreeTextSuggester::with_separator(analyzer(), analyzer(), 2, 0x80).is_err());
    }

    #[test]
    fn build_rejects_an_empty_corpus() {
        let mut suggester = FreeTextSuggester::new(Box::new(SimpleAnalyzer::new()));
        let empty: [&str; 0] = [];
        assert!(suggester.build(empty).is_err());
    }

    #[test]
    fn build_rejects_a_token_holding_the_separator() {
        // A whitespace analyzer keeps the record-separator byte inside a token,
        // which would make the n-gram size ambiguous.
        let mut suggester = FreeTextSuggester::with_analyzers(
            Box::new(WhitespaceAnalyzer::new()),
            Box::new(WhitespaceAnalyzer::new()),
            1,
        )
        .unwrap();
        assert!(suggester.build(["a\u{1e}b"].iter()).is_err());
    }

    #[test]
    fn lookup_and_store_before_build_are_errors() {
        let suggester = FreeTextSuggester::new(Box::new(SimpleAnalyzer::new()));
        assert!(suggester.lookup("foo", 5).is_err());
        let mut out = ByteArrayDataOutput::new();
        assert!(suggester.store(&mut out).is_err());
    }

    #[test]
    fn a_query_with_a_leading_hole_still_answers() {
        // "the" is dropped before "cat", leaving a leading filler whose empty
        // context Lucene cannot resolve (it throws); the port skips it.
        let mut suggester = FreeTextSuggester::with_analyzers(
            Box::new(StopAnalyzer::english()),
            Box::new(StopAnalyzer::english()),
            2,
        )
        .unwrap();
        suggester.build(["the cat dog", "cat dog"].iter()).unwrap();
        let results = suggester.lookup("the cat", 10).unwrap();
        assert!(results.iter().any(|result| result.key.contains("cat")));
    }

    #[test]
    fn the_lookup_trait_reports_the_entry_count() {
        let suggester = simple(2, &["foo bar", "foo baz"]);
        assert_eq!(Lookup::count(&suggester), 2);
        let debugged = format!("{suggester:?}");
        assert!(debugged.contains("FreeTextSuggester"));
        assert!(debugged.contains("grams: 2"));
    }
}
