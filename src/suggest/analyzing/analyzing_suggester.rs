//! A suggester that analyzes before matching, Lucene's
//! `suggest.analyzing.AnalyzingSuggester`.
//!
//! Surface forms are analyzed at build time and the *analyzed* form becomes the
//! FST key, while the surface form travels with it in the output. A lookup
//! analyzes the query the same way and completes on the analyzed form, so the
//! suggestions come back as the surface forms the user would recognize: with a
//! stop-word and normalization analyzer, a query of `ghost chr` can suggest
//! "The Ghost of Christmas Past".
//!
//! Each FST key is `analyzed ++ [0, dedup]`. The `0` is Lucene's `END_BYTE`: it
//! sorts before every real byte, so an entry whose analyzed form is exactly the
//! query lands before the entries that merely extend it, and asking whether the
//! node has an `END_BYTE` arc — `node_is_terminal` here — answers "is this an
//! exact match?". The `dedup` byte separates up to
//! [`max_surface_forms_per_analyzed_form`](AnalyzingSuggester::with_options)
//! distinct surface forms that analyze to one form. The output is a
//! [`Pair`](crate::util::fst::Pair) of a cost (`i32::MAX - weight`) and the
//! surface bytes.
//!
//! Divergences from Lucene, all in the direction of a simpler Rust-native
//! implementation:
//!
//! * There is no `OfflineSorter`; the encoded records are sorted in memory.
//! * Payloads are not supported — a [`LookupResult`](crate::suggest::LookupResult)
//!   has nowhere to put them — and a build rejects them rather than dropping
//!   them silently.
//! * `maxAnalyzedPathsForOneInput` is not tracked: it exists only to bound
//!   Lucene's pruned top-N search, and this port enumerates exhaustively and
//!   then sorts.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use crate::analysis::{Analyzer, HOLE, POS_SEP, TokenStreamToAutomaton};
use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::suggest::{InputEntry, Lookup, LookupResult};
use crate::util::BytesRef;
use crate::util::IntsRef;
use crate::util::automaton::operations::determinize;
use crate::util::automaton::{
    Automaton, MAX_DETERMINIZED_STATES, get_finite_strings, get_finite_strings_limited,
};
use crate::util::fst::{
    ByteSequenceOutputs, Fst, FstCompiler, FstEnum, Pair, PairOutputs, PositiveIntOutputs,
};

use super::fst_util::{Path, intersect_prefix_paths};

/// The flag making an exact match always come first, Lucene's
/// `AnalyzingSuggester.EXACT_FIRST`.
pub const EXACT_FIRST: u32 = 1;

/// The flag preserving token separators when matching, Lucene's
/// `AnalyzingSuggester.PRESERVE_SEP`.
pub const PRESERVE_SEP: u32 = 2;

/// The byte separating an analyzed form from its dedup byte, Lucene's
/// `END_BYTE`.
const END_BYTE: u8 = 0x00;

/// A weight and a surface form, the FST's output.
pub type WeightSurface = Pair<i64, BytesRef>;

/// The lookup steps a suggester may rewrite, Lucene's `convertAutomaton` and
/// `getFullPrefixPaths` extension points.
///
/// [`AnalyzingSuggester`] makes all three overridable so a suggester can widen
/// the query before searching — [`FuzzySuggester`](super::FuzzySuggester)
/// replaces the query with everything within a few edits of it. Rust has no
/// subclassing, so the overrides travel as one object the suggester owns; the
/// defaults reproduce [`AnalyzingSuggester`]'s own behaviour exactly.
///
/// [`FuzzySuggester`]: super::FuzzySuggester
pub trait LookupHook: fmt::Debug + Send + Sync {
    /// Rewrites the analyzed query before it is intersected with the FST,
    /// Lucene's `convertAutomaton`.
    ///
    /// # Errors
    ///
    /// Propagates any failure of the rewrite.
    fn convert_automaton(&self, automaton: Automaton) -> Result<Automaton> {
        Ok(automaton)
    }

    /// Replaces the prefix paths the completion search starts from, Lucene's
    /// `getFullPrefixPaths`.
    ///
    /// The paths handed in come from the *converted* query automaton; the
    /// unconverted one is passed alongside because a rewrite may need to start
    /// over from it.
    ///
    /// # Errors
    ///
    /// Propagates any failure of the rewrite.
    fn full_prefix_paths(
        &self,
        prefix_paths: Vec<Path<WeightSurface>>,
        _lookup_automaton: &Automaton,
        _fst: &Fst<WeightSurface>,
    ) -> Result<Vec<Path<WeightSurface>>> {
        Ok(prefix_paths)
    }

    /// Adjusts the token-stream-to-automaton both sides are analyzed with,
    /// Lucene's `getTokenStreamToAutomaton`.
    fn token_stream_to_automaton(&self, base: TokenStreamToAutomaton) -> TokenStreamToAutomaton {
        base
    }

    /// Duplicates this hook, sharing no mutable state.
    fn clone_box(&self) -> Box<dyn LookupHook>;
}

