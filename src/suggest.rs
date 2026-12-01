//! Suggesters, Lucene's `org.apache.lucene.search.suggest`.
//!
//! A [`Lookup`] maps a query key to ranked suggestions. This port provides the
//! weighted-completion suggester [`WFSTCompletionLookup`], which stores
//! `(surface, weight)` pairs in a weighted [`Fst`] and answers prefix queries
//! with the highest-weight completions, mirroring Lucene's
//! `WFSTCompletionLookup`. Because an FST shares suffixes as well as prefixes,
//! a large dictionary stays compact, which is why Lucene builds its suggesters
//! on one.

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
}
