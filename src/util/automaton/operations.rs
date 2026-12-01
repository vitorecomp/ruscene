//! Core finite-state automaton types and operations, a port of the matching
//! subset of Lucene's `org.apache.lucene.util.automaton`
//! (`Automaton`, `Transition`, `Operations`, `RunAutomaton`).
//!
//! An [`Automaton`] is a set of integer states with `[min, max]` inclusive
//! label ranges on each transition, over the Unicode code point alphabet
//! `[0, MAX_CODE_POINT]`. Determinism is a caller invariant maintained by
//! [`Automaton::finish_state`]: transitions leaving one state are sorted and
//! disjoint.

use std::collections::{HashMap, VecDeque};

use crate::error::{Error, Result};

/// The largest label: the Unicode code point maximum.
pub const MAX_CODE_POINT: i32 = 0x10_FFFF;

/// Upper bound on determinized states, keeping subset construction bounded.
pub const MAX_DETERMINIZED_STATES: usize = 10_000;

/// A transition over the inclusive label range `[min, max]` to `dest`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    /// Smallest label accepted by the transition.
    pub min: i32,
    /// Largest label accepted by the transition.
    pub max: i32,
    /// Destination state.
    pub dest: i32,
}

/// The accept flag and outgoing transitions of one state.
#[derive(Clone, Debug, Default)]
struct State {
    accept: bool,
    transitions: Vec<Transition>,
}

/// A finite-state automaton over code point labels.
///
/// State `0` is the initial state. Build one with [`Automaton::new`],
/// [`Automaton::create_state`], [`Automaton::add_transition`] and
/// [`Automaton::finish_state`].
#[derive(Clone, Debug)]
pub struct Automaton {
    states: Vec<State>,
}

impl Default for Automaton {
    fn default() -> Self {
        Self::new()
    }
}

impl Automaton {
    /// A new automaton holding a single, non-accepting initial state.
    pub fn new() -> Self {
        Automaton {
            states: vec![State::default()],
        }
    }

    /// The number of states.
    pub fn num_states(&self) -> usize {
        self.states.len()
    }

    /// Adds a fresh state and returns its index.
    pub fn create_state(&mut self) -> i32 {
        self.states.push(State::default());
        (self.states.len() - 1) as i32
    }

    /// Sets whether `state` is accepting.
    pub fn set_accept(&mut self, state: i32, accept: bool) {
        self.states[state as usize].accept = accept;
    }

    /// Whether `state` is accepting.
    pub fn is_accept(&self, state: i32) -> bool {
        self.states[state as usize].accept
    }

    /// Appends a raw transition `[min, max] -> dest` leaving `source`.
    ///
    /// The transition is not sorted or merged; call
    /// [`Automaton::finish_state`] once all transitions of `source` are added.
    ///
    /// # Panics
    ///
    /// Panics when `min > max` or when `dest` does not name an existing state.
    pub fn add_transition(&mut self, source: i32, dest: i32, min: i32, max: i32) {
        assert!(min <= max, "transition min must not exceed max");
        assert!(
            usize::try_from(dest).is_ok_and(|dest| dest < self.states.len()),
            "transition dest out of range"
        );
        self.states[source as usize]
            .transitions
            .push(Transition { min, max, dest });
    }

    /// Sorts and merges the transitions leaving `state`.
    ///
    /// Adjacent or overlapping ranges with the same destination are coalesced.
    pub fn finish_state(&mut self, state: i32) {
        let transitions = &mut self.states[state as usize].transitions;
        transitions.sort_unstable_by_key(|t| (t.min, t.max));
        let mut merged: Vec<Transition> = Vec::with_capacity(transitions.len());
        for transition in transitions.iter().copied() {
            if let Some(last) = merged.last_mut()
                && transition.dest == last.dest
                && transition.min <= last.max.saturating_add(1)
            {
                last.max = last.max.max(transition.max);
                continue;
            }
            merged.push(transition);
        }
        *transitions = merged;
    }

    /// The outgoing transitions of `state`, sorted and disjoint.
    pub fn transitions(&self, state: i32) -> &[Transition] {
        &self.states[state as usize].transitions
    }

    /// Whether every state's transitions are sorted and disjoint.
    ///
    /// [`RunAutomaton`] (and therefore the search
    /// [`AutomatonQuery`](crate::search::AutomatonQuery)) requires a
    /// deterministic automaton. Everything produced by [`finish_state`](Self::finish_state)
    /// satisfies this, as do all the operations in this module and
    /// `regexp::compile`; this reports whether a hand-built automaton does.
    pub fn is_deterministic(&self) -> bool {
        self.states.iter().all(|state| {
            state
                .transitions
                .windows(2)
                .all(|pair| pair[0].max < pair[1].min)
        })
    }