impl Clone for Box<dyn LookupHook> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// The FST's output algebra: a cost paired with a surface form.
fn outputs() -> Arc<dyn crate::util::fst::Outputs<WeightSurface>> {
    Arc::new(PairOutputs::new(
        Arc::new(PositiveIntOutputs::new()),
        Arc::new(ByteSequenceOutputs::new()),
    ))
}

/// Turns a weight into the cost the FST stores, Lucene's `encodeWeight`.
///
/// A heavier suggestion must sort earlier, so the weight is inverted against
/// `i32::MAX`; costs therefore form a `PositiveIntOutputs` algebra, where the
/// smallest cost is the best suggestion.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when `weight` does not fit a positive
/// `i32`, as Lucene's `UnsupportedOperationException` does.
fn encode_weight(weight: i64) -> Result<i64> {
    if !(0..=i64::from(i32::MAX)).contains(&weight) {
        return Err(Error::illegal_argument(format!(
            "cannot encode value: {weight}"
        )));
    }
    Ok(i64::from(i32::MAX) - weight)
}

/// Turns a stored cost back into a weight, Lucene's `decodeWeight`.
fn decode_weight(cost: i64) -> i64 {
    i64::from(i32::MAX) - cost
}

/// A suggester that analyzes surface forms and queries before matching.
pub struct AnalyzingSuggester {
    fst: Option<Fst<WeightSurface>>,
    index_analyzer: Box<dyn Analyzer>,
    query_analyzer: Box<dyn Analyzer>,
    exact_first: bool,
    preserve_sep: bool,
    max_surface_forms_per_analyzed_form: usize,
    /// The graph-expansion cap; `-1` means no limit, as in Lucene.
    max_graph_expansions: i32,
    preserve_position_increments: bool,
    /// The lookup overrides a subclass installer provided, if any.
    hook: Option<Box<dyn LookupHook>>,
    count: usize,
}

impl fmt::Debug for AnalyzingSuggester {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AnalyzingSuggester")
            .field("count", &self.count)
            .field("exact_first", &self.exact_first)
            .field("preserve_sep", &self.preserve_sep)
            .field("nodes", &self.fst.as_ref().map_or(0, Fst::node_count))
            .finish()
    }
}

// PART2

impl AnalyzingSuggester {
    /// Creates a suggester analyzing both sides with `analyzer`, Lucene's
    /// one-analyzer constructor: `EXACT_FIRST | PRESERVE_SEP`, room for 256
    /// surface forms per analyzed form, no graph-expansion limit, and position
    /// increments preserved.
    pub fn new(analyzer: Box<dyn Analyzer>) -> Self {
        AnalyzingSuggester {
            fst: None,
            index_analyzer: analyzer.clone_box(),
            query_analyzer: analyzer,
            exact_first: true,
            preserve_sep: true,
            max_surface_forms_per_analyzed_form: 256,
            max_graph_expansions: -1,
            preserve_position_increments: true,
            hook: None,
            count: 0,
        }
    }

    /// Creates a suggester with the same defaults but separate analyzers for
    /// indexing and querying.
    pub fn with_analyzers(
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
    ) -> Self {
        AnalyzingSuggester {
            fst: None,
            index_analyzer,
            query_analyzer,
            exact_first: true,
            preserve_sep: true,
            max_surface_forms_per_analyzed_form: 256,
            max_graph_expansions: -1,
            preserve_position_increments: true,
            hook: None,
            count: 0,
        }
    }

    /// Creates a suggester with every option set explicitly, Lucene's full
    /// constructor.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `options` sets a bit other than
    /// [`EXACT_FIRST`] and [`PRESERVE_SEP`], when
    /// `max_surface_forms_per_analyzed_form` is not in `1..=256`, or when
    /// `max_graph_expansions` is neither `-1` nor positive.
    pub fn with_options(
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
        options: u32,
        max_surface_forms_per_analyzed_form: usize,
        max_graph_expansions: i32,
        preserve_position_increments: bool,
    ) -> Result<Self> {
        if options & !(EXACT_FIRST | PRESERVE_SEP) != 0 {
            return Err(Error::illegal_argument(format!(
                "options should only contain EXACT_FIRST and PRESERVE_SEP; got {options}"
            )));
        }
        // The dedup byte holds the count, so more than 256 forms could not be
        // told apart.
        if !(1..=256).contains(&max_surface_forms_per_analyzed_form) {
            return Err(Error::illegal_argument(format!(
                "maxSurfaceFormsPerAnalyzedForm must be > 0 and < 256 (got: {max_surface_forms_per_analyzed_form})"
            )));
        }
        if max_graph_expansions < 1 && max_graph_expansions != -1 {
            return Err(Error::illegal_argument(format!(
                "maxGraphExpansions must -1 (no limit) or > 0 (got: {max_graph_expansions})"
            )));
        }
        Ok(AnalyzingSuggester {
            fst: None,
            index_analyzer,
            query_analyzer,
            exact_first: options & EXACT_FIRST != 0,
            preserve_sep: options & PRESERVE_SEP != 0,
            max_surface_forms_per_analyzed_form,
            max_graph_expansions,
            preserve_position_increments,
            hook: None,
            count: 0,
        })
    }

