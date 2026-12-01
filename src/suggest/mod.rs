//! Suggesters, Lucene's `org.apache.lucene.search.suggest`.
//!
//! A [`Lookup`] maps a query key to ranked suggestions. This port provides the
//! weighted-completion suggester [`WFSTCompletionLookup`], which stores
//! `(surface, weight)` pairs in a weighted [`Fst`] and answers prefix queries
//! with the highest-weight completions, mirroring Lucene's
//! `WFSTCompletionLookup`. Because an FST shares suffixes as well as prefixes,
//! a large dictionary stays compact, which is why Lucene builds its suggesters
//! on one. The bucket-based [`FSTCompletionLookup`] and the ternary-search-tree
//! [`TSTLookup`] are the other two in-memory suggesters.

pub mod analyzing;
pub mod document_dictionary;
pub mod file_dictionary;
pub mod input;
pub mod tst;

pub use analyzing::{
    ALPHA, AnalyzingSuggester, DEFAULT_GRAMS, DEFAULT_SEPARATOR, EXACT_FIRST, FreeTextSuggester,
    PRESERVE_SEP, Path, SuggestStopFilter, intersect_prefix_paths, replace_sep,
};
pub use document_dictionary::DocumentDictionary;
pub use file_dictionary::{DEFAULT_FIELD_DELIMITER, Dictionary, FileDictionary};
pub use input::{
    BufferedInputIterator, EmptyInputIterator, InputEntry, InputIterator, InputIteratorWrapper,
    SortedInputIterator, UnsortedInputIterator,
};
pub use tst::TSTLookup;

use std::fmt;
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::util::IntsRef;
use crate::util::LevenshteinAutomata;
use crate::util::automaton::MAX_SUPPORTED_EDITS;
use crate::util::fst::{Fst, FstCompiler, FstEnum, PositiveIntOutputs};

/// One completion a [`Lookup`] returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookupResult {
    /// The suggested surface form.
    pub key: String,
    /// The suggestion's weight; higher means more popular.
    pub weight: i64,
}

/// Ranks suggestions for a query key.
///
/// Lucene's abstract `Lookup`. An implementation is built from a dictionary of
/// `(surface, weight)` pairs and answers [`lookup`](Lookup::lookup) queries
/// against it.
pub trait Lookup: fmt::Debug + Send + Sync {
    /// The number of suggestions in the dictionary.
    fn count(&self) -> usize;

    /// The `num` best suggestions for `key`, best first.
    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>>;
}

/// Encodes a surface form as the integer label sequence an FST expects.
fn to_ints(surface: &str) -> IntsRef {
    IntsRef::new(surface.bytes().map(i32::from).collect())
}

/// Decodes an FST key back into a surface form.
fn from_ints(key: &IntsRef) -> String {
    let bytes: Vec<u8> = key.as_slice().iter().map(|&label| label as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether the labels in `key` begin with the labels in `prefix`.
fn starts_with(key: &[i32], prefix: &[i32]) -> bool {
    key.len() >= prefix.len() && key[..prefix.len()] == *prefix
}

/// A weighted-completion suggester over a weighted FST.
///
/// Mirrors Lucene's `WFSTCompletionLookup`: each surface form is a key in an
/// [`Fst`] carrying a positive-integer output, its weight. [`lookup`] finds the
/// FST position for the query prefix and returns the completions with the
/// greatest weights.
///
/// [`lookup`]: WFSTCompletionLookup::lookup
#[derive(Default)]
pub struct WFSTCompletionLookup {
    fst: Option<Fst<i64>>,
    count: usize,
}

impl fmt::Debug for WFSTCompletionLookup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WFSTCompletionLookup")
            .field("count", &self.count)
            .field("nodes", &self.fst.as_ref().map_or(0, Fst::node_count))
            .finish()
    }
}

impl WFSTCompletionLookup {
    /// Creates an empty suggester.
    pub fn new() -> Self {
        WFSTCompletionLookup {
            fst: None,
            count: 0,
        }
    }

    /// Builds the suggester from `entries`, replacing any previous dictionary.
    ///
    /// Entries may arrive in any order; they are sorted by surface form before
    /// being added to the FST. Duplicate surface forms are rejected, as Lucene's
    /// suggesters do.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, i64)>,
    {
        let mut entries: Vec<(String, i64)> = entries.into_iter().collect();
        entries.sort_by(|left, right| left.0.cmp(&right.0));

        let mut compiler = FstCompiler::new(Arc::new(PositiveIntOutputs::new()));
        let mut previous: Option<&str> = None;
        for (surface, weight) in &entries {
            if previous == Some(surface.as_str()) {
                return Err(Error::illegal_argument(format!(
                    "duplicate suggestion surface: {surface}"
                )));
            }
            previous = Some(surface.as_str());
            compiler.add(&to_ints(surface), *weight)?;
        }

        self.count = entries.len();
        self.fst = if entries.is_empty() {
            None
        } else {
            Some(compiler.compile()?)
        };
        Ok(())
    }

