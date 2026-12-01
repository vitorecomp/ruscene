//! Levenshtein automata over Unicode scalar values, a standalone port of the
//! fixed-term subset of Lucene's `org.apache.lucene.util.automaton.LevenshteinAutomata`.
//!
//! The edit metric is optimal string alignment: insert, delete and substitute
//! cost one edit each, and an adjacent transposition also costs one edit, with
//! every substring edited at most once. This matches Lucene's
//! `LevenshteinAutomata` with `transpositions=true`.
//!
//! [`LevenshteinAutomata::new`] builds an NFA over `(term position, edits spent)`
//! states and determinises it through subset construction, so
//! [`LevenshteinAutomata::matches`] only walks one DFA transition per candidate
//! character.

use std::collections::{BTreeSet, HashMap, VecDeque};

use crate::error::{Error, Result};

pub mod operations;
pub mod utf32_to_utf8;

pub use operations::{
    Automaton, MAX_CODE_POINT, MAX_DETERMINIZED_STATES, RunAutomaton, Transition, from_strings,
    get_common_prefix, get_finite_strings, get_finite_strings_limited, get_singleton,
    is_empty_string, is_finite, make_string, minimize, plus, remove_dead_states, same_language,
    union_all,
};
pub use utf32_to_utf8::Utf32ToUtf8;

/// Largest supported edit budget; Lucene supports the same upper bound.
pub const MAX_SUPPORTED_EDITS: u8 = 2;

/// Upper bound on reachable DFA states, keeping construction bounded in memory.
const MAX_DFA_STATES: usize = 10_000;

/// A state of the non-deterministic Levenshtein automaton.
///
/// `Position` means the candidate prefix is aligned against the term up to
/// `pos`, having spent `edits` edits. `Transposition` is the first half of an
/// adjacent transposition: the candidate already matched `term[pos + 1]` and
/// the next candidate character must match `term[pos]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum NfaState {
    Position { pos: usize, edits: u8 },
    Transposition { pos: usize, edits: u8 },
}

/// A deterministic automaton state: one set of NFA states plus its transitions.
#[derive(Clone, Debug)]
struct DfaState {
    /// Transitions for labels that occur somewhere in the word.
    transitions: HashMap<i32, usize>,
    /// Transition used for every label that does not occur in the word.
    other: usize,
    /// Whether reaching this state means the candidate is accepted.
    accepting: bool,
}

/// A deterministic Levenshtein DFA over integer labels.
///
/// The same construction backs two faces: [`LevenshteinAutomata`], which
/// matches label sequences directly, and [`levenshtein_automaton`], which turns
/// it into an [`Automaton`] whose transitions carry whole label ranges.
#[derive(Clone, Debug)]
struct LevenshteinDfa {
    states: Vec<DfaState>,
    start: usize,
}

/// A deterministic Levenshtein automaton for one fixed term.
///
/// Build one with [`LevenshteinAutomata::new`] and query candidates with
/// [`LevenshteinAutomata::matches`].
#[derive(Clone, Debug)]
pub struct LevenshteinAutomata {
    dfa: LevenshteinDfa,
    max_edits: u8,
}

impl LevenshteinAutomata {
    /// Builds an automaton accepting every candidate within `max_edits` edits
    /// of `term`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `max_edits` is greater than two
    /// or when subset construction would exceed the internal DFA state cap.
    pub fn new(term: &str, max_edits: u8) -> Result<Self> {
        if max_edits > MAX_SUPPORTED_EDITS {
            return Err(Error::illegal_argument(format!(
                "max_edits must be at most {MAX_SUPPORTED_EDITS}, got {max_edits}"
            )));
        }
        let word: Vec<i32> = term.chars().map(|character| character as i32).collect();
        let dfa = build_levenshtein_dfa(&word, max_edits, true)?;
        Ok(Self { dfa, max_edits })
    }