    /// Whether exact matches are promoted to the front.
    pub fn exact_first(&self) -> bool {
        self.exact_first
    }

    /// Whether token separators are preserved when matching.
    pub fn preserve_sep(&self) -> bool {
        self.preserve_sep
    }

    /// The cap on graph paths indexed for one surface form.
    pub fn max_graph_expansions(&self) -> i32 {
        self.max_graph_expansions
    }

    /// Whether position holes appear in the automata.
    pub fn preserve_position_increments(&self) -> bool {
        self.preserve_position_increments
    }

    /// The token-stream-to-automaton options both sides are analyzed with,
    /// Lucene's `getTokenStreamToAutomaton`.
    fn token_stream_to_automaton(&self) -> TokenStreamToAutomaton {
        let mut builder = TokenStreamToAutomaton::new();
        builder.set_preserve_position_increments(self.preserve_position_increments);
        // Text continuing past the last token also produces a trailing hole,
        // so a partially typed trailing separator is visible to the match.
        builder.set_final_offset_gap_as_hole(true);
        match &self.hook {
            Some(hook) => hook.token_stream_to_automaton(builder),
            None => builder,
        }
    }

    /// Installs the lookup overrides a subclass installer provides, Lucene's
    /// protected extension points.
    pub(crate) fn set_hook(&mut self, hook: Box<dyn LookupHook>) {
        self.hook = Some(hook);
    }

    /// Rewrites a query automaton before it is intersected, Lucene's
    /// `convertAutomaton`.
    fn convert_automaton(&self, automaton: Automaton) -> Result<Automaton> {
        match &self.hook {
            Some(hook) => hook.convert_automaton(automaton),
            None => Ok(automaton),
        }
    }

    /// Replaces the prefix paths the completion search starts from, Lucene's
    /// `getFullPrefixPaths`.
    fn full_prefix_paths(
        &self,
        prefix_paths: Vec<Path<WeightSurface>>,
        lookup_automaton: &Automaton,
        fst: &Fst<WeightSurface>,
    ) -> Result<Vec<Path<WeightSurface>>> {
        match &self.hook {
            Some(hook) => hook.full_prefix_paths(prefix_paths, lookup_automaton, fst),
            None => Ok(prefix_paths),
        }
    }

    /// Analyzes `text` into the automaton of its analyzed forms, Lucene's
    /// `toAutomaton`.
    ///
    /// # Errors
    ///
    /// Propagates any failure of the installed lookup's automaton conversion.
    fn to_automaton(&self, text: &str) -> Result<Automaton> {
        let (tokens, end_increment) = self.index_analyzer.analyze_with_end("", text);
        let automaton = self.token_stream_to_automaton().to_automaton_with_end(
            &tokens,
            text.len(),
            end_increment,
        );
        let automaton = replace_sep(&automaton, self.preserve_sep);
        // A widening suggester converts the analyzed form too — the fuzzy one
        // turns code points into UTF-8 bytes here — so the stored keys and the
        // query automata live in the same alphabet.
        self.convert_automaton(automaton)
    }

    /// Analyzes a query into the automaton of its analyzed forms, Lucene's
    /// `toLookupAutomaton`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when determinizing the automaton
    /// exceeds the state cap.
    fn to_lookup_automaton(&self, key: &str) -> Result<Automaton> {
        let (tokens, end_increment) = self.query_analyzer.analyze_with_end("", key);
        let automaton = self.token_stream_to_automaton().to_automaton_with_end(
            &tokens,
            key.len(),
            end_increment,
        );
        let automaton = replace_sep(&automaton, self.preserve_sep);
        determinize(&automaton, MAX_DETERMINIZED_STATES)
    }
}

/// Rewrites a token automaton for matching, Lucene's `replaceSep`.
///
/// `TokenStreamToAutomaton` marks a token boundary with [`POS_SEP`] and a
/// skipped position with [`HOLE`]. Matching happens on term bytes, so a `HOLE`
/// always disappears and a `POS_SEP` disappears too — unless
/// [`PRESERVE_SEP`] is set, in which case it stays as the separator byte and
/// two sides must agree on where the separators were.
///
/// Lucene keeps the removed markers as epsilon arcs and relies on a later
/// determinization. This port has no epsilon transitions, so the markers are
/// eliminated here instead: every state's transitions become those reachable
/// through a run of removed arcs, and the state accepts when any state in that
/// run does. The language is unchanged, which is all the two consumers — finite
/// string enumeration and the lookup intersection — look at.
pub fn replace_sep(automaton: &Automaton, preserve_sep: bool) -> Automaton {
    let num_states = automaton.num_states();
    if num_states == 0 {
        return automaton.clone();
    }

    // The state pairs the removed markers connect.
    let mut epsilon: Vec<Vec<i32>> = vec![Vec::new(); num_states];
    for state in 0..num_states as i32 {
        for transition in automaton.transitions(state) {
            if removed_by_replace_sep(transition.min, transition.max, preserve_sep) {
                epsilon[state as usize].push(transition.dest);
            }
        }
    }
    let closure: Vec<Vec<i32>> = (0..num_states as i32)
        .map(|state| epsilon_closure(state, &epsilon))
        .collect();

    let mut result = Automaton::new();
    for _ in 1..num_states {
        result.create_state();
    }
    for state in 0..num_states as i32 {
        let accepts = closure[state as usize]
            .iter()
            .any(|&reachable| automaton.is_accept(reachable));
        result.set_accept(state, accepts);
        for &reachable in &closure[state as usize] {
            for transition in automaton.transitions(reachable) {
                if !removed_by_replace_sep(transition.min, transition.max, preserve_sep) {
                    result.add_transition(state, transition.dest, transition.min, transition.max);
                }
            }
        }
        result.finish_state(state);
    }
    result
}