    /// Builds a suggester from `(surface, weight)` string pairs.
    pub fn from_pairs(pairs: &[(&str, i64)]) -> Result<Self> {
        let mut lookup = WFSTCompletionLookup::new();
        lookup.build(
            pairs
                .iter()
                .map(|(surface, weight)| ((*surface).to_string(), *weight)),
        )?;
        Ok(lookup)
    }

    /// Writes the suggester to `out`.
    pub fn store(&self, out: &mut dyn DataOutput) -> Result<()> {
        match &self.fst {
            Some(fst) => {
                out.write_byte(1)?;
                out.write_vint(self.count as i32)?;
                fst.write_to(out)
            }
            None => out.write_byte(0),
        }
    }

    /// Reads a suggester written by [`store`](Self::store).
    pub fn load(input: &mut dyn DataInput) -> Result<Self> {
        match input.read_byte()? {
            0 => Ok(WFSTCompletionLookup::new()),
            1 => {
                let count = input.read_vint()?;
                if count < 0 {
                    return Err(Error::corrupt(format!(
                        "negative suggestion count: {count}"
                    )));
                }
                let fst = Fst::read_from(input, Arc::new(PositiveIntOutputs::new()))?;
                Ok(WFSTCompletionLookup {
                    fst: Some(fst),
                    count: count as usize,
                })
            }
            marker => Err(Error::corrupt(format!(
                "invalid suggester marker: {marker}"
            ))),
        }
    }
}

impl Lookup for WFSTCompletionLookup {
    fn count(&self) -> usize {
        self.count
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        let Some(fst) = &self.fst else {
            return Ok(Vec::new());
        };
        if num == 0 {
            return Ok(Vec::new());
        }

        // Every key that starts with `key` is contiguous and starts at the first
        // key >= `key`, so the guided seek plus a forward scan visits exactly the
        // matching completions.
        let prefix = to_ints(key);
        let mut results = Vec::new();
        let mut iter = FstEnum::new(fst);
        let mut entry = iter.seek_ceil(&prefix)?;
        while let Some((candidate, weight)) = entry {
            if !starts_with(candidate.as_slice(), prefix.as_slice()) {
                break;
            }
            results.push(LookupResult {
                key: from_ints(&candidate),
                weight,
            });
            entry = iter.next()?;
        }

        // Highest weight first, ties broken by surface form for determinism.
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

/// A fuzzy-completion suggester over a weighted FST.
///
/// Mirrors Lucene's `FuzzySuggester`: a query's leading
/// [`prefix_length`](FuzzySuggester::with_prefix_length) characters must match
/// exactly, while the remainder may differ from the query by up to
/// [`max_edits`](FuzzySuggester::with_max_edits) edits — an insert, a delete, a
/// substitution or an adjacent transposition. Queries shorter than
/// [`min_fuzzy_length`](FuzzySuggester::with_min_fuzzy_length) characters fall
/// back to exact prefix completion, so short queries never fan out.
///
/// Like Lucene's default, the prefix is one character, the fuzzy budget two
/// edits, and short queries are those below three characters. The
/// [`max_edits`](FuzzySuggester::with_max_edits) ceiling is
/// [`MAX_SUPPORTED_EDITS`].
pub struct FuzzySuggester {
    lookup: WFSTCompletionLookup,
    max_edits: u8,
    prefix_length: usize,
    min_fuzzy_length: usize,
}

impl fmt::Debug for FuzzySuggester {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FuzzySuggester")
            .field("count", &self.lookup.count)
            .field("max_edits", &self.max_edits)
            .field("prefix_length", &self.prefix_length)
            .field("min_fuzzy_length", &self.min_fuzzy_length)
            .finish()
    }
}

impl Default for FuzzySuggester {
    fn default() -> Self {
        FuzzySuggester {
            lookup: WFSTCompletionLookup::new(),
            max_edits: MAX_SUPPORTED_EDITS,
            prefix_length: 1,
            min_fuzzy_length: 3,
        }
    }
}

impl FuzzySuggester {
    /// Creates an empty fuzzy suggester with Lucene's default settings.
    pub fn new() -> Self {
        FuzzySuggester::default()
    }

    /// Sets the maximum number of edits a fuzzy match may have.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `edits` exceeds
    /// [`MAX_SUPPORTED_EDITS`].
    pub fn with_max_edits(mut self, edits: u8) -> Result<Self> {
        if edits > MAX_SUPPORTED_EDITS {
            return Err(Error::illegal_argument(format!(
                "max_edits must be at most {MAX_SUPPORTED_EDITS}, got {edits}"
            )));
        }
        self.max_edits = edits;
        Ok(self)
    }

    /// Sets how many leading query characters must match exactly.
    pub fn with_prefix_length(mut self, length: usize) -> Self {
        self.prefix_length = length;
        self
    }

    /// Sets the shortest query, in characters, that is matched fuzzily.
    ///
    /// Shorter queries are completed by exact prefix only.
    pub fn with_min_fuzzy_length(mut self, length: usize) -> Self {
        self.min_fuzzy_length = length;
        self
    }

