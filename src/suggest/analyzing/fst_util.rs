//! Automaton/FST intersection, Lucene's `suggest.analyzing.FSTUtil`.
//!
//! [`intersect_prefix_paths`] enumerates the shortest paths through an
//! automaton that the FST can also follow, accumulating each path's FST node
//! and output. The analyzing suggesters use it to turn a query into the FST
//! keys that could match it: the automaton describes the query's shape (an
//! exact sequence, or an edit-distance ball) and the FST holds the
//! dictionary, so the intersection is the set of dictionary prefixes worth
//! searching.

use crate::util::automaton::Automaton;
use crate::util::fst::Fst;

/// One path through an automaton and an FST, Lucene's `FSTUtil.Path`.
///
/// `input` is the label sequence consumed so far and `output` the FST output
/// accumulated over it; `node` is the FST node the path ends at, which callers
/// continue from with the crate's FST traversal helpers.
#[derive(Clone, Debug)]
pub struct Path<O> {
    /// The automaton state the path ends in.
    pub state: i32,
    /// The labels consumed so far.
    pub input: Vec<i32>,
    /// The FST output accumulated over `input`.
    pub output: O,
    /// The FST node the path ends at.
    pub(crate) node: usize,
}

impl<O> Path<O> {
    /// The labels consumed so far.
    pub fn input(&self) -> &[i32] {
        &self.input
    }

    /// The automaton state the path ends in.
    pub fn state(&self) -> i32 {
        self.state
    }

    /// The FST output accumulated over the path.
    pub fn output(&self) -> &O {
        &self.output
    }
}

/// Enumerates every minimal prefix path that the automaton and the FST share,
/// Lucene's `FSTUtil.intersectPrefixPaths`.
///
/// The walk is depth first over `automaton`, following an FST arc when the
/// automaton leaves its state on that arc's label; the accumulated output is
/// the sum of the arc outputs along the way. A path stops as soon as the
/// automaton accepts it — every longer path is then also accepted, so the
/// caller can extend it from the returned node.
///
/// Returns the paths in no particular order, as Lucene does.
pub fn intersect_prefix_paths<O>(automaton: &Automaton, fst: &Fst<O>) -> Vec<Path<O>>
where
    O: Clone,
{
    let mut end_nodes = Vec::new();
    if automaton.num_states() == 0 {
        return end_nodes;
    }

    let outputs = fst.outputs();
    let mut queue = vec![Path {
        state: 0,
        input: Vec::new(),
        output: outputs.get_no_output(),
        node: fst.root_index(),
    }];

    while let Some(path) = queue.pop() {
        if automaton.is_accept(path.state) {
            end_nodes.push(path);
            // Extending an accepted path can only yield more accepted paths,
            // so this one is terminal here.
            continue;
        }

        for transition in automaton.transitions(path.state) {
            if transition.min == transition.max {
                if let Some(index) = fst.find_arc_index(path.node, transition.min) {
                    let arc = &fst.node_arcs(path.node)[index];
                    let mut input = path.input.clone();
                    input.push(arc.label);
                    queue.push(Path {
                        state: transition.dest,
                        output: outputs.add(&path.output, &arc.output),
                        node: arc.target,
                        input,
                    });
                }
                continue;
            }

            // A range of labels: follow every arc in it, in label order.
            let Some(mut index) = fst.ceil_arc_index(path.node, transition.min) else {
                continue;
            };
            loop {
                let arc = &fst.node_arcs(path.node)[index];
                if arc.label > transition.max {
                    break;
                }
                let mut input = path.input.clone();
                input.push(arc.label);
                let target = arc.target;
                let output = outputs.add(&path.output, &arc.output);
                queue.push(Path {
                    state: transition.dest,
                    output,
                    node: target,
                    input,
                });
                index += 1;
                if index >= fst.node_arcs(path.node).len() {
                    break;
                }
            }
        }
    }

    end_nodes
}