/// Whether a transition is a marker that `replace_sep` removes.
fn removed_by_replace_sep(min: i32, max: i32, preserve_sep: bool) -> bool {
    (min == HOLE && max == HOLE) || (!preserve_sep && min == POS_SEP && max == POS_SEP)
}

/// Every state reachable from `start` by removed markers, `start` included.
fn epsilon_closure(start: i32, epsilon: &[Vec<i32>]) -> Vec<i32> {
    let mut seen = vec![false; epsilon.len()];
    let mut closure = Vec::new();
    let mut stack = vec![start];
    while let Some(state) = stack.pop() {
        if seen[state as usize] {
            continue;
        }
        seen[state as usize] = true;
        closure.push(state);
        for &next in &epsilon[state as usize] {
            stack.push(next);
        }
    }
    closure
}

// PART3

impl AnalyzingSuggester {
    /// Builds the suggester from `entries`, replacing any previous dictionary.
    ///
    /// Each surface form is analyzed and every analyzed path it can take becomes
    /// an FST key; the surface form travels in the key's output. Entries whose
    /// weight falls outside a positive `i32` are rejected, as are entries
    /// carrying contexts or payloads.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an unsupported entry, a weight out
    /// of range, an analyzed form too long for the key encoding, or an analyzer
    /// that produced infinitely many paths with no expansion limit set.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = InputEntry>,
    {
        /// One analyzed path of one surface form, before it reaches the FST.
        struct Record {
            analyzed: Vec<u8>,
            cost: i64,
            surface: Vec<u8>,
        }

        let mut records: Vec<Record> = Vec::new();
        for entry in entries {
            if entry.contexts.is_some() {
                return Err(Error::illegal_argument(
                    "this suggester doesn't support contexts",
                ));
            }
            if entry.payload.is_some() {
                return Err(Error::illegal_argument(
                    "this suggester doesn't support payloads",
                ));
            }
            let cost = encode_weight(entry.weight)?;
            let automaton = self.to_automaton(&entry.term)?;
            let paths = if self.max_graph_expansions > 0 {
                get_finite_strings_limited(&automaton, self.max_graph_expansions as usize)?
            } else {
                get_finite_strings(&automaton, usize::MAX)?
            };
            for path in paths {
                let analyzed = labels_to_bytes(&path);
                // The analyzed length is stored in the key as a short, minus the
                // two bytes of the end marker.
                if analyzed.len() > i16::MAX as usize - 2 {
                    return Err(Error::illegal_argument(format!(
                        "cannot handle analyzed forms > {} in length (got {})",
                        i16::MAX as usize - 2,
                        analyzed.len()
                    )));
                }
                records.push(Record {
                    analyzed,
                    cost,
                    surface: entry.term.as_bytes().to_vec(),
                });
            }
        }

        if records.is_empty() {
            self.fst = None;
            self.count = 0;
            return Ok(());
        }

        // The FST wants keys in ascending order, and the sort also puts the
        // heaviest (cheapest) surface forms of one analyzed form first, which is
        // what the per-form cap keeps.
        records.sort_by(|left, right| {
            left.analyzed
                .cmp(&right.analyzed)
                .then(left.cost.cmp(&right.cost))
                .then(left.surface.cmp(&right.surface))
        });

        let mut compiler = FstCompiler::new(outputs());
        let mut previous: Option<Vec<u8>> = None;
        let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
        let mut dedup = 0usize;
        for record in &records {
            if previous.as_deref() == Some(record.analyzed.as_slice()) {
                // Another surface form of the same analyzed form. The cap and
                // the dedup byte both count every one seen, not just the ones
                // kept, so a repeated surface form cannot shift the others.
                dedup += 1;
                if dedup >= self.max_surface_forms_per_analyzed_form {
                    continue;
                }
                if !seen.insert(record.surface.clone()) {
                    continue;
                }
            } else {
                dedup = 0;
                previous = Some(record.analyzed.clone());
                seen.clear();
                seen.insert(record.surface.clone());
            }

            let mut key: Vec<i32> = record
                .analyzed
                .iter()
                .map(|&byte| i32::from(byte))
                .collect();
            key.push(i32::from(END_BYTE));
            key.push(dedup as i32);
            compiler.add(
                &IntsRef::new(key),
                Pair {
                    output1: record.cost,
                    output2: BytesRef::from(record.surface.clone()),
                },
            )?;
        }

        self.fst = Some(compiler.compile()?);
        self.count = records.len();
        Ok(())
    }