    /// The configured edit budget.
    pub fn max_edits(&self) -> u8 {
        self.max_edits
    }

    /// The number of leading characters matched exactly.
    pub fn prefix_length(&self) -> usize {
        self.prefix_length
    }

    /// The shortest fuzzily matched query length, in characters.
    pub fn min_fuzzy_length(&self) -> usize {
        self.min_fuzzy_length
    }

    /// Builds the suggester from `(surface, weight)` pairs, replacing any
    /// previous dictionary.
    ///
    /// # Errors
    ///
    /// Fails when two entries share a surface form, as
    /// [`WFSTCompletionLookup::build`] does.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, i64)>,
    {
        self.lookup.build(entries)
    }

    /// Builds a fuzzy suggester with default settings from string pairs.
    pub fn from_pairs(pairs: &[(&str, i64)]) -> Result<Self> {
        let mut suggester = FuzzySuggester::new();
        suggester.build(
            pairs
                .iter()
                .map(|(surface, weight)| ((*surface).to_string(), *weight)),
        )?;
        Ok(suggester)
    }

    /// Writes the suggester to `out`.
    pub fn store(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_byte(self.max_edits)?;
        out.write_vint(self.prefix_length as i32)?;
        out.write_vint(self.min_fuzzy_length as i32)?;
        self.lookup.store(out)
    }

    /// Reads a suggester written by [`store`](Self::store).
    pub fn load(input: &mut dyn DataInput) -> Result<Self> {
        let max_edits = input.read_byte()?;
        if max_edits > MAX_SUPPORTED_EDITS {
            return Err(Error::corrupt(format!(
                "stored max_edits {max_edits} exceeds {MAX_SUPPORTED_EDITS}"
            )));
        }
        let prefix_length = input.read_vint()?;
        let min_fuzzy_length = input.read_vint()?;
        if prefix_length < 0 || min_fuzzy_length < 0 {
            return Err(Error::corrupt(format!(
                "negative fuzzy suggester length: prefix_length={prefix_length}, min_fuzzy_length={min_fuzzy_length}"
            )));
        }
        Ok(FuzzySuggester {
            lookup: WFSTCompletionLookup::load(input)?,
            max_edits,
            prefix_length: prefix_length as usize,
            min_fuzzy_length: min_fuzzy_length as usize,
        })
    }
}

impl Lookup for FuzzySuggester {
    fn count(&self) -> usize {
        self.lookup.count
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        if num == 0 {
            return Ok(Vec::new());
        }
        let characters: Vec<char> = key.chars().collect();
        // Short queries are not fuzzed; they complete by exact prefix only.
        if characters.len() < self.min_fuzzy_length {
            return self.lookup.lookup(key, num);
        }
        let Some(fst) = &self.lookup.fst else {
            return Ok(Vec::new());
        };

        let prefix_length = self.prefix_length.min(characters.len());
        let prefix: String = characters[..prefix_length].iter().collect();
        let remainder: String = characters[prefix_length..].iter().collect();
        let automaton = LevenshteinAutomata::new(&remainder, self.max_edits)?;
        let prefix = to_ints(&prefix);

        // Every matching key begins with the exact prefix, so — keys being
        // sorted — the guided seek lands on the first candidate and the scan
        // stops at the first key past the prefix block.
        let mut results = Vec::new();
        let mut iter = FstEnum::new(fst);
        let mut entry = iter.seek_ceil(&prefix)?;
        while let Some((candidate, weight)) = entry {
            if !starts_with(candidate.as_slice(), prefix.as_slice()) {
                break;
            }
            let surface = from_ints(&candidate);
            let candidate_remainder: String = surface.chars().skip(prefix_length).collect();
            if automaton.matches(&candidate_remainder) {
                results.push(LookupResult {
                    key: surface,
                    weight,
                });
            }
            entry = iter.next()?;
        }

        // Highest weight first, ties broken by surface form for determinism.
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

/// One completion an [`FSTCompletion`] returned.
///
/// The `bucket` is the discretized weight the suggestion fell into; a higher
/// bucket means a more popular suggestion. Lucene's `FSTCompletion.Completion`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    /// The suggested surface form.
    pub key: String,
    /// The weight bucket the suggestion was placed in.
    pub bucket: i32,
}

/// The default number of weight buckets, Lucene's
/// `FSTCompletion.DEFAULT_BUCKETS`.
pub const DEFAULT_BUCKETS: i32 = 10;

/// Finite-state-automaton completions, Lucene's `FSTCompletion`.
///
/// Each dictionary term is stored in the automaton prefixed with the byte of
/// its weight bucket, so the root arcs are labelled with the bucket numbers.
/// A lookup descends the root arcs from the highest bucket down, collecting the
/// terms under the query prefix, which yields suggestions in descending weight
/// order without storing any weights in the automaton.
///
/// A key that exactly matches a term is promoted to the front when
/// [`exact_first`](FSTCompletion::with_flags) is set.
#[derive(Clone)]
pub struct FSTCompletion {
    fst: Option<Arc<Fst<i64>>>,
    /// The distinct buckets present, ascending.
    buckets: Vec<i32>,
    higher_weights_first: bool,
    exact_first: bool,
}

impl fmt::Debug for FSTCompletion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FSTCompletion")
            .field("buckets", &self.buckets.len())
            .field("higher_weights_first", &self.higher_weights_first)
            .field("exact_first", &self.exact_first)
            .finish()
    }
}