    /// Returns `true` when `candidate` is within the configured edit budget of
    /// the term.
    pub fn matches(&self, candidate: &str) -> bool {
        let mut state = self.dfa.start;
        for character in candidate.chars() {
            let label = character as i32;
            let current = &self.dfa.states[state];
            state = *current.transitions.get(&label).unwrap_or(&current.other);
        }
        self.dfa.states[state].accepting
    }

    /// Returns the maximum number of edits this automaton accepts.
    pub fn max_edits(&self) -> u8 {
        self.max_edits
    }
}

/// Builds the deterministic DFA accepting every label sequence within
/// `max_edits` edits of `word`.
///
/// The NFA tracks `(word position, edits spent)`, with an extra transposition
/// state when `transpositions` is set, and is determinised by subset
/// construction. Labels that occur in the word get their own transition; every
/// other label shares one, which [`levenshtein_automaton`] later turns into
/// label ranges.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when subset construction would exceed the
/// internal DFA state cap.
fn build_levenshtein_dfa(
    word: &[i32],
    max_edits: u8,
    transpositions: bool,
) -> Result<LevenshteinDfa> {
    let mut alphabet: Vec<i32> = word.to_vec();
    alphabet.sort_unstable();
    alphabet.dedup();

    let start_set = epsilon_closure(
        word.len(),
        max_edits,
        vec![NfaState::Position { pos: 0, edits: 0 }],
    );
    let mut sets: Vec<Vec<NfaState>> = vec![start_set.clone()];
    let mut indices: HashMap<Vec<NfaState>, usize> = HashMap::new();
    indices.insert(start_set, 0);

    let mut queue: VecDeque<usize> = VecDeque::new();
    queue.push_back(0);
    let mut states: Vec<DfaState> = Vec::new();

    while let Some(state_index) = queue.pop_front() {
        let set = sets[state_index].clone();
        let mut transitions = HashMap::with_capacity(alphabet.len());
        for &label in &alphabet {
            let next = advance(word, max_edits, transpositions, &set, Some(label));
            let next_index = intern(next, &mut sets, &mut indices, &mut queue)?;
            transitions.insert(label, next_index);
        }
        let other = advance(word, max_edits, transpositions, &set, None);
        let other_index = intern(other, &mut sets, &mut indices, &mut queue)?;
        let accepting = set
            .iter()
            .any(|state| matches!(state, NfaState::Position { pos, .. } if *pos == word.len()));
        states.push(DfaState {
            transitions,
            other: other_index,
            accepting,
        });
    }

    Ok(LevenshteinDfa { states, start: 0 })
}

/// Registers `next` as a DFA state, creating it when unseen.
///
/// Returns [`Error::IllegalArgument`] when the state cap would be exceeded.
fn intern(
    next: Vec<NfaState>,
    sets: &mut Vec<Vec<NfaState>>,
    indices: &mut HashMap<Vec<NfaState>, usize>,
    queue: &mut VecDeque<usize>,
) -> Result<usize> {
    if let Some(&index) = indices.get(&next) {
        return Ok(index);
    }
    if sets.len() >= MAX_DFA_STATES {
        return Err(Error::illegal_argument(format!(
            "Levenshtein automaton exceeded {MAX_DFA_STATES} DFA states"
        )));
    }
    let index = sets.len();
    indices.insert(next.clone(), index);
    sets.push(next);
    queue.push_back(index);
    Ok(index)
}

/// Consumes one candidate label (or any label not in the word when `input` is
/// `None`) and returns the epsilon-closed successor NFA states.
fn advance(
    word: &[i32],
    max_edits: u8,
    transpositions: bool,
    states: &[NfaState],
    input: Option<i32>,
) -> Vec<NfaState> {
    epsilon_closure(
        word.len(),
        max_edits,
        raw_step(word, max_edits, transpositions, states, input),
    )
}