    /// The `num` best suggestions for `key`, best first.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `key` contains one of the
    /// reserved characters, or when its automaton cannot be determinized.
    fn search(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        if num == 0 {
            return Ok(Vec::new());
        }
        let Some(fst) = &self.fst else {
            return Ok(Vec::new());
        };
        for character in key.chars() {
            let code = character as u32;
            if code == HOLE as u32 || code == POS_SEP as u32 {
                return Err(Error::illegal_argument(
                    "lookup key cannot contain the HOLE or unit separator character; this character is reserved",
                ));
            }
        }

        // The query's analyzed forms as an automaton; the dictionary keys it can
        // follow are exactly the dictionary forms the query is a prefix of.
        let automaton = self.to_lookup_automaton(key)?;
        let converted = self.convert_automaton(automaton.clone())?;
        // An empty intersection is not the end: a widening lookup replaces
        // these paths below, so the exact query finding nothing says nothing
        // about what a fuzzy one can match.
        let prefix_paths = intersect_prefix_paths(&converted, fst);

        let mut results: Vec<LookupResult> = Vec::new();
        if self.exact_first {
            // An exact match is promoted regardless of weight, so it is found
            // first and would otherwise be shadowed by a heavier completion.
            // As in Lucene this searches the converted query's own paths, not
            // the wider ones a rewrite may substitute below.
            for path in &prefix_paths {
                if let Some(result) = find_exact(fst, path.input(), key)? {
                    results.push(result);
                    break;
                }
            }
            if results.len() == num {
                return Ok(results);
            }
        }

        // The rewrite replaces the paths the completion search runs from, so a
        // widening suggester matches things the exact query never could.
        let prefix_paths = self.full_prefix_paths(prefix_paths, &automaton, fst)?;

        let mut candidates = Vec::new();
        for path in &prefix_paths {
            collect_completions(fst, path.input(), &mut candidates)?;
        }
        // Cheapest first — the weight is inverted into a cost — with the FST key
        // breaking ties, so equal weights still order deterministically.
        candidates.sort_by(|left, right| left.1.cmp(&right.1).then(left.2.cmp(&right.2)));

        let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
        for (surface, cost, _) in candidates {
            // One analyzed graph can reach the same surface form by several
            // paths; the first (cheapest) is the one that counts.
            if !seen.insert(surface.clone()) {
                continue;
            }
            if self.exact_first && surface == key.as_bytes() {
                // Already returned by the exact search above.
                continue;
            }
            results.push(LookupResult {
                key: String::from_utf8_lossy(&surface).into_owned(),
                weight: decode_weight(cost),
            });
            if results.len() == num {
                break;
            }
        }
        Ok(results)
    }

    /// Writes the suggester to `out`.
    ///
    /// # Errors
    ///
    /// Propagates any write failure.
    pub fn store(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vlong(self.count as i64)?;
        out.write_byte(u8::from(self.exact_first))?;
        out.write_byte(u8::from(self.preserve_sep))?;
        out.write_byte(u8::from(self.preserve_position_increments))?;
        out.write_vint(self.max_surface_forms_per_analyzed_form as i32)?;
        out.write_vint(self.max_graph_expansions)?;
        match &self.fst {
            Some(fst) => {
                out.write_byte(1)?;
                fst.write_to(out)
            }
            None => out.write_byte(0),
        }
    }

    /// Reads a suggester written by [`store`](Self::store), Lucene's `load`.
    ///
    /// Analyzers cannot be serialized, so the caller supplies the ones the
    /// dictionary was built with — a different analyzer would analyze queries
    /// into forms the stored keys do not have.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Corrupt`] for a malformed stream and
    /// [`Error::IllegalArgument`] for stored options that violate the
    /// constructor's constraints.
    pub fn load(
        input: &mut dyn DataInput,
        index_analyzer: Box<dyn Analyzer>,
        query_analyzer: Box<dyn Analyzer>,
    ) -> Result<Self> {
        let count = input.read_vlong()?;
        if count < 0 {
            return Err(Error::corrupt(format!(
                "negative suggestion count: {count}"
            )));
        }
        let exact_first = read_bool(input)?;
        let preserve_sep = read_bool(input)?;
        let preserve_position_increments = read_bool(input)?;
        let max_surface_forms = input.read_vint()?;
        let max_graph_expansions = input.read_vint()?;
        if max_surface_forms < 0 {
            return Err(Error::corrupt(format!(
                "negative max surface forms: {max_surface_forms}"
            )));
        }

        let mut options = 0;
        if exact_first {
            options |= EXACT_FIRST;
        }
        if preserve_sep {
            options |= PRESERVE_SEP;
        }
        let mut suggester = AnalyzingSuggester::with_options(
            index_analyzer,
            query_analyzer,
            options,
            max_surface_forms as usize,
            max_graph_expansions,
            preserve_position_increments,
        )?;
        if read_bool(input)? {
            suggester.fst = Some(Fst::read_from(input, outputs())?);
        }
        suggester.count = count as usize;
        Ok(suggester)
    }
}

