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

pub use operations::{
    Automaton, MAX_CODE_POINT, MAX_DETERMINIZED_STATES, RunAutomaton, Transition, from_strings,
    get_common_prefix, get_finite_strings, get_finite_strings_limited, get_singleton,
    is_empty_string, is_finite, minimize, plus, remove_dead_states, same_language,
};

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
    /// Transitions for characters that occur somewhere in the term.
    transitions: HashMap<char, usize>,
    /// Transition used for every character that does not occur in the term.
    other: usize,
    /// Whether reaching this state means the candidate is accepted.
    accepting: bool,
}

/// A deterministic Levenshtein automaton for one fixed term.
///
/// Build one with [`LevenshteinAutomata::new`] and query candidates with
/// [`LevenshteinAutomata::matches`].
#[derive(Clone, Debug)]
pub struct LevenshteinAutomata {
    states: Vec<DfaState>,
    start: usize,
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

        let term: Vec<char> = term.chars().collect();
        let mut alphabet: Vec<char> = term.clone();
        alphabet.sort_unstable();
        alphabet.dedup();

        let start_set = epsilon_closure(
            term.len(),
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
            for &ch in &alphabet {
                let next = advance(&term, max_edits, &set, Some(ch));
                let next_index = intern(next, &mut sets, &mut indices, &mut queue)?;
                transitions.insert(ch, next_index);
            }
            let other = advance(&term, max_edits, &set, None);
            let other_index = intern(other, &mut sets, &mut indices, &mut queue)?;
            let accepting = set
                .iter()
                .any(|state| matches!(state, NfaState::Position { pos, .. } if *pos == term.len()));
            states.push(DfaState {
                transitions,
                other: other_index,
                accepting,
            });
        }

        Ok(Self {
            states,
            start: 0,
            max_edits,
        })
    }

    /// Returns `true` when `candidate` is within the configured edit budget of
    /// the term.
    pub fn matches(&self, candidate: &str) -> bool {
        let mut state = self.start;
        for ch in candidate.chars() {
            let current = &self.states[state];
            state = *current.transitions.get(&ch).unwrap_or(&current.other);
        }
        self.states[state].accepting
    }

    /// Returns the maximum number of edits this automaton accepts.
    pub fn max_edits(&self) -> u8 {
        self.max_edits
    }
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

/// Consumes one candidate character (or any character not in the term when
/// `input` is `None`) and returns the epsilon-closed successor NFA states.
fn advance(
    term: &[char],
    max_edits: u8,
    states: &[NfaState],
    input: Option<char>,
) -> Vec<NfaState> {
    epsilon_closure(
        term.len(),
        max_edits,
        raw_step(term, max_edits, states, input),
    )
}

/// Computes the raw NFA successors of `states` for one input character.
fn raw_step(
    term: &[char],
    max_edits: u8,
    states: &[NfaState],
    input: Option<char>,
) -> Vec<NfaState> {
    let mut next = BTreeSet::new();
    for &state in states {
        match state {
            NfaState::Position { pos, edits } => {
                if pos < term.len() && input == Some(term[pos]) {
                    next.insert(NfaState::Position {
                        pos: pos + 1,
                        edits,
                    });
                }
                if edits < max_edits {
                    // Insertion: consume the candidate character, stay put.
                    next.insert(NfaState::Position {
                        pos,
                        edits: edits + 1,
                    });
                }
                if edits < max_edits && pos < term.len() && input != Some(term[pos]) {
                    // Substitution: consume the candidate character and the term character.
                    next.insert(NfaState::Position {
                        pos: pos + 1,
                        edits: edits + 1,
                    });
                }
                if edits < max_edits
                    && pos + 1 < term.len()
                    && term[pos] != term[pos + 1]
                    && input == Some(term[pos + 1])
                {
                    // Begin an adjacent transposition of term[pos] and term[pos + 1].
                    next.insert(NfaState::Transposition { pos, edits });
                }
            }
            NfaState::Transposition { pos, edits } => {
                if pos < term.len() && input == Some(term[pos]) {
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

/// Expands deletion transitions: deleting a term character is free of input
/// but costs one edit, so it is modelled as an epsilon move.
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
}