/// Decodes integer labels back into a UTF-8 surface form.
fn labels_to_string(labels: &[i32]) -> String {
    let bytes: Vec<u8> = labels.iter().map(|&label| label as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

impl FSTCompletion {
    /// Wraps `fst` with the given ordering options, Lucene's constructor.
    fn new(
        fst: Option<Arc<Fst<i64>>>,
        buckets: Vec<i32>,
        higher_weights_first: bool,
        exact_first: bool,
    ) -> Self {
        FSTCompletion {
            fst,
            buckets,
            higher_weights_first,
            exact_first,
        }
    }

    /// Returns a completion sharing this automaton with different options.
    fn with_flags(&self, higher_weights_first: bool, exact_first: bool) -> Self {
        FSTCompletion {
            fst: self.fst.clone(),
            buckets: self.buckets.clone(),
            higher_weights_first,
            exact_first,
        }
    }

    /// The number of buckets, Lucene's `getBucketCount`.
    pub fn bucket_count(&self) -> usize {
        self.buckets.len()
    }

    /// The bucket of `key` when it is an exact term, or `-1`, Lucene's
    /// `getBucket`.
    pub fn get_bucket(&self, key: &str) -> i32 {
        self.exact_match(key)
            .map_or(-1, |completion| completion.bucket)
    }

    /// Looks up at most `num` completions for `key`, Lucene's
    /// `lookup(CharSequence, int)`.
    pub fn lookup(&self, key: &str, num: usize) -> Vec<Completion> {
        if key.is_empty() || self.fst.is_none() || num == 0 {
            return Vec::new();
        }
        if !self.higher_weights_first {
            // Alphabetical order, ignoring the weight buckets.
            let mut all = self.collect(key, usize::MAX, false);
            all.sort_by(|left, right| left.key.cmp(&right.key));
            all.truncate(num);
            return all;
        }
        let exact = if self.exact_first {
            self.exact_match(key)
        } else {
            None
        };
        let target = if exact.is_some() { num - 1 } else { num };
        let mut results = if target == 0 {
            Vec::new()
        } else {
            self.collect(key, target, self.exact_first)
        };
        if let Some(completion) = exact {
            results.insert(0, completion);
        }
        results
    }

    /// Collects completions in descending-bucket order, Lucene's
    /// `lookupSortedByWeight` root-arc walk.
    fn collect(&self, key: &str, limit: usize, skip_exact: bool) -> Vec<Completion> {
        let Some(fst) = &self.fst else {
            return Vec::new();
        };
        let key_labels: Vec<i32> = key.bytes().map(i32::from).collect();
        let mut results = Vec::new();
        for &bucket in self.buckets.iter().rev() {
            let mut prefix = Vec::with_capacity(key_labels.len() + 1);
            prefix.push(bucket);
            prefix.extend_from_slice(&key_labels);
            let prefix_ref = IntsRef::new(prefix.clone());
            let mut iter = FstEnum::new(fst);
            let mut entry = iter.seek_ceil(&prefix_ref).ok().flatten();
            while let Some((candidate, _)) = entry {
                if !starts_with(candidate.as_slice(), &prefix) {
                    break;
                }
                let surface = labels_to_string(&candidate.as_slice()[1..]);
                if !(skip_exact && surface == key) {
                    results.push(Completion {
                        key: surface,
                        bucket,
                    });
                    if results.len() >= limit {
                        return results;
                    }
                }
                entry = iter.next().ok().flatten();
            }
        }
        results
    }

    /// The bucket of an exact match, searching the highest bucket first,
    /// Lucene's `getExactMatchStartingFromRootArc`.
    fn exact_match(&self, key: &str) -> Option<Completion> {
        let fst = self.fst.as_ref()?;
        let key_labels: Vec<i32> = key.bytes().map(i32::from).collect();
        for &bucket in self.buckets.iter().rev() {
            let mut labels = Vec::with_capacity(key_labels.len() + 1);
            labels.push(bucket);
            labels.extend_from_slice(&key_labels);
            if let Ok(Some(_)) = fst.get(&IntsRef::new(labels)) {
                return Some(Completion {
                    key: key.to_string(),
                    bucket,
                });
            }
        }
        None
    }
}

/// Builds an [`FSTCompletion`], Lucene's `FSTCompletionBuilder`.
///
/// Terms are added with a pre-computed bucket; the builder prefixes each with
/// its bucket byte and compiles the automaton once [`build`](Self::build) is
/// called.
#[derive(Debug)]
pub struct FSTCompletionBuilder {
    buckets: i32,
    entries: Vec<(Vec<u8>, i32)>,
}

impl FSTCompletionBuilder {
    /// The default number of buckets.
    pub const DEFAULT_BUCKETS: i32 = DEFAULT_BUCKETS;

    /// Creates a builder accepting `buckets` weight buckets.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] unless `buckets` is in `1..=255`.
    pub fn new(buckets: i32) -> Result<Self> {
        if !(1..=255).contains(&buckets) {
            return Err(Error::illegal_argument(format!(
                "buckets must be >= 1 and <= 255: {buckets}"
            )));
        }
        Ok(FSTCompletionBuilder {
            buckets,
            entries: Vec::new(),
        })
    }

    /// Adds `term` to the bucket `bucket`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `bucket` is outside
    /// `0..buckets`.
    pub fn add(&mut self, term: &str, bucket: i32) -> Result<()> {
        if bucket < 0 || bucket >= self.buckets {
            return Err(Error::illegal_argument(format!(
                "bucket {bucket} outside of the allowed range [0, {})",
                self.buckets
            )));
        }
        self.entries.push((term.as_bytes().to_vec(), bucket));
        Ok(())
    }

    /// Compiles the automaton, Lucene's `build`.
    pub fn build(&self) -> Result<FSTCompletion> {
        // Prefix each term with its bucket byte; sorting then orders by bucket
        // first and surface form second, exactly the automaton's key order.
        let mut keys: Vec<Vec<i32>> = self
            .entries
            .iter()
            .map(|(term, bucket)| {
                let mut key = Vec::with_capacity(term.len() + 1);
                key.push(*bucket);
                key.extend(term.iter().map(|&byte| i32::from(byte)));
                key
            })
            .collect();
        keys.sort();
        keys.dedup();

        let mut buckets: Vec<i32> = keys.iter().map(|key| key[0]).collect();
        buckets.dedup();
        if keys.is_empty() {
            return Ok(FSTCompletion::new(None, Vec::new(), true, true));
        }

        let mut compiler = FstCompiler::new(Arc::new(PositiveIntOutputs::new()));
        for key in &keys {
            // The outputs are unused; the bucket is encoded in the key itself.
            compiler.add(&IntsRef::new(key.clone()), 1)?;
        }
        let fst = compiler.compile()?;
        Ok(FSTCompletion::new(Some(Arc::new(fst)), buckets, true, true))
    }
}

/// An [`Lookup`] over an [`FSTCompletion`], Lucene's `FSTCompletionLookup`.
///
/// Unlike the raw completion, this adapter discretizes the integer weights
/// passed in [`build`](Self::build) into [`buckets`](Self::with_buckets) weight
/// buckets by sorting the entries by weight and dividing them into equal
/// ranges; the bucket, not the exact weight, is what a lookup reports.
#[derive(Debug)]
pub struct FSTCompletionLookup {
    buckets: i32,
    exact_match_first: bool,
    /// The higher-weights-first completion, Lucene's `higherWeightsCompletion`.
    higher: Option<FSTCompletion>,
    /// The alphabetical completion, Lucene's `normalCompletion`.
    normal: Option<FSTCompletion>,
    count: usize,
}

impl FSTCompletionLookup {
    /// Creates an empty lookup with Lucene's default bucket count and
    /// exact-match promotion.
    pub fn new() -> Self {
        FSTCompletionLookup::with_buckets(DEFAULT_BUCKETS, true).expect("default buckets are valid")
    }

    /// Creates an empty lookup, Lucene's constructor.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] unless `buckets` is in `1..=255`.
    pub fn with_buckets(buckets: i32, exact_match_first: bool) -> Result<Self> {
        if !(1..=255).contains(&buckets) {
            return Err(Error::illegal_argument(format!(
                "buckets must be >= 1 and <= 255: {buckets}"
            )));
        }
        Ok(FSTCompletionLookup {
            buckets,
            exact_match_first,
            higher: None,
            normal: None,
            count: 0,
        })
    }

    /// The number of buckets used when building.
    pub fn buckets(&self) -> i32 {
        self.buckets
    }

    /// Builds the lookup from `(surface, weight)` entries, Lucene's `build`.
    ///
    /// The entries are sorted by weight (ties broken by surface form) and split
    /// into `buckets` equal ranges; entries sharing a weight share a bucket.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, i64)>,
    {
        let mut entries: Vec<(String, i64)> = entries.into_iter().collect();
        entries.sort_by(|left, right| {
            left.1
                .cmp(&right.1)
                .then_with(|| left.0.as_bytes().cmp(right.0.as_bytes()))
        });

        let mut builder = FSTCompletionBuilder::new(self.buckets)?;
        let total = entries.len() as i64;
        let mut previous_score = 0i64;
        let mut previous_bucket = 0i32;
        for (line, (surface, weight)) in entries.iter().enumerate() {
            let bucket = if line > 0 && *weight == previous_score {
                previous_bucket
            } else {
                (line as i64 * i64::from(self.buckets) / total) as i32
            };
            previous_score = *weight;
            previous_bucket = bucket;
            builder.add(surface, bucket)?;
        }

        let completion = builder.build()?;
        self.higher = Some(completion.clone());
        self.normal = Some(completion.with_flags(false, self.exact_match_first));
        self.count = entries.len();
        Ok(())
    }

    /// Builds a lookup from `(surface, weight)` string pairs.
    pub fn from_pairs(pairs: &[(&str, i64)]) -> Result<Self> {
        let mut lookup = FSTCompletionLookup::new();
        lookup.build(
            pairs
                .iter()
                .map(|(surface, weight)| ((*surface).to_string(), *weight)),
        )?;
        Ok(lookup)
    }

    /// Looks up `num` completions, choosing the ordering explicitly, Lucene's
    /// `lookup(CharSequence, Set, boolean, int)`.
    pub fn lookup_with(
        &self,
        key: &str,
        num: usize,
        higher_weights_first: bool,
    ) -> Vec<LookupResult> {
        let Some(completion) = (if higher_weights_first {
            &self.higher
        } else {
            &self.normal
        }) else {
            return Vec::new();
        };
        completion
            .lookup(key, num)
            .into_iter()
            .map(|completion| LookupResult {
                key: completion.key,
                weight: i64::from(completion.bucket),
            })
            .collect()
    }

    /// The bucket of an exact term, or `None`, Lucene's `get`.
    pub fn get(&self, key: &str) -> Option<i64> {
        self.normal
            .as_ref()
            .map(|completion| completion.get_bucket(key))
            .filter(|&bucket| bucket != -1)
            .map(i64::from)
    }

    /// Writes the lookup to `out`.
    pub fn store(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vlong(self.count as i64)?;
        out.write_byte(u8::from(self.exact_match_first))?;
        match self
            .normal
            .as_ref()
            .filter(|completion| completion.fst.is_some())
        {
            Some(completion) => {
                out.write_byte(1)?;
                out.write_vint(completion.buckets.len() as i32)?;
                for &bucket in &completion.buckets {
                    out.write_byte(bucket as u8)?;
                }
                completion
                    .fst
                    .as_ref()
                    .expect("checked above")
                    .write_to(out)
            }
            None => out.write_byte(0),
        }
    }

    /// Reads a lookup written by [`store`](Self::store).
    pub fn load(input: &mut dyn DataInput) -> Result<Self> {
        let count = input.read_vlong()?;
        if count < 0 {
            return Err(Error::corrupt(format!(
                "negative suggestion count: {count}"
            )));
        }
        let exact_match_first = match input.read_byte()? {
            0 => false,
            1 => true,
            marker => {
                return Err(Error::corrupt(format!(
                    "invalid exact_match_first marker: {marker}"
                )));
            }
        };
        match input.read_byte()? {
            0 => Ok(FSTCompletionLookup {
                buckets: DEFAULT_BUCKETS,
                exact_match_first,
                higher: None,
                normal: None,
                count: count as usize,
            }),
            1 => {
                let stored = input.read_vint()?;
                if stored < 0 {
                    return Err(Error::corrupt(format!("negative bucket count: {stored}")));
                }
                let mut buckets = Vec::with_capacity(stored as usize);
                for _ in 0..stored {
                    buckets.push(i32::from(input.read_byte()?));
                }
                let fst = Fst::read_from(input, Arc::new(PositiveIntOutputs::new()))?;
                let completion = FSTCompletion::new(Some(Arc::new(fst)), buckets, true, true);
                Ok(FSTCompletionLookup {
                    buckets: -1,
                    exact_match_first,
                    higher: Some(completion.clone()),
                    normal: Some(completion.with_flags(false, exact_match_first)),
                    count: count as usize,
                })
            }
            marker => Err(Error::corrupt(format!(
                "invalid suggester marker: {marker}"
            ))),
        }
    }
}

impl Default for FSTCompletionLookup {
    fn default() -> Self {
        FSTCompletionLookup::new()
    }
}

impl Lookup for FSTCompletionLookup {
    fn count(&self) -> usize {
        self.count
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        // The default ordering promotes higher weights first.
        Ok(self.lookup_with(key, num, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    fn lookup() -> WFSTCompletionLookup {
        WFSTCompletionLookup::from_pairs(&[
            ("apple", 10),
            ("app", 30),
            ("application", 20),
            ("banana", 5),
            ("band", 8),
        ])
        .unwrap()
    }

    fn keys(results: &[LookupResult]) -> Vec<&str> {
        results.iter().map(|result| result.key.as_str()).collect()
    }

    #[test]
    fn completes_by_descending_weight() {
        let lookup = lookup();
        assert_eq!(lookup.count(), 5);

        let results = lookup.lookup("app", 10).unwrap();
        assert_eq!(keys(&results), ["app", "application", "apple"]);
        assert_eq!(results[0].weight, 30);
        assert_eq!(results[1].weight, 20);
        assert_eq!(results[2].weight, 10);
    }

    #[test]
    fn num_limits_and_truncates() {
        let lookup = lookup();
        let top = lookup.lookup("app", 2).unwrap();
        assert_eq!(keys(&top), ["app", "application"]);
        assert!(lookup.lookup("app", 0).unwrap().is_empty());
    }

    #[test]
    fn empty_prefix_returns_the_heaviest_overall() {
        let lookup = lookup();
        let results = lookup.lookup("", 3).unwrap();
        assert_eq!(keys(&results), ["app", "application", "apple"]);
    }

    #[test]
    fn unknown_prefix_yields_nothing() {
        let lookup = lookup();
        assert!(lookup.lookup("c", 10).unwrap().is_empty());
        // A prefix that only extends an existing key still matches.
        assert_eq!(keys(&lookup.lookup("band", 10).unwrap()), ["band"]);
    }

    #[test]
    fn empty_dictionary_has_no_suggestions() {
        let lookup = WFSTCompletionLookup::new();
        assert_eq!(lookup.count(), 0);
        assert!(lookup.lookup("a", 10).unwrap().is_empty());
    }

    #[test]
    fn duplicate_surfaces_are_rejected() {
        let mut lookup = WFSTCompletionLookup::new();
        let error = lookup
            .build(vec![("dup".to_string(), 1), ("dup".to_string(), 2)])
            .unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
    }

    #[test]
    fn survives_a_store_and_load() {
        let lookup = lookup();
        let mut out = ByteArrayDataOutput::new();
        lookup.store(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = WFSTCompletionLookup::load(&mut input).unwrap();
        assert_eq!(restored.count(), 5);
        assert_eq!(
            keys(&restored.lookup("app", 10).unwrap()),
            ["app", "application", "apple"]
        );
    }

    #[test]
    fn empty_suggester_round_trips() {
        let lookup = WFSTCompletionLookup::new();
        let mut out = ByteArrayDataOutput::new();
        lookup.store(&mut out).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = WFSTCompletionLookup::load(&mut input).unwrap();
        assert_eq!(restored.count(), 0);
        assert!(restored.lookup("a", 10).unwrap().is_empty());
    }

    fn fuzzy() -> FuzzySuggester {
        FuzzySuggester::from_pairs(&[("hello", 100), ("help", 50), ("helm", 30), ("world", 1)])
            .unwrap()
    }

    #[test]
    fn fuzzy_completes_within_the_edit_budget() {
        let suggester = fuzzy();
        assert_eq!(suggester.count(), 4);

        // "helo" is one edit from hello/help/helm; world is unreachable and its
        // prefix does not match anyway.
        let results = suggester.lookup("helo", 10).unwrap();
        assert_eq!(keys(&results), ["hello", "help", "helm"]);
        assert_eq!(results[0].weight, 100);
    }

    #[test]
    fn fuzzy_respects_num_and_exact_prefix() {
        let suggester = fuzzy();
        assert_eq!(
            keys(&suggester.lookup("helo", 2).unwrap()),
            ["hello", "help"]
        );
        assert!(suggester.lookup("xelo", 10).unwrap().is_empty());
    }

    #[test]
    fn short_queries_fall_back_to_exact_prefix() {
        let suggester = FuzzySuggester::from_pairs(&[("cat", 10), ("cot", 20)]).unwrap();
        // Three characters: fuzzy, so both one-edit neighbours match.
        let hits = suggester.lookup("cut", 10).unwrap();
        let mut fuzzy_hits = keys(&hits);
        fuzzy_hits.sort();
        assert_eq!(fuzzy_hits, ["cat", "cot"]);

        // Two characters is below the fuzzy length, so only an exact prefix
        // completes and there is none.
        assert!(suggester.lookup("cu", 10).unwrap().is_empty());
    }

    #[test]
    fn max_edits_bounds_the_match() {
        let one = FuzzySuggester::from_pairs(&[("abcdef", 1)])
            .unwrap()
            .with_max_edits(1)
            .unwrap();
        // One substitution.
        assert_eq!(keys(&one.lookup("abcxef", 10).unwrap()), ["abcdef"]);
        // Two substitutions need a budget of two.
        assert!(one.lookup("abcxyf", 10).unwrap().is_empty());

        let two = one.with_max_edits(2).unwrap();
        assert_eq!(keys(&two.lookup("abcxyf", 10).unwrap()), ["abcdef"]);

        let error = FuzzySuggester::new().with_max_edits(3).unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
    }

    #[test]
    fn transpositions_count_as_one_edit() {
        let suggester = FuzzySuggester::from_pairs(&[("hello", 1)]).unwrap();
        // "lelo" -> "ello" is a single adjacent transposition.
        assert_eq!(keys(&suggester.lookup("hlelo", 10).unwrap()), ["hello"]);
    }

    #[test]
    fn prefix_length_forces_an_exact_leading_match() {
        let suggester = FuzzySuggester::from_pairs(&[("cat", 1), ("cut", 2)])
            .unwrap()
            .with_prefix_length(2);
        // "cut" needs the exact "cu" prefix, which "cat" lacks.
        assert_eq!(keys(&suggester.lookup("cut", 10).unwrap()), ["cut"]);
        // "cot" shares the "co" prefix with neither key.
        assert!(suggester.lookup("cot", 10).unwrap().is_empty());
    }

    #[test]
    fn fuzzy_suggester_survives_a_store_and_load() {
        let suggester = fuzzy().with_max_edits(1).unwrap().with_prefix_length(2);
        let mut out = ByteArrayDataOutput::new();
        suggester.store(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = FuzzySuggester::load(&mut input).unwrap();
        assert_eq!(restored.count(), 4);
        assert_eq!(restored.max_edits(), 1);
        assert_eq!(restored.prefix_length(), 2);
        assert_eq!(restored.min_fuzzy_length(), 3);
        assert_eq!(
            keys(&restored.lookup("helo", 10).unwrap()),
            ["hello", "help", "helm"]
        );
    }

    fn fst_pairs() -> FSTCompletionLookup {
        FSTCompletionLookup::from_pairs(&[
            ("apple", 100),
            ("app", 50),
            ("apricot", 10),
            ("banana", 5),
        ])
        .unwrap()
    }

    #[test]
    fn fst_completion_discretizes_weights_into_buckets() {
        let lookup = fst_pairs();
        assert_eq!(lookup.count(), 4);
        assert_eq!(lookup.buckets(), 10);
        // Sorted by weight, the bucket index is `line * buckets / count`.
        assert_eq!(lookup.get("banana"), Some(0));
        assert_eq!(lookup.get("apricot"), Some(2));
        assert_eq!(lookup.get("app"), Some(5));
        assert_eq!(lookup.get("apple"), Some(7));
        assert_eq!(lookup.get("missing"), None);
    }

    #[test]
    fn fst_completion_orders_by_bucket_and_promotes_exact() {
        let lookup = fst_pairs();
        // Highest bucket first.
        let results = lookup.lookup("ap", 10).unwrap();
        assert_eq!(keys(&results), ["apple", "app", "apricot"]);
        assert_eq!(results[0].weight, 7);
        assert_eq!(results[1].weight, 5);
        assert_eq!(results[2].weight, 2);

        // An exact match jumps ahead of a heavier completion.
        assert_eq!(keys(&lookup.lookup("app", 10).unwrap()), ["app", "apple"]);
        // A banana-prefixed query only sees banana.
        assert_eq!(keys(&lookup.lookup("b", 10).unwrap()), ["banana"]);

        assert_eq!(keys(&lookup.lookup("ap", 2).unwrap()), ["apple", "app"]);
        assert!(lookup.lookup("z", 10).unwrap().is_empty());
        assert!(lookup.lookup("", 10).unwrap().is_empty());
    }

    #[test]
    fn fst_completion_normal_ordering_is_alphabetical() {
        let lookup = fst_pairs();
        let results = lookup.lookup_with("ap", 10, false);
        let result_keys: Vec<&str> = results.iter().map(|result| result.key.as_str()).collect();
        assert_eq!(result_keys, ["app", "apple", "apricot"]);
    }

    #[test]
    fn fst_completion_lookup_survives_a_store_and_load() {
        let lookup = fst_pairs();
        let mut out = ByteArrayDataOutput::new();
        lookup.store(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = FSTCompletionLookup::load(&mut input).unwrap();
        assert_eq!(restored.count(), 4);
        assert_eq!(restored.get("app"), Some(5));
        assert_eq!(
            keys(&restored.lookup("ap", 10).unwrap()),
            ["apple", "app", "apricot"]
        );
    }

    #[test]
    fn fst_completion_builder_validates_and_completes() {
        assert!(FSTCompletionBuilder::new(0).is_err());
        assert!(FSTCompletionBuilder::new(256).is_err());
        let mut builder = FSTCompletionBuilder::new(10).unwrap();
        assert!(builder.add("x", 10).is_err());
        assert!(builder.add("x", -1).is_err());
        builder.add("x", 3).unwrap();
        builder.add("xy", 3).unwrap();

        let completion = builder.build().unwrap();
        assert_eq!(completion.bucket_count(), 1);
        assert_eq!(completion.get_bucket("x"), 3);
        assert_eq!(completion.get_bucket("y"), -1);
        let results = completion.lookup("x", 5);
        assert_eq!(
            results[0],
            Completion {
                key: "x".to_string(),
                bucket: 3
            }
        );
        assert_eq!(
            results[1],
            Completion {
                key: "xy".to_string(),
                bucket: 3
            }
        );
    }

    #[test]
    fn fst_completion_empty_dictionary_has_no_suggestions() {
        let lookup = FSTCompletionLookup::new();
        assert_eq!(lookup.count(), 0);
        assert!(lookup.lookup("a", 10).unwrap().is_empty());
    }
}