impl Lookup for AnalyzingSuggester {
    fn count(&self) -> usize {
        self.count
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        self.search(key, num)
    }
}

/// A byte-encoded read of a marker written by [`AnalyzingSuggester::store`].
fn read_bool(input: &mut dyn DataInput) -> Result<bool> {
    match input.read_byte()? {
        0 => Ok(false),
        1 => Ok(true),
        marker => Err(Error::corrupt(format!("invalid boolean marker: {marker}"))),
    }
}

/// The byte string of an automaton path's labels, as Lucene's `Util.toBytesRef`.
fn labels_to_bytes(labels: &[i32]) -> Vec<u8> {
    labels.iter().map(|&label| label as u8).collect()
}

/// Whether the label sequence `key` begins with `prefix`.
fn starts_with(key: &[i32], prefix: &[i32]) -> bool {
    key.len() >= prefix.len() && key[..prefix.len()] == *prefix
}

/// Every key prefixed by `prefix`, with its surface form and cost.
fn collect_completions(
    fst: &Fst<WeightSurface>,
    prefix: &[i32],
    completions: &mut Vec<(Vec<u8>, i64, Vec<i32>)>,
) -> Result<()> {
    let mut iterator = FstEnum::new(fst);
    let mut entry = iterator.seek_ceil(&IntsRef::new(prefix.to_vec()))?;
    while let Some((key, output)) = entry {
        if !starts_with(key.as_slice(), prefix) {
            break;
        }
        completions.push((
            output.output2.as_slice().to_vec(),
            output.output1,
            key.as_slice().to_vec(),
        ));
        entry = iterator.next()?;
    }
    Ok(())
}

/// The suggestion analyzed to exactly `analyzed` whose surface form is exactly
/// `key`, if the dictionary holds one.
///
/// The keys of one analyzed form are `analyzed ++ [END_BYTE, dedup]`, so the
/// `END_BYTE` prefix selects exactly that group and the surface form picks the
/// entry out of it.
fn find_exact(
    fst: &Fst<WeightSurface>,
    analyzed: &[i32],
    key: &str,
) -> Result<Option<LookupResult>> {
    let mut group = analyzed.to_vec();
    group.push(i32::from(END_BYTE));

    let mut iterator = FstEnum::new(fst);
    let mut entry = iterator.seek_ceil(&IntsRef::new(group.clone()))?;
    while let Some((candidate, output)) = entry {
        if !starts_with(candidate.as_slice(), &group) {
            break;
        }
        if output.output2.as_slice() == key.as_bytes() {
            return Ok(Some(LookupResult {
                key: key.to_string(),
                weight: decode_weight(output.output1),
            }));
        }
        entry = iterator.next()?;
    }
    Ok(None)
}