    /// The destination reached from `state` on `label`, or `None` when dead.
    pub fn step(&self, state: i32, label: i32) -> Option<i32> {
        let transitions = self.transitions(state);
        let mut low = 0usize;
        let mut high = transitions.len();
        while low < high {
            let mid = (low + high) / 2;
            if transitions[mid].min <= label {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        if low == 0 {
            return None;
        }
        let candidate = transitions[low - 1];
        (label <= candidate.max).then_some(candidate.dest)
    }
}

/// Interns a subset of NFA states, creating the matching result state.
fn intern_subset(
    dests: &[i32],
    sets: &mut Vec<Vec<i32>>,
    index: &mut HashMap<Vec<i32>, i32>,
    work: &mut VecDeque<i32>,
    result: &mut Automaton,
    max_states: usize,
) -> Result<i32> {
    if let Some(&id) = index.get(dests) {
        return Ok(id);
    }
    if sets.len() >= max_states {
        return Err(Error::illegal_argument(format!(
            "determinize exceeded {max_states} states"
        )));
    }
    let id = sets.len() as i32;
    sets.push(dests.to_vec());
    index.insert(dests.to_vec(), id);
    work.push_back(id);
    result.create_state();
    Ok(id)
}

/// Determinizes `automaton` through subset construction, splitting ranges at
/// every boundary so the result is deterministic.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when more than `max_states` states are
/// reachable.
pub fn determinize(automaton: &Automaton, max_states: usize) -> Result<Automaton> {
    let mut sets: Vec<Vec<i32>> = vec![vec![0]];
    let mut index: HashMap<Vec<i32>, i32> = HashMap::new();
    index.insert(vec![0], 0);
    let mut work: VecDeque<i32> = VecDeque::new();
    work.push_back(0);

    let mut result = Automaton::new();

    while let Some(set_id) = work.pop_front() {
        let set = sets[set_id as usize].clone();
        let accept = set.iter().any(|&state| automaton.is_accept(state));
        result.set_accept(set_id, accept);

        let mut points: Vec<i32> = Vec::new();
        for &state in &set {
            for transition in automaton.transitions(state) {
                points.push(transition.min);
                points.push(transition.max.saturating_add(1));
            }
        }
        if points.is_empty() {
            continue;
        }
        points.sort_unstable();
        points.dedup();

        for window in 0..points.len().saturating_sub(1) {
            let lo = points[window];
            if lo > MAX_CODE_POINT {
                break;
            }
            let hi = points[window + 1].saturating_sub(1).min(MAX_CODE_POINT);
            if hi < lo {
                continue;
            }
            let mut dests: Vec<i32> = Vec::new();
            for &state in &set {
                for transition in automaton.transitions(state) {
                    if transition.min <= lo && lo <= transition.max {
                        dests.push(transition.dest);
                    }
                }
            }
            if dests.is_empty() {
                continue;
            }
            dests.sort_unstable();
            dests.dedup();
            let target = intern_subset(
                &dests,
                &mut sets,
                &mut index,
                &mut work,
                &mut result,
                max_states,
            )?;
            result.add_transition(set_id, target, lo, hi);
        }
        result.finish_state(set_id);
    }

    Ok(result)
}

/// Whether no accepted string exists (no accepting state is reachable).
pub fn is_empty(automaton: &Automaton) -> bool {
    let mut seen = vec![false; automaton.num_states()];
    seen[0] = true;
    let mut stack = vec![0i32];
    while let Some(state) = stack.pop() {
        if automaton.is_accept(state) {
            return false;
        }
        for transition in automaton.transitions(state) {
            let dest = transition.dest as usize;
            if !seen[dest] {
                seen[dest] = true;
                stack.push(transition.dest);
            }
        }
    }
    true
}

/// Whether every reachable state accepts and its transitions cover the whole
/// alphabet `[0, MAX_CODE_POINT]` without gaps.
pub fn is_total(automaton: &Automaton) -> bool {
    let mut seen = vec![false; automaton.num_states()];
    seen[0] = true;
    let mut stack = vec![0i32];
    while let Some(state) = stack.pop() {
        if !automaton.is_accept(state) {
            return false;
        }
        let mut expected = 0i32;
        for transition in automaton.transitions(state) {
            if transition.min != expected {
                return false;
            }
            expected = transition.max.saturating_add(1);
            let dest = transition.dest as usize;
            if !seen[dest] {
                seen[dest] = true;
                stack.push(transition.dest);
            }
        }
        if expected != MAX_CODE_POINT + 1 {
            return false;
        }
    }
    true
}

/// Adds a single dead state so every state has transitions covering the whole
/// alphabet. The input must be deterministic (debug-asserted).
pub fn totalize(automaton: &Automaton) -> Automaton {
    debug_assert!(
        automaton.is_deterministic(),
        "totalize requires a deterministic automaton"
    );
    let mut result = automaton.clone();
    let dead = result.create_state();
    for state in 0..result.num_states() as i32 {
        let current: Vec<Transition> = result.transitions(state).to_vec();
        let mut expected = 0i32;
        let mut gaps: Vec<Transition> = Vec::new();
        for transition in current {
            if transition.min > expected {
                gaps.push(Transition {
                    min: expected,
                    max: transition.min - 1,
                    dest: dead,
                });
            }
            expected = transition.max.saturating_add(1);
        }
        if expected <= MAX_CODE_POINT {
            gaps.push(Transition {
                min: expected,
                max: MAX_CODE_POINT,
                dest: dead,
            });
        }
        for gap in gaps {
            result.add_transition(state, gap.dest, gap.min, gap.max);
        }
        result.finish_state(state);
    }
    result
}

/// Complements `automaton`: the language of all strings it does not accept.
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap error.
pub fn complement(automaton: &Automaton) -> Result<Automaton> {
    let mut complete = totalize(&determinize(automaton, MAX_DETERMINIZED_STATES)?);
    for state in 0..complete.num_states() as i32 {
        let accept = complete.is_accept(state);
        complete.set_accept(state, !accept);
    }
    Ok(complete)
}

fn copy_into(result: &mut Automaton, source: &Automaton, offset: i32) {
    for state in 0..source.num_states() as i32 {
        result.set_accept(offset + state, source.is_accept(state));
        for transition in source.transitions(state) {
            result.add_transition(
                offset + state,
                offset + transition.dest,
                transition.min,
                transition.max,
            );
        }
    }
}

/// The union of two languages.
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap error.
pub fn union(first: &Automaton, second: &Automaton) -> Result<Automaton> {
    let mut result = Automaton::new();
    let first_offset = 1;
    for _ in 0..first.num_states() {
        result.create_state();
    }
    let second_offset = 1 + first.num_states() as i32;
    for _ in 0..second.num_states() {
        result.create_state();
    }
    copy_into(&mut result, first, first_offset);
    copy_into(&mut result, second, second_offset);
    for transition in first.transitions(0) {
        result.add_transition(
            0,
            first_offset + transition.dest,
            transition.min,
            transition.max,
        );
    }
    for transition in second.transitions(0) {
        result.add_transition(
            0,
            second_offset + transition.dest,
            transition.min,
            transition.max,
        );
    }
    let accept = first.is_accept(0) || second.is_accept(0);
    result.set_accept(0, accept);
    for state in 0..result.num_states() as i32 {
        result.finish_state(state);
    }
    determinize(&result, MAX_DETERMINIZED_STATES)
}

/// The intersection of two languages.
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap error from the inputs.
pub fn intersection(first: &Automaton, second: &Automaton) -> Result<Automaton> {
    let first = determinize(first, MAX_DETERMINIZED_STATES)?;
    let second = determinize(second, MAX_DETERMINIZED_STATES)?;

    let mut result = Automaton::new();
    let mut ids: HashMap<(i32, i32), i32> = HashMap::new();
    let mut order: Vec<(i32, i32)> = vec![(0, 0)];
    ids.insert((0, 0), 0);
    let mut work: VecDeque<(i32, i32)> = VecDeque::new();
    work.push_back((0, 0));

    while let Some(pair) = work.pop_front() {
        let id = ids[&pair];
        result.set_accept(id, first.is_accept(pair.0) && second.is_accept(pair.1));
        for left in first.transitions(pair.0) {
            for right in second.transitions(pair.1) {
                let lo = left.min.max(right.min);
                let hi = left.max.min(right.max);
                if lo > hi {
                    continue;
                }
                let dest_pair = (left.dest, right.dest);
                let dest = if let Some(&existing) = ids.get(&dest_pair) {
                    existing
                } else {
                    let new_id = order.len() as i32;
                    ids.insert(dest_pair, new_id);
                    order.push(dest_pair);
                    work.push_back(dest_pair);
                    result.create_state();
                    new_id
                };
                result.add_transition(id, dest, lo, hi);
            }
        }
        result.finish_state(id);
    }

    Ok(result)
}

/// The concatenation of two languages.
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap error.
pub fn concatenate(first: &Automaton, second: &Automaton) -> Result<Automaton> {
    let mut result = Automaton::new();
    for _ in 1..first.num_states() {
        result.create_state();
    }
    let second_offset = first.num_states() as i32;
    for _ in 0..second.num_states() {
        result.create_state();
    }
    copy_into(&mut result, first, 0);
    copy_into(&mut result, second, second_offset);
    let second_start_accept = second.is_accept(0);
    for state in 0..first.num_states() as i32 {
        if first.is_accept(state) {
            result.set_accept(state, second_start_accept);
            for transition in second.transitions(0) {
                result.add_transition(
                    state,
                    second_offset + transition.dest,
                    transition.min,
                    transition.max,
                );
            }
        }
    }
    for state in 0..result.num_states() as i32 {
        result.finish_state(state);
    }
    determinize(&result, MAX_DETERMINIZED_STATES)
}

/// The language accepting `automaton`'s language zero or one times.
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap error.
pub fn optional(automaton: &Automaton) -> Result<Automaton> {
    let mut result = Automaton::new();
    for _ in 0..automaton.num_states() {
        result.create_state();
    }
    for transition in automaton.transitions(0) {
        result.add_transition(0, 1 + transition.dest, transition.min, transition.max);
    }
    result.set_accept(0, true);
    copy_into(&mut result, automaton, 1);
    for state in 0..result.num_states() as i32 {
        result.finish_state(state);
    }
    determinize(&result, MAX_DETERMINIZED_STATES)
}

/// The Kleene star of `automaton`'s language (zero or more repetitions).
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap error.
pub fn repeat(automaton: &Automaton) -> Result<Automaton> {
    // A fresh accepting start state is the star's initial state; the original
    // states keep their accept flags (in particular the original start is NOT
    // forced accepting), and each accepting state loops back into the original
    // start's successors.
    let mut result = Automaton::new();
    for _ in 0..automaton.num_states() {
        result.create_state();
    }
    result.set_accept(0, true);
    for transition in automaton.transitions(0) {
        result.add_transition(0, 1 + transition.dest, transition.min, transition.max);
    }
    copy_into(&mut result, automaton, 1);
    for state in 0..automaton.num_states() as i32 {
        if automaton.is_accept(state) {
            for transition in automaton.transitions(0) {
                result.add_transition(
                    1 + state,
                    1 + transition.dest,
                    transition.min,
                    transition.max,
                );
            }
        }
    }
    for state in 0..result.num_states() as i32 {
        result.finish_state(state);
    }
    determinize(&result, MAX_DETERMINIZED_STATES)
}

/// The language accepted by `first` but not by `second`.
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap errors.
pub fn minus(first: &Automaton, second: &Automaton) -> Result<Automaton> {
    intersection(first, &complement(second)?)
}

/// Removes states from which no accepting state is reachable, and states not
/// reachable from the start. The result accepts the same language.
///
/// Transitions into a removed state are dropped: from a kept state they could
/// only lead to strings that are never accepted. The start state is always kept,
/// so an empty language stays representable as a single non-accepting state.
pub fn remove_dead_states(automaton: &Automaton) -> Automaton {
    let num_states = automaton.num_states();

    // Co-accessible states: those that can reach an accepting state.
    let mut reverse: Vec<Vec<i32>> = vec![Vec::new(); num_states];
    for state in 0..num_states as i32 {
        for transition in automaton.transitions(state) {
            reverse[transition.dest as usize].push(state);
        }
    }
    let mut live = vec![false; num_states];
    let mut stack: Vec<i32> = Vec::new();
    for state in 0..num_states as i32 {
        if automaton.is_accept(state) {
            live[state as usize] = true;
            stack.push(state);
        }
    }
    while let Some(state) = stack.pop() {
        for &predecessor in &reverse[state as usize] {
            if !live[predecessor as usize] {
                live[predecessor as usize] = true;
                stack.push(predecessor);
            }
        }
    }

    // States reachable from the start.
    let mut reachable = vec![false; num_states];
    reachable[0] = true;
    let mut stack = vec![0i32];
    while let Some(state) = stack.pop() {
        for transition in automaton.transitions(state) {
            if !reachable[transition.dest as usize] {
                reachable[transition.dest as usize] = true;
                stack.push(transition.dest);
            }
        }
    }

    let kept = |state: i32| reachable[state as usize] && live[state as usize];

    // Renumber the kept states, pinning the start to index 0.
    let mut remap = vec![usize::MAX; num_states];
    let mut result = Automaton::new();
    remap[0] = 0;
    let mut next = 1usize;
    for (state, slot) in remap.iter_mut().enumerate().skip(1) {
        if kept(state as i32) {
            result.create_state();
            *slot = next;
            next += 1;
        }
    }

    for state in 0..num_states {
        if remap[state] == usize::MAX {
            continue;
        }
        let source = remap[state] as i32;
        result.set_accept(source, automaton.is_accept(state as i32));
        for transition in automaton.transitions(state as i32) {
            let dest = transition.dest as usize;
            if remap[dest] == usize::MAX {
                continue;
            }
            result.add_transition(source, remap[dest] as i32, transition.min, transition.max);
        }
        result.finish_state(source);
    }
    result
}

/// Whether the automaton accepts the empty string.
///
/// Lucene's `Operations.isEmptyString`: the start state is accepting, so the
/// empty label sequence is accepted.
pub fn is_empty_string(automaton: &Automaton) -> bool {
    automaton.is_accept(0)
}

/// Reduces `automaton` to a minimal deterministic automaton for its language.
///
/// Dead states are removed and equivalent states are merged, so the result has
/// no unreachable or indistinguishable states. The input is determinized first,
/// so a nondeterministic automaton is accepted; the result is always
/// deterministic and accepts exactly the same language.
///
/// # Errors
///
/// Propagates the [`determinize`] state-cap error.
pub fn minimize(automaton: &Automaton) -> Result<Automaton> {
    let automaton = remove_dead_states(&determinize(automaton, MAX_DETERMINIZED_STATES)?);
    let num_states = automaton.num_states();

    // The label boundaries partition the alphabet into intervals on which every
    // state's successor is constant.
    let mut boundaries: Vec<i32> = Vec::new();
    for state in 0..num_states as i32 {
        for transition in automaton.transitions(state) {
            boundaries.push(transition.min);
            boundaries.push(transition.max.saturating_add(1));
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    let intervals: Vec<(i32, i32)> = (0..boundaries.len().saturating_sub(1))
        .map(|window| (boundaries[window], boundaries[window + 1] - 1))
        .collect();

    // Moore's refinement: start from the accept / non-accept split and split any
    // block whose states disagree on a successor's block.
    let mut class: Vec<usize> = (0..num_states)
        .map(|state| usize::from(automaton.is_accept(state as i32)))
        .collect();
    let mut class_count = if class.contains(&1) { 2 } else { 1 };

    loop {
        let mut ids: HashMap<Vec<usize>, usize> = HashMap::new();
        let mut next_class = vec![0usize; num_states];
        for state in 0..num_states {
            let mut signature = Vec::with_capacity(intervals.len() + 1);
            signature.push(class[state]);
            for &(label, _) in &intervals {
                // `0` stands for the implicit dead sink (no transition).
                signature.push(
                    automaton
                        .step(state as i32, label)
                        .map_or(0, |dest| class[dest as usize] + 1),
                );
            }
            let index = ids.len();
            next_class[state] = *ids.entry(signature).or_insert(index);
        }
        let new_count = ids.len();
        class = next_class;
        if new_count == class_count {
            break;
        }
        class_count = new_count;
    }

    let mut representative = vec![usize::MAX; class_count];
    for state in 0..num_states {
        if representative[class[state]] == usize::MAX {
            representative[class[state]] = state;
        }
    }

    let mut result = Automaton::new();
    for _ in 1..class_count {
        result.create_state();
    }
    for (id, &source) in representative.iter().enumerate() {
        let source = source as i32;
        result.set_accept(id as i32, automaton.is_accept(source));
        for &(min, max) in &intervals {
            if let Some(dest) = automaton.step(source, min) {
                result.add_transition(id as i32, class[dest as usize] as i32, min, max);
            }
        }
        result.finish_state(id as i32);
    }
    Ok(result)
}

/// Whether the language accepted is finite.
///
/// A language is infinite exactly when some cycle is reachable from the start
/// state and can still reach an accepting state: such a cycle lets a string be
/// pumped arbitrarily many times.
pub fn is_finite(automaton: &Automaton) -> bool {
    let num_states = automaton.num_states();

    let mut reverse: Vec<Vec<i32>> = vec![Vec::new(); num_states];
    for state in 0..num_states as i32 {
        for transition in automaton.transitions(state) {
            reverse[transition.dest as usize].push(state);
        }
    }
    let mut live = vec![false; num_states];
    let mut stack: Vec<i32> = Vec::new();
    for state in 0..num_states as i32 {
        if automaton.is_accept(state) {
            live[state as usize] = true;
            stack.push(state);
        }
    }
    while let Some(state) = stack.pop() {
        for &predecessor in &reverse[state as usize] {
            if !live[predecessor as usize] {
                live[predecessor as usize] = true;
                stack.push(predecessor);
            }
        }
    }
    if !live[0] {
        // No accepted string is reachable at all, so the language is finite.
        return true;
    }

    // Iterative depth-first search over live states, looking for a back edge.
    // 0 = unseen, 1 = on the current path, 2 = fully explored.
    let mut color = vec![0u8; num_states];
    color[0] = 1;
    let mut work: Vec<(i32, usize)> = vec![(0, 0)];
    while let Some((state, index)) = work.pop() {
        let transitions = automaton.transitions(state);
        if index < transitions.len() {
            work.push((state, index + 1));
            let dest = transitions[index].dest;
            if !live[dest as usize] {
                continue;
            }
            match color[dest as usize] {
                1 => return false,
                0 => {
                    color[dest as usize] = 1;
                    work.push((dest, 0));
                }
                _ => {}
            }
        } else {
            color[state as usize] = 2;
        }
    }
    true
}

/// Whether two automata accept exactly the same language.
///
/// Computed as an emptiness test on their symmetric difference, so it holds for
/// nondeterministic inputs too.
///
/// # Errors
///
/// Propagates the [`determinize`] / [`complement`] state-cap errors.
pub fn same_language(first: &Automaton, second: &Automaton) -> Result<bool> {
    let only_first = minus(first, second)?;
    let only_second = minus(second, first)?;
    Ok(is_empty(&union(&only_first, &only_second)?))
}

/// The language accepting `automaton`'s language one or more times.
///
/// Built as `L · L*`.
///
/// # Errors
///
/// Propagates the [`concatenate`] / [`repeat`] state-cap errors.
pub fn plus(automaton: &Automaton) -> Result<Automaton> {
    let star = repeat(automaton)?;
    concatenate(automaton, &star)
}

/// Enumerates every string the automaton accepts, as sequences of labels.
///
/// The language must be finite: a reachable cycle that can still accept would
/// generate infinitely many strings, which is reported as an error rather than
/// enumerated. Range transitions are expanded label by label, and the result is
/// deduplicated by determinizing first, so a string reachable through several
/// NFA paths appears once.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the language is infinite, when more
/// than `limit` strings are accepted (Lucene's own cap), or when determinizing
/// exceeds the state cap.
pub fn get_finite_strings(automaton: &Automaton, limit: usize) -> Result<Vec<Vec<i32>>> {
    if !is_finite(automaton) {
        return Err(Error::illegal_argument(
            "automaton accepts infinitely many strings",
        ));
    }
    // The walk stops one string past the cap, so a language far larger than the
    // caller asked for is not enumerated in full just to be rejected.
    let strings = walk_finite_strings(automaton, limit.saturating_add(1))?;
    if strings.len() > limit {
        return Err(too_many_strings(limit));
    }
    Ok(strings)
}

/// The first `limit` strings the automaton accepts, Lucene's
/// `LimitedFiniteStringsIterator`.
///
/// Unlike [`get_finite_strings`] this never fails on a large language: it stops
/// once it has `limit` strings, exactly as Lucene's iterator aborts on its cap,
/// which is what the analyzing suggesters need to bound how many graph paths a
/// single surface form may expand to. An infinite language therefore yields its
/// first `limit` strings rather than an error.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when determinizing exceeds the state cap.
pub fn get_finite_strings_limited(automaton: &Automaton, limit: usize) -> Result<Vec<Vec<i32>>> {
    walk_finite_strings(automaton, limit)
}

/// Determinizes `automaton` and enumerates its accepted strings depth first,
/// stopping once `limit` have been collected.
fn walk_finite_strings(automaton: &Automaton, limit: usize) -> Result<Vec<Vec<i32>>> {
    let automaton = remove_dead_states(&determinize(automaton, MAX_DETERMINIZED_STATES)?);

    let mut strings: Vec<Vec<i32>> = Vec::new();
    if automaton.is_accept(0) {
        if strings.len() >= limit {
            return Ok(strings);
        }
        strings.push(Vec::new());
    }

    // Depth-first walk with parallel path/frame stacks. The frame cursor walks
    // each transition's label range one label at a time.
    struct Frame {
        state: i32,
        transition: usize,
        label: i32,
    }
    let mut path: Vec<i32> = Vec::new();
    let mut stack: Vec<Frame> = vec![Frame {
        state: 0,
        transition: 0,
        label: 0,
    }];

    while let Some(frame) = stack.last_mut() {
        let transitions = automaton.transitions(frame.state);
        if frame.transition >= transitions.len() {
            stack.pop();
            path.pop();
            continue;
        }
        let current = transitions[frame.transition];
        if frame.label < current.min {
            frame.label = current.min;
        }
        if frame.label > current.max {
            frame.transition += 1;
            frame.label = 0;
            continue;
        }
        let label = frame.label;
        frame.label += 1;

        path.push(label);
        if automaton.is_accept(current.dest) {
            if strings.len() >= limit {
                return Ok(strings);
            }
            strings.push(path.clone());
        }
        stack.push(Frame {
            state: current.dest,
            transition: 0,
            label: 0,
        });
    }
    Ok(strings)
}

/// The error raised when [`get_finite_strings`] meets its `limit`.
fn too_many_strings(limit: usize) -> Error {
    Error::illegal_argument(format!("automaton accepts more than {limit} strings"))
}

/// The single string the automaton accepts, if there is exactly one.
///
/// Returns `None` for an empty language, a language holding more than one
/// string, or an infinite language. Lucene's `Operations.getSingleton`.
pub fn get_singleton(automaton: &Automaton) -> Option<Vec<i32>> {
    let strings = get_finite_strings(automaton, 2).ok()?;
    if strings.len() == 1 {
        strings.into_iter().next()
    } else {
        None
    }
}

/// The longest label sequence shared by every accepted string.
///
/// Returns `None` when the language is empty, and otherwise the common prefix —
/// possibly the empty sequence, e.g. when the accepted strings diverge at the
/// first label. Range transitions that span more than one label stop the walk,
/// since two strings could then disagree on the first differing character.
pub fn get_common_prefix(automaton: &Automaton) -> Option<Vec<i32>> {
    if is_empty(automaton) {
        return None;
    }
    let automaton = remove_dead_states(&determinize(automaton, MAX_DETERMINIZED_STATES).ok()?);
    let mut prefix = Vec::new();
    let mut state = 0i32;
    while !automaton.is_accept(state) {
        let transitions = automaton.transitions(state);
        if transitions.len() != 1 {
            break;
        }
        let transition = transitions[0];
        if transition.min != transition.max {
            break;
        }
        prefix.push(transition.min);
        state = transition.dest;
    }
    Some(prefix)
}

/// Builds a minimal automaton accepting exactly `strings` (and nothing else).
///
/// Lucene's `StringsToAutomaton.build`. A trie is built over the strings' labels
/// and then minimized, so shared suffixes collapse and the result is the minimal
/// DFA for the set. Unlike Lucene the input need not be sorted or deduplicated:
/// inserting into a trie is order independent.
///
/// # Errors
///
/// Propagates the [`minimize`] state-cap error.
pub fn from_strings(strings: &[&str]) -> Result<Automaton> {
    let mut automaton = Automaton::new();
    for string in strings {
        let mut state = 0i32;
        for character in string.chars() {
            let label = character as i32;
            state = match automaton.step(state, label) {
                Some(next) => next,
                None => {
                    let next = automaton.create_state();
                    automaton.add_transition(state, next, label, label);
                    automaton.finish_state(state);
                    next
                }
            };
        }
        automaton.set_accept(state, true);
    }
    minimize(&automaton)
}

/// Builds a minimal automaton accepting exactly `labels` (and nothing else).
///
/// Lucene's `Automata.makeString(int[], offset, length)`: a linear chain of
/// states, one per label. An empty slice yields an automaton accepting the empty
/// string.
pub fn make_string(labels: &[i32]) -> Automaton {
    let mut automaton = Automaton::new();
    let mut state = 0i32;
    for &label in labels {
        let next = automaton.create_state();
        automaton.add_transition(state, next, label, label);
        automaton.finish_state(state);
        state = next;
    }
    automaton.set_accept(state, true);
    automaton.finish_state(state);
    automaton
}

/// The union of every language in `automatons`.
///
/// Lucene's `Operations.union(List)`: an empty list is the empty language.
/// Each step determinizes, so the result is a deterministic automaton whose
/// language is the union.
///
/// # Errors
///
/// Propagates the [`union`] state-cap error.
pub fn union_all(automatons: &[Automaton]) -> Result<Automaton> {
    let Some((first, rest)) = automatons.split_first() else {
        return Ok(Automaton::new());
    };
    let mut result = first.clone();
    for automaton in rest {
        result = union(&result, automaton)?;
    }
    Ok(result)
}

/// Runs an [`Automaton`] over a sequence of code point labels.
#[derive(Clone, Debug)]
pub struct RunAutomaton {
    automaton: Automaton,
}

impl RunAutomaton {
    /// Wraps a deterministic automaton for repeated matching.
    ///
    /// The automaton must be deterministic; a nondeterministic one makes
    /// [`run`](RunAutomaton::run) silently wrong. This is debug-asserted.
    pub fn new(automaton: Automaton) -> Self {
        debug_assert!(
            automaton.is_deterministic(),
            "RunAutomaton requires a deterministic automaton"
        );
        RunAutomaton { automaton }
    }

    /// The initial state.
    pub fn start(&self) -> i32 {
        0
    }

    /// The successor of `state` on `label`, or `-1` when dead.
    pub fn step(&self, state: i32, label: i32) -> i32 {
        self.automaton.step(state, label).unwrap_or(-1)
    }

    /// Whether `state` is accepting.
    pub fn is_accept(&self, state: i32) -> bool {
        self.automaton.is_accept(state)
    }

    /// Whether `labels` is accepted end to end.
    pub fn run(&self, labels: &[i32]) -> bool {
        let mut state = self.start();
        for &label in labels {
            state = self.step(state, label);
            if state < 0 {
                return false;
            }
        }
        self.is_accept(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An automaton accepting exactly `"ac"` (labels `[a, c]`).
    fn literal(a: i32, c: i32) -> Automaton {
        let mut automaton = Automaton::new();
        let middle = automaton.create_state();
        let end = automaton.create_state();
        automaton.add_transition(0, middle, a, a);
        automaton.add_transition(middle, end, c, c);
        automaton.set_accept(end, true);
        for state in 0..automaton.num_states() as i32 {
            automaton.finish_state(state);
        }
        automaton
    }

    fn accepts(automaton: &Automaton, labels: &[i32]) -> bool {
        RunAutomaton::new(automaton.clone()).run(labels)
    }

    #[test]
    fn literal_accepts_only_its_word() {
        let automaton = literal(b'a' as i32, b'c' as i32);
        assert!(accepts(&automaton, &[97, 99]));
        assert!(!accepts(&automaton, &[97]));
        assert!(!accepts(&automaton, &[97, 98, 99]));
        assert!(!accepts(&automaton, &[]));
    }

    #[test]
    fn finish_state_merges_adjacent_ranges() {
        let mut automaton = Automaton::new();
        let dest = automaton.create_state();
        automaton.add_transition(0, dest, 1, 2);
        automaton.add_transition(0, dest, 3, 4);
        automaton.finish_state(0);
        assert_eq!(automaton.transitions(0).len(), 1);
        assert_eq!(automaton.transitions(0)[0].max, 4);
    }

    #[test]
    fn determinize_resolves_range_overlap() {
        // Two arcs from the start: [a-z] -> 1 and [c-f] -> 2. Subset
        // construction must split into [a-b]->{1}, [c-f]->{1,2}, [g-z]->{1}.
        let mut automaton = Automaton::new();
        let one = automaton.create_state();
        let two = automaton.create_state();
        automaton.add_transition(0, one, 1, 26);
        automaton.add_transition(0, two, 3, 6);
        automaton.set_accept(one, true);
        automaton.set_accept(two, true);
        for state in 0..automaton.num_states() as i32 {
            automaton.finish_state(state);
        }
        let dfa = determinize(&automaton, MAX_DETERMINIZED_STATES).unwrap();
        assert!(accepts(&dfa, &[1]));
        assert!(accepts(&dfa, &[3]));
        assert!(accepts(&dfa, &[6]));
        assert!(accepts(&dfa, &[26]));
        assert!(!accepts(&dfa, &[0]));
        assert!(!accepts(&dfa, &[27]));
    }

    #[test]
    fn union_intersection_concatenate() {
        let a = literal(b'a' as i32, b'a' as i32); // "aa"
        let b = literal(b'b' as i32, b'b' as i32); // "bb"

        let uni = union(&a, &b).unwrap();
        assert!(accepts(&uni, &[97, 97]));
        assert!(accepts(&uni, &[98, 98]));
        assert!(!accepts(&uni, &[97, 98]));

        let inter = intersection(&uni, &a).unwrap();
        assert!(accepts(&inter, &[97, 97]));
        assert!(!accepts(&inter, &[98, 98]));

        let concat = concatenate(&a, &b).unwrap();
        assert!(accepts(&concat, &[97, 97, 98, 98]));
        assert!(!accepts(&concat, &[97, 97]));
    }

    #[test]
    fn optional_and_repeat() {
        let a = literal(b'a' as i32, b'a' as i32); // "aa"
        let opt = optional(&a).unwrap();
        assert!(accepts(&opt, &[]));
        assert!(accepts(&opt, &[97, 97]));
        assert!(!accepts(&opt, &[97, 97, 97, 97]));

        let star = repeat(&a).unwrap();
        assert!(accepts(&star, &[]));
        assert!(accepts(&star, &[97, 97]));
        assert!(accepts(&star, &[97, 97, 97, 97]));
        assert!(!accepts(&star, &[97]));
    }

    #[test]
    fn total_and_complement_and_minus() {
        let a = literal(b'a' as i32, b'a' as i32);
        assert!(!is_total(&a));

        // An automaton that accepts every string is total.
        let mut everything = Automaton::new();
        everything.add_transition(0, 0, 0, MAX_CODE_POINT);
        everything.set_accept(0, true);
        everything.finish_state(0);
        assert!(is_total(&everything));

        // `totalize` adds a transition for every missing label.
        let total = totalize(&a);
        for state in 0..total.num_states() as i32 {
            let mut expected = 0i32;
            for transition in total.transitions(state) {
                assert_eq!(transition.min, expected);
                expected = transition.max + 1;
            }
            assert_eq!(expected, MAX_CODE_POINT + 1);
        }

        let comp = complement(&a).unwrap();
        assert!(!accepts(&comp, &[97, 97]));
        assert!(accepts(&comp, &[97]));
        assert!(accepts(&comp, &[98, 98, 98]));

        let b = literal(b'a' as i32, b'a' as i32);
        let empty = minus(&a, &b).unwrap();
        assert!(is_empty(&empty));
    }

    #[test]
    fn empty_automaton_is_empty() {
        let mut automaton = Automaton::new();
        let middle = automaton.create_state();
        automaton.add_transition(0, middle, 1, 1);
        // `middle` is not accepting and has no exit, so nothing is accepted.
        assert!(is_empty(&automaton));
    }

    #[test]
    fn determinize_state_cap_is_enforced() {
        let automaton = literal(b'a' as i32, b'a' as i32);
        assert!(determinize(&automaton, 1).is_err());
    }

    #[test]
    fn repeat_requires_completed_iterations() {
        // Base = one non-accepting state with a self-loop: L = empty, so L*
        // accepts only the empty string. Regression for the forced-accept bug.
        let mut base = Automaton::new();
        base.add_transition(0, 0, 0, 0);
        base.finish_state(0);
        assert!(is_empty(&base));
        let star = repeat(&base).unwrap();
        assert!(accepts(&star, &[]));
        assert!(!accepts(&star, &[0]));
    }

    #[test]
    fn repeat_of_single_char_is_star() {
        let mut base = Automaton::new();
        let end = base.create_state();
        base.add_transition(0, end, b'a' as i32, b'a' as i32);
        base.set_accept(end, true);
        base.finish_state(0);
        let star = repeat(&base).unwrap();
        assert!(accepts(&star, &[]));
        assert!(accepts(&star, &[97]));
        assert!(accepts(&star, &[97, 97, 97]));
        assert!(!accepts(&star, &[98]));
    }

    #[test]
    fn finish_state_handles_max_label_without_overflow() {
        let mut automaton = Automaton::new();
        automaton.add_transition(0, 0, 0, i32::MAX);
        automaton.add_transition(0, 0, i32::MAX, i32::MAX);
        automaton.finish_state(0);
        assert_eq!(automaton.transitions(0).len(), 1);
    }

    #[test]
    #[should_panic(expected = "transition dest out of range")]
    fn add_transition_rejects_unknown_dest() {
        let mut automaton = Automaton::new();
        automaton.add_transition(0, 7, 0, 0);
    }

    /// An automaton accepting exactly the single label `a`.
    fn single(a: i32) -> Automaton {
        let mut automaton = Automaton::new();
        let end = automaton.create_state();
        automaton.add_transition(0, end, a, a);
        automaton.set_accept(end, true);
        automaton.finish_state(0);
        automaton
    }

    #[test]
    fn remove_dead_states_drops_unreachable_and_dead() {
        let mut automaton = literal(b'a' as i32, b'c' as i32);
        // A branch into a state that can never accept, plus a state nobody
        // reaches.
        let dead = automaton.create_state();
        let island = automaton.create_state();
        automaton.add_transition(0, dead, b'z' as i32, b'z' as i32);
        automaton.add_transition(island, dead, b'q' as i32, b'q' as i32);
        for state in 0..automaton.num_states() as i32 {
            automaton.finish_state(state);
        }

        let pruned = remove_dead_states(&automaton);
        assert_eq!(pruned.num_states(), 3);
        assert!(accepts(&pruned, &[97, 99]));
        assert!(!accepts(&pruned, &[122]));
        assert!(same_language(&automaton, &pruned).unwrap());
    }

    #[test]
    fn minimize_merges_indistinguishable_states() {
        // (a|b)c: the two middle states have the same behaviour and merge.
        let mut automaton = Automaton::new();
        let left = automaton.create_state();
        let right = automaton.create_state();
        let end = automaton.create_state();
        automaton.add_transition(0, left, b'a' as i32, b'a' as i32);
        automaton.add_transition(0, right, b'b' as i32, b'b' as i32);
        automaton.add_transition(left, end, b'c' as i32, b'c' as i32);
        automaton.add_transition(right, end, b'c' as i32, b'c' as i32);
        automaton.set_accept(end, true);
        for state in 0..automaton.num_states() as i32 {
            automaton.finish_state(state);
        }

        let minimal = minimize(&automaton).unwrap();
        assert_eq!(minimal.num_states(), 3);
        assert!(minimal.is_deterministic());
        assert!(same_language(&automaton, &minimal).unwrap());
        assert!(accepts(&minimal, &[97, 99]));
        assert!(accepts(&minimal, &[98, 99]));
        assert!(!accepts(&minimal, &[97]));
        assert!(!accepts(&minimal, &[99, 99]));

        // Minimizing an already-minimal automaton is a no-op on state count.
        let again = minimize(&minimal).unwrap();
        assert_eq!(again.num_states(), 3);
    }

    #[test]
    fn minimize_keeps_the_language_of_a_union() {
        let b = literal(b'b' as i32, b'b' as i32);
        let c = literal(b'c' as i32, b'c' as i32);
        let uni = union(&b, &c).unwrap();
        let minimal = minimize(&uni).unwrap();
        assert!(same_language(&uni, &minimal).unwrap());
        assert!(accepts(&minimal, &[98, 98]));
        assert!(accepts(&minimal, &[99, 99]));
        assert!(!accepts(&minimal, &[98, 99]));
    }

    #[test]
    fn is_finite_detects_cycles() {
        let finite = literal(b'a' as i32, b'a' as i32);
        assert!(is_finite(&finite));
        assert!(is_finite(&optional(&finite).unwrap()));

        // Any Kleene star over a non-empty language is infinite.
        assert!(!is_finite(&repeat(&single(b'a' as i32)).unwrap()));
        assert!(!is_finite(&plus(&single(b'a' as i32)).unwrap()));

        // An empty language, and a cycle that cannot reach an accept state, are
        // both finite.
        let empty = Automaton::new();
        assert!(is_finite(&empty));
        let mut looping = Automaton::new();
        looping.add_transition(0, 0, b'x' as i32, b'x' as i32);
        looping.finish_state(0);
        assert!(is_finite(&looping));
    }

    #[test]
    fn is_empty_string_reads_the_start_state() {
        let mut automaton = Automaton::new();
        assert!(!is_empty_string(&automaton));
        automaton.set_accept(0, true);
        assert!(is_empty_string(&automaton));
    }

    #[test]
    fn same_language_compares_differently_built_automata() {
        let a = literal(b'a' as i32, b'a' as i32);
        let b = literal(b'b' as i32, b'b' as i32);
        let uni = union(&a, &b).unwrap();
        let reversed = union(&b, &a).unwrap();
        assert!(same_language(&uni, &reversed).unwrap());
        assert!(!same_language(&a, &b).unwrap());
    }

    #[test]
    fn plus_is_one_or_more_repetitions() {
        let base = single(b'a' as i32);
        let one_or_more = plus(&base).unwrap();
        assert!(!accepts(&one_or_more, &[]));
        assert!(accepts(&one_or_more, &[97]));
        assert!(accepts(&one_or_more, &[97, 97, 97]));
        assert!(!accepts(&one_or_more, &[98]));
    }

    /// An automaton accepting exactly the label sequence `word`.
    fn word(word: &[i32]) -> Automaton {
        let mut automaton = Automaton::new();
        let mut state = 0i32;
        for &label in word {
            let next = automaton.create_state();
            automaton.add_transition(state, next, label, label);
            state = next;
        }
        automaton.set_accept(state, true);
        for index in 0..automaton.num_states() as i32 {
            automaton.finish_state(index);
        }
        automaton
    }

    #[test]
    fn get_finite_strings_enumerates_finite_languages() {
        let only = get_finite_strings(&word(&[97, 99]), 10).unwrap();
        assert_eq!(only, vec![vec![97, 99]]);

        // A union of two words, in either enumeration order.
        let mut unioned =
            get_finite_strings(&union(&word(&[97, 97]), &word(&[98, 98])).unwrap(), 10).unwrap();
        unioned.sort();
        assert_eq!(unioned, vec![vec![97, 97], vec![98, 98]]);
    }

    #[test]
    fn get_finite_strings_expands_ranges() {
        // One transition covering [a, c] accepts three single-label strings.
        let mut automaton = Automaton::new();
        let end = automaton.create_state();
        automaton.add_transition(0, end, 97, 99);
        automaton.set_accept(end, true);
        automaton.finish_state(0);
        let mut strings = get_finite_strings(&automaton, 10).unwrap();
        strings.sort();
        assert_eq!(strings, vec![vec![97], vec![98], vec![99]]);
    }

    #[test]
    fn get_finite_strings_rejects_infinite_and_overflow() {
        let starred = repeat(&word(&[97])).unwrap();
        assert!(get_finite_strings(&starred, 10).is_err());

        // A wide range over the alphabet exceeds a small cap.
        let mut wide = Automaton::new();
        let end = wide.create_state();
        wide.add_transition(0, end, 0, 1000);
        wide.set_accept(end, true);
        wide.finish_state(0);
        assert!(get_finite_strings(&wide, 10).is_err());
        assert_eq!(get_finite_strings(&wide, 2000).unwrap().len(), 1001);
    }

    #[test]
    fn get_finite_strings_limited_truncates_instead_of_failing() {
        // A wide range over the alphabet, far larger than the cap.
        let mut wide = Automaton::new();
        let end = wide.create_state();
        wide.add_transition(0, end, 0, 1000);
        wide.set_accept(end, true);
        wide.finish_state(0);

        // The unbounded reader refuses it...
        assert!(get_finite_strings(&wide, 10).is_err());
        // ...but the limited one hands back the first ten strings.
        let first = get_finite_strings_limited(&wide, 10).unwrap();
        assert_eq!(first, (0..10).map(|label| vec![label]).collect::<Vec<_>>());
        // Asking for more than the language holds returns the whole language.
        assert_eq!(get_finite_strings_limited(&wide, 5000).unwrap().len(), 1001);
    }

    #[test]
    fn get_finite_strings_limited_counts_the_empty_string() {
        // A language of one empty string: the cap of one is exactly enough.
        let mut accepting_start = Automaton::new();
        accepting_start.set_accept(0, true);
        assert_eq!(
            get_finite_strings_limited(&accepting_start, 1).unwrap(),
            vec![Vec::<i32>::new()]
        );
        assert!(
            get_finite_strings_limited(&accepting_start, 0)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn get_singleton_finds_the_only_string() {
        assert_eq!(get_singleton(&word(&[97, 99])), Some(vec![97, 99]));
        assert_eq!(get_singleton(&Automaton::new()), None);
        assert_eq!(
            get_singleton(&union(&word(&[97]), &word(&[98])).unwrap()),
            None
        );
        assert_eq!(get_singleton(&repeat(&word(&[97])).unwrap()), None);
    }

    #[test]
    fn get_common_prefix_walks_forced_labels() {
        // {ab, ac} shares only the leading "a".
        let mut divergent = Automaton::new();
        let middle = divergent.create_state();
        let first = divergent.create_state();
        let second = divergent.create_state();
        divergent.add_transition(0, middle, 97, 97);
        divergent.add_transition(middle, first, 98, 98);
        divergent.add_transition(middle, second, 99, 99);
        divergent.set_accept(first, true);
        divergent.set_accept(second, true);
        for index in 0..divergent.num_states() as i32 {
            divergent.finish_state(index);
        }
        assert_eq!(get_common_prefix(&divergent), Some(vec![97]));

        assert_eq!(get_common_prefix(&word(&[97, 98])), Some(vec![97, 98]));
        // The empty string is accepted, so the prefix is empty.
        let mut epsilon = Automaton::new();
        epsilon.set_accept(0, true);
        assert_eq!(get_common_prefix(&epsilon), Some(Vec::new()));
        // An empty language has no prefix at all.
        assert_eq!(get_common_prefix(&Automaton::new()), None);
    }

    #[test]
    fn from_strings_builds_a_minimal_automaton() {
        let automaton = from_strings(&["cat", "car", "cart"]).unwrap();
        assert!(automaton.is_deterministic());
        assert!(
            same_language(&from_strings(&["cat", "car", "cart"]).unwrap(), &automaton).unwrap()
        );
        for word in ["cat", "car", "cart"] {
            let labels: Vec<i32> = word.chars().map(|c| c as i32).collect();
            assert!(accepts(&automaton, &labels), "{word} should be accepted");
        }
        for other in ["ca", "cats", "cab", "carts", ""] {
            let labels: Vec<i32> = other.chars().map(|c| c as i32).collect();
            assert!(!accepts(&automaton, &labels), "{other} should be rejected");
        }

        // Shared suffixes collapse: {"aa", "ba"} reduce to three states.
        let shared = from_strings(&["aa", "ba"]).unwrap();
        assert_eq!(shared.num_states(), 3);
        assert!(accepts(&shared, &[97, 97]));
        assert!(accepts(&shared, &[98, 97]));
        assert!(!accepts(&shared, &[97]));

        // The empty string alone is a single accepting start state.
        let epsilon = from_strings(&[""]).unwrap();
        assert_eq!(epsilon.num_states(), 1);
        assert!(accepts(&epsilon, &[]));
        assert!(!accepts(&epsilon, &[97]));
    }
}