/// Computes the raw NFA successors of `states` for one input label.
fn raw_step(
    word: &[i32],
    max_edits: u8,
    transpositions: bool,
    states: &[NfaState],
    input: Option<i32>,
) -> Vec<NfaState> {
    let mut next = BTreeSet::new();
    for &state in states {
        match state {
            NfaState::Position { pos, edits } => {
                if pos < word.len() && input == Some(word[pos]) {
                    next.insert(NfaState::Position {
                        pos: pos + 1,
                        edits,
                    });
                }
                if edits < max_edits {
                    // Insertion: consume the candidate label, stay put.
                    next.insert(NfaState::Position {
                        pos,
                        edits: edits + 1,
                    });
                }
                if edits < max_edits && pos < word.len() && input != Some(word[pos]) {
                    // Substitution: consume the candidate label and the word label.
                    next.insert(NfaState::Position {
                        pos: pos + 1,
                        edits: edits + 1,
                    });
                }
                if transpositions
                    && edits < max_edits
                    && pos + 1 < word.len()
                    && word[pos] != word[pos + 1]
                    && input == Some(word[pos + 1])
                {
                    // Begin an adjacent transposition of word[pos] and word[pos + 1].
                    next.insert(NfaState::Transposition { pos, edits });
                }
            }
            NfaState::Transposition { pos, edits } => {
                if pos < word.len() && input == Some(word[pos]) {
                    next.insert(NfaState::Position {
                        pos: pos + 2,
                        edits: edits + 1,
                    });
                }
            }
        }
    }
    next.into_iter().collect()
}

/// Expands deletion transitions: deleting a word label is free of input but
/// costs one edit, so it is modelled as an epsilon move.
fn epsilon_closure(term_len: usize, max_edits: u8, seeds: Vec<NfaState>) -> Vec<NfaState> {
    let mut closed = BTreeSet::new();
    let mut stack = seeds;
    while let Some(state) = stack.pop() {
        if !closed.insert(state) {
            continue;
        }
        if let NfaState::Position { pos, edits } = state
            && edits < max_edits
            && pos < term_len
        {
            stack.push(NfaState::Position {
                pos: pos + 1,
                edits: edits + 1,
            });
        }
    }
    closed.into_iter().collect()
}