// PART4

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{SimpleAnalyzer, StopAnalyzer};
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    fn suggester(entries: &[(&str, i64)], options: u32) -> AnalyzingSuggester {
        suggester_with(entries, options, 256, -1)
    }

    fn suggester_with(
        entries: &[(&str, i64)],
        options: u32,
        max_surface_forms: usize,
        max_graph_expansions: i32,
    ) -> AnalyzingSuggester {
        let mut suggester = AnalyzingSuggester::with_options(
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
            options,
            max_surface_forms,
            max_graph_expansions,
            // Lucene's suggester documentation recommends turning the position
            // increments off, so a stop word does not leave a hole between the
            // words around it.
            false,
        )
        .unwrap();
        suggester
            .build(
                entries
                    .iter()
                    .map(|(term, weight)| InputEntry::new(*term, *weight)),
            )
            .unwrap();
        suggester
    }

    fn keys(results: &[LookupResult]) -> Vec<&str> {
        results.iter().map(|result| result.key.as_str()).collect()
    }

    #[test]
    fn matches_on_the_analyzed_form_and_returns_surface_forms() {
        let suggester = suggester(
            &[("Hello World", 10), ("Hello There", 8), ("Help", 5)],
            EXACT_FIRST | PRESERVE_SEP,
        );
        let results = suggester.lookup("hel", 10).unwrap();
        assert_eq!(keys(&results), ["Hello World", "Hello There", "Help"]);
        assert_eq!(results[0].weight, 10);
    }

    #[test]
    fn punctuation_and_case_do_not_affect_matching() {
        let suggester = suggester(&[("Wi-Fi Router", 10)], EXACT_FIRST);
        // "wi", "fi" and "router" analyzes to "wifirouter", so the query's
        // punctuation is irrelevant too.
        assert_eq!(
            keys(&suggester.lookup("wifi route", 10).unwrap()),
            ["Wi-Fi Router"]
        );
        assert_eq!(
            keys(&suggester.lookup("WIFI", 10).unwrap()),
            ["Wi-Fi Router"]
        );
    }

    #[test]
    fn matching_starts_at_the_first_analyzed_token() {
        let suggester = suggester(&[("hello world", 10)], EXACT_FIRST);
        assert_eq!(
            keys(&suggester.lookup("hell", 10).unwrap()),
            ["hello world"]
        );
        // A later word is not a prefix of the analyzed form.
        assert!(suggester.lookup("world", 10).unwrap().is_empty());
    }

    #[test]
    fn an_exact_match_is_promoted_ahead_of_heavier_completions() {
        let entries = [("apple", 1), ("apple pie", 100)];
        // With EXACT_FIRST the exact match leads despite its lower weight.
        let promoted = suggester(&entries, EXACT_FIRST);
        assert_eq!(
            keys(&promoted.lookup("apple", 10).unwrap()),
            ["apple", "apple pie"]
        );

        // Without it the weight decides.
        let weighted = suggester(&entries, 0);
        assert_eq!(
            keys(&weighted.lookup("apple", 10).unwrap()),
            ["apple pie", "apple"]
        );
        assert!(!weighted.exact_first());
    }

    #[test]
    fn a_stop_word_analyzer_matches_across_the_removed_words() {
        let mut suggester = AnalyzingSuggester::with_options(
            Box::new(StopAnalyzer::english()),
            Box::new(StopAnalyzer::english()),
            EXACT_FIRST,
            256,
            -1,
            false,
        )
        .unwrap();
        suggester
            .build([
                InputEntry::new("The Ghost of Christmas Past", 10),
                InputEntry::new("Ghostbusters", 3),
            ])
            .unwrap();

        // Both sides analyze to "ghostchr" and "ghostchristmaspast".
        assert_eq!(
            keys(&suggester.lookup("ghost chr", 10).unwrap()),
            ["The Ghost of Christmas Past"]
        );
        assert_eq!(
            keys(&suggester.lookup("ghostb", 10).unwrap()),
            ["Ghostbusters"]
        );
    }

    #[test]
    fn a_trailing_separator_matches_only_when_preserved() {
        let entries = [("ghost", 5), ("ghost town", 3)];

        // The query's trailing space becomes a separator, so only the
        // dictionary form that has one can match.
        let preserved = suggester(&entries, EXACT_FIRST | PRESERVE_SEP);
        assert_eq!(
            keys(&preserved.lookup("ghost ", 10).unwrap()),
            ["ghost town"]
        );
        // Without a trailing space both forms match, heaviest first.
        assert_eq!(
            keys(&preserved.lookup("ghost", 10).unwrap()),
            ["ghost", "ghost town"]
        );

        // Dropping the separators makes the trailing space irrelevant.
        let dropped = suggester(&entries, EXACT_FIRST);
        assert_eq!(
            keys(&dropped.lookup("ghost ", 10).unwrap()),
            ["ghost", "ghost town"]
        );
    }

    #[test]
    fn a_repeated_surface_form_collapses_to_the_heaviest() {
        let suggester = suggester(&[("wifi", 1), ("wifi", 9)], EXACT_FIRST);
        // Both entries are analyzed paths, so both are counted...
        assert_eq!(suggester.count(), 2);
        // ...but only the heaviest survives as a suggestion.
        let results = suggester.lookup("wifi", 10).unwrap();
        assert_eq!(keys(&results), ["wifi"]);
        assert_eq!(results[0].weight, 9);
    }

    #[test]
    fn one_analyzed_form_can_hold_several_surface_forms() {
        // The letters differ only in case, which SimpleAnalyzer folds, so both
        // analyze to "wifi" but stay distinct surface forms.
        let suggester = suggester(&[("WiFi", 9), ("Wifi", 7)], EXACT_FIRST);
        assert_eq!(keys(&suggester.lookup("wi", 10).unwrap()), ["WiFi", "Wifi"]);
    }

    #[test]
    fn the_surface_form_cap_keeps_the_heaviest() {
        let suggester = suggester_with(&[("WiFi", 9), ("Wifi", 1)], EXACT_FIRST, 1, -1);
        // The cap of one admits only the first record, which the sort made the
        // heaviest of the two.
        assert_eq!(keys(&suggester.lookup("wi", 10).unwrap()), ["WiFi"]);
    }

    #[test]
    fn the_graph_expansion_cap_bounds_the_paths_per_input() {
        // "ab" analyzes to a single "ab"; a cap of one still admits it.
        let limited = suggester_with(&[("ab", 1)], EXACT_FIRST, 256, 1);
        assert_eq!(keys(&limited.lookup("a", 10).unwrap()), ["ab"]);
    }

    #[test]
    fn num_limits_and_zero_asks_for_nothing() {
        let suggester = suggester(&[("alpha", 3), ("alto", 2), ("always", 1)], EXACT_FIRST);
        assert_eq!(keys(&suggester.lookup("al", 2).unwrap()), ["alpha", "alto"]);
        assert!(suggester.lookup("al", 0).unwrap().is_empty());
    }

    #[test]
    fn an_empty_or_unknown_query_returns_nothing() {
        let suggester = suggester(&[("alpha", 1)], EXACT_FIRST);
        assert!(suggester.lookup("", 10).unwrap().is_empty());
        assert!(suggester.lookup("zeta", 10).unwrap().is_empty());
    }

    #[test]
    fn an_empty_dictionary_returns_nothing() {
        let suggester = suggester(&[], EXACT_FIRST);
        assert_eq!(suggester.count(), 0);
        assert!(suggester.lookup("a", 10).unwrap().is_empty());
    }

    #[test]
    fn reserved_characters_in_the_query_are_rejected() {
        let suggester = suggester(&[("alpha", 1)], EXACT_FIRST);
        let error = suggester.lookup("al\u{1e}pha", 10).unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
        let error = suggester.lookup("al\u{1f}pha", 10).unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
        // The same characters are fine anywhere else.
        assert!(suggester.lookup("alpha", 10).unwrap().len() == 1);
    }

    #[test]
    fn contexts_and_payloads_are_rejected_rather_than_dropped() {
        let mut suggester = AnalyzingSuggester::new(Box::new(SimpleAnalyzer::new()));
        let error = suggester
            .build([InputEntry::new("a", 1).with_contexts(["x"])])
            .unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
        let error = suggester
            .build([InputEntry::new("a", 1).with_payload(b"p".to_vec())])
            .unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
    }

    #[test]
    fn weights_outside_a_positive_i32_are_rejected() {
        let mut suggester = AnalyzingSuggester::new(Box::new(SimpleAnalyzer::new()));
        let error = suggester.build([InputEntry::new("a", -1)]).unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
        let error = suggester
            .build([InputEntry::new("a", i64::from(i32::MAX) + 1)])
            .unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
    }

    #[test]
    fn the_weight_round_trips_through_its_cost() {
        for weight in [0i64, 1, 42, i64::from(i32::MAX)] {
            assert_eq!(decode_weight(encode_weight(weight).unwrap()), weight);
        }
    }

    #[test]
    fn the_constructor_validates_its_options() {
        let analyzer = || Box::new(SimpleAnalyzer::new()) as Box<dyn Analyzer>;
        let make = |options, max_surface_forms, max_graph_expansions| {
            AnalyzingSuggester::with_options(
                analyzer(),
                analyzer(),
                options,
                max_surface_forms,
                max_graph_expansions,
                true,
            )
        };
        assert!(make(4, 256, -1).is_err());
        assert!(make(EXACT_FIRST, 0, -1).is_err());
        assert!(make(EXACT_FIRST, 257, -1).is_err());
        assert!(make(EXACT_FIRST, 256, 0).is_err());
        assert!(make(EXACT_FIRST, 256, -2).is_err());
        assert!(make(EXACT_FIRST, 256, -1).is_ok());
        assert!(make(EXACT_FIRST, 256, 5).is_ok());
    }

    #[test]
    fn survives_a_store_and_load() {
        let suggester = suggester(
            &[("alpha", 3), ("alto", 2), ("always", 1)],
            EXACT_FIRST | PRESERVE_SEP,
        );
        let mut out = ByteArrayDataOutput::new();
        suggester.store(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = AnalyzingSuggester::load(
            &mut input,
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
        )
        .unwrap();
        assert_eq!(restored.count(), suggester.count());
        assert!(restored.exact_first());
        assert!(restored.preserve_sep());
        assert_eq!(
            keys(&restored.lookup("al", 10).unwrap()),
            ["alpha", "alto", "always"]
        );
    }

    #[test]
    fn an_empty_suggester_survives_a_store_and_load() {
        let suggester = suggester(&[], EXACT_FIRST);
        let mut out = ByteArrayDataOutput::new();
        suggester.store(&mut out).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = AnalyzingSuggester::load(
            &mut input,
            Box::new(SimpleAnalyzer::new()),
            Box::new(SimpleAnalyzer::new()),
        )
        .unwrap();
        assert_eq!(restored.count(), 0);
        assert!(restored.lookup("a", 10).unwrap().is_empty());
    }

    #[test]
    fn replace_sep_drops_markers_and_preserves_them_on_request() {
        // "a b" with the separator preserved accepts "a\x1fb"; with it dropped
        // the same automaton accepts "ab".
        let mut automaton = Automaton::new();
        let middle = automaton.create_state();
        let end = automaton.create_state();
        automaton.add_transition(0, middle, i32::from(b'a'), i32::from(b'a'));
        automaton.add_transition(middle, end, POS_SEP, POS_SEP);
        let tail = automaton.create_state();
        automaton.add_transition(end, tail, i32::from(b'b'), i32::from(b'b'));
        automaton.set_accept(tail, true);
        automaton.finish_state(0);
        automaton.finish_state(middle);
        automaton.finish_state(end);
        automaton.finish_state(tail);

        let preserved = replace_sep(&automaton, true);
        let preserved: Vec<i32> = get_finite_strings(&preserved, 10).unwrap().remove(0);
        assert_eq!(preserved, vec![i32::from(b'a'), POS_SEP, i32::from(b'b')]);

        let dropped = replace_sep(&automaton, false);
        let dropped: Vec<i32> = get_finite_strings(&dropped, 10).unwrap().remove(0);
        assert_eq!(dropped, vec![i32::from(b'a'), i32::from(b'b')]);
    }
}
