//! Traversal helpers over an [`Fst`], Lucene's `org.apache.lucene.util.fst.Util`.
//!
//! [`get_by_output`] reverses a transducer: given an output it returns a key
//! that produces it. [`shortest_paths`] returns the keys with the smallest
//! outputs, which is how Lucene's suggesters order weighted completions.
//!
//! Both are meaningful for **weighted** transducers, so they are defined on
//! `Fst<i64>` (Lucene's `FST<Long>` with `PositiveIntOutputs`), where outputs
//! only grow along a path — the property that lets [`get_by_output`] prune.

use crate::error::Result;
use crate::util::IntsRef;

use super::{Fst, FstEnum};

/// The `top_n` smallest outputs and the keys that produce them, ascending by
/// output. Mirrors Lucene's `Util.TopResults`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopResults {
    /// The paths, ordered by ascending output.
    pub paths: Vec<IntsRef>,
    /// The outputs, aligned with [`paths`](Self::paths).
    pub outputs: Vec<i64>,
}

/// Descends `fst` along `labels`, returning the reached node and the output
/// accumulated on the way, or `None` when no such path exists.
///
/// Lucene's `FreeTextSuggester.lookupPrefix`: unlike [`Fst::get`] the path need
/// not end at a key, which is what lets a completer start from a prefix that is
/// itself the beginning of longer keys.
pub(crate) fn prefix_node(fst: &Fst<i64>, labels: &[i32]) -> Option<(usize, i64)> {
    let outputs = fst.outputs();
    let mut node = fst.root_index();
    let mut accumulated = outputs.get_no_output();
    for &label in labels {
        let index = fst.find_arc_index(node, label)?;
        let arc = &fst.node_arcs(node)[index];
        accumulated = outputs.add(&accumulated, &arc.output);
        node = arc.target;
    }
    Some((node, accumulated))
}

/// A depth-first frame in [`get_by_output`]: the node, the next arc to try, the
/// output accumulated to reach it, and whether it has been tested as a key yet.
struct SearchFrame {
    node: usize,
    arc_idx: usize,
    acc: i64,
    checked: bool,
}

/// Returns a key whose output is exactly `target`, or `None` when no key has
/// that output.
///
/// When several keys share the output, the lexicographically smallest is
/// returned. Assumes non-negative outputs that only grow along a path (the
/// `PositiveIntOutputs` contract), which enables pruning.
pub fn get_by_output(fst: &Fst<i64>, target: i64) -> Result<Option<IntsRef>> {
    let outputs = fst.outputs();
    let mut stack = vec![SearchFrame {
        node: fst.root_index(),
        arc_idx: 0,
        acc: outputs.get_no_output(),
        checked: false,
    }];
    let mut path: Vec<i32> = Vec::new();

    loop {
        let Some(frame) = stack.last_mut() else {
            return Ok(None);
        };
        let node = frame.node;

        if !frame.checked {
            frame.checked = true;
            if fst.node_is_terminal(node) {
                let full = outputs.add(&frame.acc, fst.node_final_output(node));
                if full == target {
                    return Ok(Some(IntsRef::new(path.clone())));
                }
            }
        }

        if frame.arc_idx < fst.node_arcs(node).len() {
            let arc = &fst.node_arcs(node)[frame.arc_idx];
            frame.arc_idx += 1;
            let child_acc = outputs.add(&frame.acc, &arc.output);
            // Outputs never shrink, so a child already past the target (with a
            // non-negative final output) can only overshoot it.
            if child_acc > target {
                continue;
            }
            path.push(arc.label);
            stack.push(SearchFrame {
                node: arc.target,
                arc_idx: 0,
                acc: child_acc,
                checked: false,
            });
        } else {
            let was_non_root = stack.len() > 1;
            stack.pop();
            if was_non_root {
                path.pop();
            }
        }
    }
}

/// Returns the `top_n` keys with the smallest outputs, ascending by output.
///
/// Ties are broken by ascending key order, so the result is deterministic. When
/// `allow_empty_string` is false the empty key is excluded, matching Lucene.
pub fn shortest_paths(
    fst: &Fst<i64>,
    top_n: usize,
    allow_empty_string: bool,
) -> Result<TopResults> {
    let mut entries: Vec<(i64, IntsRef)> = Vec::new();
    let mut iter = FstEnum::new(fst);
    while let Some((key, output)) = iter.next()? {
        if key.is_empty() && !allow_empty_string {
            continue;
        }
        entries.push((output, key));
    }
    entries.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.as_slice().cmp(right.1.as_slice()))
    });
    entries.truncate(top_n);
    Ok(TopResults {
        paths: entries.iter().map(|(_, key)| key.clone()).collect(),
        outputs: entries.iter().map(|(output, _)| *output).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::fst::{FstCompiler, PositiveIntOutputs};
    use std::sync::Arc;

    fn weighted(pairs: &[(&str, i64)]) -> Fst<i64> {
        let mut compiler = FstCompiler::new(Arc::new(PositiveIntOutputs::new()));
        for (key, weight) in pairs {
            compiler
                .add(&IntsRef::new(key.bytes().map(i32::from).collect()), *weight)
                .unwrap();
        }
        compiler.compile().unwrap()
    }

    fn as_string(key: &IntsRef) -> String {
        let bytes: Vec<u8> = key.as_slice().iter().map(|&b| b as u8).collect();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn get_by_output_finds_the_key() {
        let fst = weighted(&[("a", 1), ("ab", 3), ("abc", 3), ("b", 2)]);
        assert_eq!(as_string(&get_by_output(&fst, 1).unwrap().unwrap()), "a");
        assert_eq!(as_string(&get_by_output(&fst, 2).unwrap().unwrap()), "b");
        // Two keys share output 3 ("ab" and "abc"); the smaller key wins.
        assert_eq!(as_string(&get_by_output(&fst, 3).unwrap().unwrap()), "ab");
        // An output no key produces.
        assert!(get_by_output(&fst, 99).unwrap().is_none());
    }

    #[test]
    fn get_by_output_handles_the_empty_key() {
        let fst = weighted(&[("", 7), ("a", 8)]);
        assert_eq!(as_string(&get_by_output(&fst, 7).unwrap().unwrap()), "");
        assert_eq!(as_string(&get_by_output(&fst, 8).unwrap().unwrap()), "a");
    }

    #[test]
    fn shortest_paths_orders_by_output() {
        let fst = weighted(&[("a", 5), ("ab", 7), ("b", 2), ("c", 9)]);
        let top = shortest_paths(&fst, 3, false).unwrap();
        assert_eq!(top.outputs, vec![2, 5, 7]);
        assert_eq!(
            top.paths.iter().map(as_string).collect::<Vec<_>>(),
            vec!["b".to_string(), "a".to_string(), "ab".to_string()]
        );
    }

    #[test]
    fn shortest_paths_respects_top_n_and_empty_flag() {
        let fst = weighted(&[("", 0), ("a", 5), ("b", 2)]);
        // Excluding the empty key.
        let top = shortest_paths(&fst, 10, false).unwrap();
        assert_eq!(top.outputs, vec![2, 5]);
        // Including it.
        let top = shortest_paths(&fst, 10, true).unwrap();
        assert_eq!(top.outputs, vec![0, 2, 5]);
        // top_n truncates.
        let top = shortest_paths(&fst, 1, true).unwrap();
        assert_eq!(top.outputs, vec![0]);
        assert_eq!(top.paths.len(), 1);
    }
}