/// Builds an [`Automaton`] accepting every label sequence within `max_edits`
/// edits of `word`, preceded by the exact `prefix` — Lucene's
/// `LevenshteinAutomata.toAutomaton`.
///
/// `alpha_max` is the largest label in the automaton's alphabet: labels above
/// it have no outgoing transition, exactly as Lucene's `alphaMax` constructor
/// argument defines. Every label in `word` and `prefix` must be at most
/// `alpha_max`. `transpositions` selects optimal string alignment (an adjacent
/// transpose counts as one edit) rather than classic Levenshtein.
///
/// With `max_edits` zero the result accepts exactly `prefix` followed by
/// `word`; otherwise the prefix is matched exactly and the word fuzzily, and
/// unreachable states are dropped.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when `max_edits` is above
/// [`MAX_SUPPORTED_EDITS`], when a label exceeds `alpha_max`, or when subset
/// construction would exceed the state cap.
pub fn levenshtein_automaton(
    word: &[i32],
    alpha_max: i32,
    transpositions: bool,
    max_edits: u8,
    prefix: &[i32],
) -> Result<Automaton> {
    if max_edits > MAX_SUPPORTED_EDITS {
        return Err(Error::illegal_argument(format!(
            "max_edits must be at most {MAX_SUPPORTED_EDITS}, got {max_edits}"
        )));
    }
    for &label in word.iter().chain(prefix) {
        if label > alpha_max {
            return Err(Error::illegal_argument(format!(
                "alpha_max {alpha_max} exceeded by symbol {label}"
            )));
        }
    }

    let mut alphabet: Vec<i32> = word.to_vec();
    alphabet.sort_unstable();
    alphabet.dedup();

    // With no edits the whole key must match exactly.
    if max_edits == 0 {
        let labels: Vec<i32> = prefix.iter().chain(word).copied().collect();
        return Ok(make_string(&labels));
    }

    let dfa = build_levenshtein_dfa(word, max_edits, transpositions)?;

    // The automaton lays the exact prefix out as a chain of states and then
    // continues into the fuzzy DFA, so the prefix states and the DFA's own
    // states share one numbering.
    let prefix_len = prefix.len() as i32;
    let mut automaton = Automaton::new();
    for _ in 0..prefix_len {
        automaton.create_state();
    }
    for _ in 1..dfa.states.len() {
        automaton.create_state();
    }

    for (index, state) in dfa.states.iter().enumerate() {
        automaton.set_accept(prefix_len + index as i32, state.accepting);
    }
    for (index, &label) in prefix.iter().enumerate() {
        automaton.add_transition(index as i32, index as i32 + 1, label, label);
    }
    for (index, state) in dfa.states.iter().enumerate() {
        let source = prefix_len + index as i32;
        for (&label, &dest) in &state.transitions {
            automaton.add_transition(source, prefix_len + dest as i32, label, label);
        }
        // Every label in `[0, alpha_max]` that is not in the word shares the
        // "other" transition, so it is emitted as the gaps between the sorted
        // alphabet labels.
        let other = prefix_len + state.other as i32;
        let mut lower = 0i32;
        for &label in &alphabet {
            if label > lower {
                automaton.add_transition(source, other, lower, label - 1);
            }
            lower = label + 1;
        }
        if lower <= alpha_max {
            automaton.add_transition(source, other, lower, alpha_max);
        }
    }
    for state in 0..automaton.num_states() as i32 {
        automaton.finish_state(state);
    }

    Ok(remove_dead_states(&automaton))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Optimal string alignment distance: insert, delete, substitute and
    /// adjacent transposition each cost one edit, without editing a substring
    /// twice.
    fn reference_distance(term: &str, candidate: &str) -> usize {
        let term: Vec<char> = term.chars().collect();
        let candidate: Vec<char> = candidate.chars().collect();
        let mut distances = vec![vec![0usize; candidate.len() + 1]; term.len() + 1];
        for (index, row) in distances.iter_mut().enumerate() {
            row[0] = index;
        }
        for (index, cell) in distances[0].iter_mut().enumerate() {
            *cell = index;
        }
        for i in 1..=term.len() {
            for j in 1..=candidate.len() {
                let substitution = usize::from(term[i - 1] != candidate[j - 1]);
                let mut best = (distances[i - 1][j] + 1)
                    .min(distances[i][j - 1] + 1)
                    .min(distances[i - 1][j - 1] + substitution);
                if i > 1
                    && j > 1
                    && term[i - 1] == candidate[j - 2]
                    && term[i - 2] == candidate[j - 1]
                {
                    best = best.min(distances[i - 2][j - 2] + 1);
                }
                distances[i][j] = best;
            }
        }
        distances[term.len()][candidate.len()]
    }

    const TERMS: &[&str] = &["", "a", "ab", "abc", "abcd", "hello", "kitten"];
    const CANDIDATES: &[&str] = &[
        "", "a", "b", "ab", "ba", "abc", "acb", "bac", "ca", "abcd", "abdc", "xbc", "axc", "abx",
        "xabc", "abcx", "xyz", "kitten", "sitten", "sitting", "hello", "hallo", "helo", "helloo",
    ];

    #[test]
    fn matches_reference_distance_for_every_budget() {
        for edits in 0..=MAX_SUPPORTED_EDITS {
            for term in TERMS {
                let automaton = LevenshteinAutomata::new(term, edits).expect("valid automaton");
                assert_eq!(automaton.max_edits(), edits);
                for candidate in CANDIDATES {
                    let expected = reference_distance(term, candidate) <= usize::from(edits);
                    assert_eq!(
                        automaton.matches(candidate),
                        expected,
                        "term={term:?} candidate={candidate:?} edits={edits}"
                    );
                }
            }
        }
    }

    #[test]
    fn transposition_is_a_single_edit() {
        let no_edits = LevenshteinAutomata::new("ab", 0).expect("valid automaton");
        assert!(!no_edits.matches("ba"));

        let one_edit = LevenshteinAutomata::new("ab", 1).expect("valid automaton");
        assert!(one_edit.matches("ba"));
        assert!(one_edit.matches("ab"));
        assert!(!one_edit.matches("cd"));
    }

    #[test]
    fn exact_and_near_miss_cases() {
        let automaton = LevenshteinAutomata::new("abc", 1).expect("valid automaton");
        assert!(automaton.matches("abc"));
        assert!(automaton.matches("ab"));
        assert!(automaton.matches("abcd"));
        assert!(automaton.matches("axc"));
        assert!(automaton.matches("acb"));
        assert!(!automaton.matches("xyz"));
    }

    #[test]
    fn rejects_edit_budget_above_two() {
        assert!(LevenshteinAutomata::new("abc", 0).is_ok());
        assert!(LevenshteinAutomata::new("abc", 2).is_ok());
        assert!(LevenshteinAutomata::new("abc", 3).is_err());
    }

    #[test]
    fn long_repeated_term_stays_within_state_cap() {
        let term = "a".repeat(64);
        let automaton =
            LevenshteinAutomata::new(&term, 2).expect("long term constructs within the cap");
        assert!(automaton.matches(&term));
        assert!(automaton.matches(&"a".repeat(66)));
        assert!(!automaton.matches(&"a".repeat(67)));
        assert!(!automaton.matches(""));
    }

    /// The code points of `text`, as the automaton's labels.
    fn labels(text: &str) -> Vec<i32> {
        text.chars().map(|character| character as i32).collect()
    }

    #[test]
    fn automaton_accepts_the_same_language_as_the_matcher() {
        for edits in 0..=MAX_SUPPORTED_EDITS {
            for term in TERMS {
                let automaton =
                    levenshtein_automaton(&labels(term), MAX_CODE_POINT, true, edits, &[])
                        .expect("valid automaton");
                let runner = RunAutomaton::new(automaton);
                for candidate in CANDIDATES {
                    let matcher = LevenshteinAutomata::new(term, edits).expect("valid automaton");
                    assert_eq!(
                        runner.run(&labels(candidate)),
                        matcher.matches(candidate),
                        "term={term:?} candidate={candidate:?} edits={edits}"
                    );
                }
            }
        }
    }

    #[test]
    fn automaton_matches_the_prefix_exactly() {
        // The exact prefix `a` then a fuzzy `bc`.
        let automaton = levenshtein_automaton(&labels("bc"), MAX_CODE_POINT, true, 1, &labels("a"))
            .expect("valid automaton");
        let runner = RunAutomaton::new(automaton);
        assert!(runner.run(&labels("abc")));
        assert!(runner.run(&labels("axc")));
        assert!(runner.run(&labels("ab")));
        // The prefix itself may not be edited away.
        assert!(!runner.run(&labels("xbc")));
        assert!(!runner.run(&labels("bc")));
    }

    #[test]
    fn no_edits_accepts_exactly_prefix_then_word() {
        let automaton = levenshtein_automaton(&labels("bc"), MAX_CODE_POINT, true, 0, &labels("a"))
            .expect("valid automaton");
        let runner = RunAutomaton::new(automaton);
        assert!(runner.run(&labels("abc")));
        assert!(!runner.run(&labels("axc")));
        assert!(!runner.run(&labels("ab")));
    }

    #[test]
    fn labels_above_alpha_max_have_no_transition() {
        // `alpha_max` 255 as the byte alphabet: a Latin-1 label is in range,
        // anything above it has no transition at all.
        let automaton = levenshtein_automaton(&labels("ab"), 255, true, 1, &[]).expect("valid");
        let runner = RunAutomaton::new(automaton);
        assert!(runner.run(&labels("a\u{e9}")));
        assert!(!runner.run(&labels("a\u{100}")));
    }

    #[test]
    fn automaton_rejects_a_budget_above_two_or_a_label_above_alpha() {
        assert!(levenshtein_automaton(&labels("ab"), MAX_CODE_POINT, true, 3, &[]).is_err());
        assert!(levenshtein_automaton(&labels("ab"), 255, true, 1, &[]).is_ok());
        assert!(levenshtein_automaton(&labels("a\u{100}"), 255, true, 1, &[]).is_err());
    }
}
