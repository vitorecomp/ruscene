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
}