/// The outputs algebra an FST was built with, as `intersect_prefix_paths` needs
/// it — a crate-internal helper so callers do not have to import it.
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::util::IntsRef;
    use crate::util::fst::FstCompiler;
    use crate::util::fst::outputs::{ByteSequenceOutputs, PositiveIntOutputs};

    /// An FST mapping each key in `keys` to a positive weight, one greater than
    /// its index.
    fn weighted(keys: &[&str]) -> Fst<i64> {
        let mut compiler = FstCompiler::new(Arc::new(PositiveIntOutputs::new()));
        for (index, key) in keys.iter().enumerate() {
            compiler
                .add(
                    &IntsRef::new(key.bytes().map(i32::from).collect()),
                    index as i64 + 1,
                )
                .unwrap();
        }
        compiler.compile().unwrap()
    }

    /// An automaton accepting exactly `label` once.
    fn single_label(label: i32) -> Automaton {
        let mut automaton = Automaton::new();
        let end = automaton.create_state();
        automaton.set_accept(end, true);
        automaton.add_transition(0, end, label, label);
        automaton.finish_state(0);
        automaton.finish_state(end);
        automaton
    }

    /// An automaton accepting `label` repeated one or more times.
    fn one_or_more(label: i32) -> Automaton {
        let mut automaton = Automaton::new();
        let end = automaton.create_state();
        automaton.set_accept(end, true);
        automaton.add_transition(0, end, label, label);
        automaton.add_transition(end, end, label, label);
        automaton.finish_state(0);
        automaton.finish_state(end);
        automaton
    }

    #[test]
    fn an_accepting_start_state_ends_immediately() {
        let mut automaton = Automaton::new();
        automaton.set_accept(0, true);
        let paths = intersect_prefix_paths(&automaton, &weighted(&["abc"]));
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].state(), 0);
        assert!(paths[0].input().is_empty());
    }

    #[test]
    fn a_single_label_follows_the_matching_arc() {
        let fst = weighted(&["apple", "banana"]);
        let paths = intersect_prefix_paths(&single_label(i32::from(b'a')), &fst);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].input(), &[i32::from(b'a')]);
        assert_eq!(*paths[0].output(), 1);
    }

    #[test]
    fn a_label_the_fst_cannot_follow_yields_nothing() {
        let fst = weighted(&["apple"]);
        let paths = intersect_prefix_paths(&single_label(i32::from(b'z')), &fst);
        assert!(paths.is_empty());
    }

    #[test]
    fn accumulation_adds_arc_outputs() {
        // `a`, then `p`: the deeper path's output is the sum of both arcs'.
        let fst = weighted(&["a", "apple"]);
        let mut automaton = Automaton::new();
        let middle = automaton.create_state();
        let end = automaton.create_state();
        automaton.set_accept(end, true);
        automaton.add_transition(0, middle, i32::from(b'a'), i32::from(b'a'));
        automaton.add_transition(middle, end, i32::from(b'p'), i32::from(b'p'));
        for state in [0, middle, end] {
            automaton.finish_state(state);
        }

        let paths = intersect_prefix_paths(&automaton, &fst);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].input(), &[i32::from(b'a'), i32::from(b'p')]);
        assert_eq!(*paths[0].output(), 2);
    }

    #[test]
    fn a_range_visits_every_arc_in_it() {
        // Every vowel: `apple` matches on `a`, `e` occurs inside it too.
        let fst = weighted(&["apple", "egg"]);
        let mut automaton = Automaton::new();
        let end = automaton.create_state();
        automaton.set_accept(end, true);
        automaton.add_transition(0, end, i32::from(b'a'), i32::from(b'z'));
        automaton.finish_state(0);
        automaton.finish_state(end);
        // The path stops at the root's arcs, so both first letters appear.
        let paths = intersect_prefix_paths(&automaton, &fst);
        let mut labels: Vec<i32> = paths.iter().map(|path| path.input()[0]).collect();
        labels.sort_unstable();
        assert_eq!(labels, vec![i32::from(b'a'), i32::from(b'e')]);
    }

    #[test]
    fn an_empty_automaton_intersects_to_nothing() {
        let fst = weighted(&["apple"]);
        // An automaton with no states at all (Lucene's guard).
        let mut automaton = Automaton::new();
        automaton.finish_state(0);
        let paths = intersect_prefix_paths(&automaton, &fst);
        // State 0 is not accepting and has no transitions.
        assert!(paths.is_empty());
    }

    #[test]
    fn acceptance_prunes_the_path() {
        let fst = weighted(&["aaa", "b"]);
        let paths = intersect_prefix_paths(&one_or_more(i32::from(b'a')), &fst);
        // The walk stops the moment the automaton accepts, so the single `a`
        // comes back rather than the longer `aaa`: extending an accepted path
        // can only produce more accepted paths, so the caller resumes from the
        // returned node instead of the intersection enumerating them.
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].input(), &[i32::from(b'a')]);
        assert_eq!(*paths[0].output(), 1);
    }

    #[test]
    fn a_byte_sequence_fst_intersects_too() {
        // A ByteSequenceOutputs FST: the accumulated output is the suffix, so
        // it starts empty and the path carries it along.
        let mut compiler = FstCompiler::new(Arc::new(ByteSequenceOutputs::new()));
        compiler
            .add(
                &IntsRef::new(b"cat".iter().map(|&b| i32::from(b)).collect()),
                crate::util::BytesRef::from_slice(b"s"),
            )
            .unwrap();
        let fst = compiler.compile().unwrap();
        let paths = intersect_prefix_paths(&single_label(i32::from(b'c')), &fst);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].input(), &[i32::from(b'c')]);
        assert_eq!(paths[0].output().as_slice(), b"s");
    }
}
