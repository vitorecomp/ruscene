//! Forward enumeration over an [`Fst`], Lucene's `BytesRefFstEnum`/`FSTEnum`.
//!
//! [`FstEnum`] is a sorted cursor over the keys of an FST: each [`next`] yields
//! the next key (as its integer labels) and its output in ascending label order,
//! and [`seek_ceil`] moves straight to the first key at or after a target.
//! Prefix-before-extension order matches byte-lexicographic comparison of the
//! corresponding keys, so a terms dict can stream terms in order.
//!
//! [`next`]: FstEnum::next
//! [`seek_ceil`]: FstEnum::seek_ceil

use crate::error::Result;
use crate::util::IntsRef;

use super::Fst;
use super::core::FstArc;

/// One frame of the depth-first walk: the node being visited, how many of its
/// arcs have already been descended into, whether its key has been emitted, and
/// the output accumulated from the root down to this node.
struct Frame<O> {
    node: usize,
    arc_idx: usize,
    yielded: bool,
    acc: O,
}

/// A sorted cursor over an FST's keys.
pub struct FstEnum<'a, O> {
    fst: &'a Fst<O>,
    stack: Vec<Frame<O>>,
    path: Vec<i32>,
}

impl<'a, O: Clone> FstEnum<'a, O> {
    /// Creates a cursor positioned before the first key.
    pub fn new(fst: &'a Fst<O>) -> Self {
        let mut enumerator = FstEnum {
            fst,
            stack: Vec::new(),
            path: Vec::new(),
        };
        enumerator.reset();
        enumerator
    }

    /// Rewinds the cursor to before the first key.
    pub fn reset(&mut self) {
        self.stack.clear();
        self.path.clear();
        self.stack.push(Frame {
            node: self.fst.root_index(),
            arc_idx: 0,
            yielded: false,
            acc: self.fst.outputs().get_no_output(),
        });
    }

    /// Returns the next key and its output, or `None` once the cursor is past
    /// the last key.
    ///
    /// Only terminal (`is_terminal`) nodes are yielded, so every key appears
    /// exactly once, in ascending label order. A terminal node that also has
    /// children yields both its own key and its extensions.
    ///
    /// Named `next` after Lucene's `FSTEnum.next`; it cannot implement
    /// [`Iterator`], which yields `Option` without a [`Result`].
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Option<(IntsRef, O)>> {
        let fst = self.fst;
        loop {
            let step = match self.stack.last_mut() {
                None => return Ok(None),
                Some(frame) => {
                    let node = frame.node;
                    if fst.node_is_terminal(node) && !frame.yielded {
                        frame.yielded = true;
                        let output = fst.outputs().add(&frame.acc, fst.node_final_output(node));
                        Step::Emit(output)
                    } else if frame.arc_idx < fst.node_arcs(node).len() {
                        let arc = &fst.node_arcs(node)[frame.arc_idx];
                        frame.arc_idx += 1;
                        Step::Descend(arc, fst.outputs().add(&frame.acc, &arc.output))
                    } else {
                        Step::Pop
                    }
                }
            };

            match step {
                Step::Emit(output) => return Ok(Some((IntsRef::new(self.path.clone()), output))),
                Step::Descend(arc, acc) => {
                    self.path.push(arc.label);
                    self.stack.push(Frame {
                        node: arc.target,
                        arc_idx: 0,
                        yielded: false,
                        acc,
                    });
                }
                Step::Pop => {
                    let was_non_root = self.stack.len() > 1;
                    self.stack.pop();
                    if was_non_root {
                        self.path.pop();
                    }
                }
            }
        }
    }

    /// Advances to the first key greater than or equal to `target` and returns
    /// it (with its output), or `None` when no such key exists.
    ///
    /// The cursor ends positioned just after the returned key, so a following
    /// [`next`](Self::next) yields the key after it. The descent is guided by
    /// `target` rather than scanning every key, so the cost is proportional to
    /// the target length plus the block matched, like Lucene's
    /// `BytesRefFstEnum.seekCeil`.
    pub fn seek_ceil(&mut self, target: &IntsRef) -> Result<Option<(IntsRef, O)>> {
        self.reset();
        let target = target.as_slice();
        let mut matched = 0usize;
        while matched < target.len() {
            let node = self.top_node();
            match self.exact_arc(node, target[matched]) {
                Some(index) => {
                    self.push_child(node, index);
                    matched += 1;
                }
                None => {
                    // No arc equals the target label: the smallest arc after it
                    // leads to the ceiling, if this node has one.
                    if self.descend_first_greater(node, target[matched]) {
                        return self.emit_min();
                    }
                    // Otherwise look for a greater sibling higher up the path.
                    if self.backtrack_greater(target, &mut matched) {
                        return self.emit_min();
                    }
                    return Ok(None);
                }
            }
        }
        // The whole target matched as a prefix of the current node.
        let node = self.top_node();
        if self.fst.node_is_terminal(node) {
            self.emit_current()
        } else {
            self.next()
        }
    }

    /// The node of the top frame (the root frame is always present).
    fn top_node(&self) -> usize {
        self.stack.last().expect("the root frame is present").node
    }

    /// Pushes the child reached by `node`'s `index`-th arc, advancing the
    /// parent's arc cursor past it.
    fn push_child(&mut self, node: usize, index: usize) {
        let fst = self.fst;
        let arc = fst.node_arcs(node)[index].clone();
        let frame = self.stack.last_mut().expect("the root frame is present");
        let acc = fst.outputs().add(&frame.acc, &arc.output);
        // A terminal node on the descended path is a proper prefix of every key
        // below it, hence strictly less than any key a guided seek will return,
        // so it has already been passed and must not be re-emitted by `next`.
        if fst.node_is_terminal(node) {
            frame.yielded = true;
        }
        frame.arc_idx = index + 1;
        self.path.push(arc.label);
        self.stack.push(Frame {
            node: arc.target,
            arc_idx: 0,
            yielded: false,
            acc,
        });
    }

    /// The index of `node`'s arc whose label equals `label`, if any.
    fn exact_arc(&self, node: usize, label: i32) -> Option<usize> {
        self.fst
            .node_arcs(node)
            .iter()
            .position(|arc| arc.label == label)
    }

    /// Descends from `node` through its first arc with a label greater than
    /// `label`, returning whether such an arc exists.
    fn descend_first_greater(&mut self, node: usize, label: i32) -> bool {
        match self
            .fst
            .node_arcs(node)
            .iter()
            .position(|arc| arc.label > label)
        {
            Some(index) => {
                self.push_child(node, index);
                true
            }
            None => false,
        }
    }

    /// Walks up the path until a greater sibling of the target label can be
    /// taken, decreasing `matched` to the new path length. Returns whether such
    /// a sibling was found.
    fn backtrack_greater(&mut self, target: &[i32], matched: &mut usize) -> bool {
        while *matched > 0 {
            let was_non_root = self.stack.len() > 1;
            self.stack.pop();
            if was_non_root {
                self.path.pop();
            }
            *matched -= 1;
            let node = self.top_node();
            if self.descend_first_greater(node, target[*matched]) {
                return true;
            }
        }
        false
    }

    /// Descends taking the smallest arc until a terminal node is reached.
    fn descend_min(&mut self) {
        loop {
            let node = self.top_node();
            if self.fst.node_is_terminal(node) {
                return;
            }
            let arc_count = self.fst.node_arcs(node).len();
            debug_assert!(arc_count > 0, "a non-terminal FST node must have an arc");
            if arc_count == 0 {
                return;
            }
            self.push_child(node, 0);
        }
    }

    /// Emits the current node's key and output, as [`next`](Self::next) would.
    fn emit_current(&mut self) -> Result<Option<(IntsRef, O)>> {
        let fst = self.fst;
        let node = self.top_node();
        let frame = self.stack.last_mut().expect("the root frame is present");
        frame.yielded = true;
        let output = fst.outputs().add(&frame.acc, fst.node_final_output(node));
        Ok(Some((IntsRef::new(self.path.clone()), output)))
    }

    /// Emits the smallest key in the current subtree.
    fn emit_min(&mut self) -> Result<Option<(IntsRef, O)>> {
        self.descend_min();
        self.emit_current()
    }
}

/// The decision taken at the top of the walk for one iteration.
enum Step<'a, O> {
    /// Emit the current node's key with this accumulated output.
    Emit(O),
    /// Descend into this arc, carrying the accumulated output.
    Descend(&'a FstArc<O>, O),
    /// The current node is exhausted; pop it.
    Pop,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::BytesRef;
    use crate::util::fst::{ByteSequenceOutputs, FstCompiler, PositiveIntOutputs};
    use std::sync::Arc;

    fn byte_fst(pairs: &[(&str, &str)]) -> Fst<BytesRef> {
        let mut compiler = FstCompiler::new(Arc::new(ByteSequenceOutputs::new()));
        for (key, value) in pairs {
            compiler
                .add(
                    &IntsRef::new(key.bytes().map(i32::from).collect()),
                    BytesRef::from(*value),
                )
                .unwrap();
        }
        compiler.compile().unwrap()
    }

    fn key(bytes: &[u8]) -> IntsRef {
        IntsRef::new(bytes.iter().map(|&byte| i32::from(byte)).collect())
    }

    #[test]
    fn enumerates_keys_in_sorted_order() {
        let fst = byte_fst(&[("a", "1"), ("ab", "3"), ("abc", "4"), ("b", "2")]);
        let mut iter = FstEnum::new(&fst);
        let mut seen = Vec::new();
        while let Some((k, o)) = iter.next().unwrap() {
            let bytes: Vec<u8> = k.as_slice().iter().map(|&b| b as u8).collect();
            seen.push((String::from_utf8(bytes).unwrap(), o.utf8_to_string_lossy()));
        }
        assert_eq!(
            seen,
            vec![
                ("a".to_string(), "1".to_string()),
                ("ab".to_string(), "3".to_string()),
                ("abc".to_string(), "4".to_string()),
                ("b".to_string(), "2".to_string()),
            ]
        );
    }

    #[test]
    fn next_past_the_end_is_none() {
        let fst = byte_fst(&[("x", "1")]);
        let mut iter = FstEnum::new(&fst);
        assert!(iter.next().unwrap().is_some());
        assert!(iter.next().unwrap().is_none());
        assert!(iter.next().unwrap().is_none());
    }

    #[test]
    fn reset_rewinds_to_the_first_key() {
        let fst = byte_fst(&[("a", "1"), ("b", "2")]);
        let mut iter = FstEnum::new(&fst);
        assert!(iter.next().unwrap().is_some());
        iter.reset();
        let (k, _) = iter.next().unwrap().unwrap();
        assert_eq!(k.as_slice(), &[b'a' as i32]);
    }

    #[test]
    fn seek_ceil_finds_the_first_key_at_or_after() {
        let fst = byte_fst(&[("a", "1"), ("c", "3"), ("e", "5")]);
        let mut iter = FstEnum::new(&fst);

        // Exact hit.
        let (k, o) = iter.seek_ceil(&key(b"c")).unwrap().unwrap();
        assert_eq!(k.as_slice(), &[b'c' as i32]);
        assert_eq!(o.utf8_to_string_lossy(), "3");
        // The cursor is positioned after "c".
        let (k, _) = iter.next().unwrap().unwrap();
        assert_eq!(k.as_slice(), &[b'e' as i32]);

        // Between keys rounds up.
        let (k, _) = iter.seek_ceil(&key(b"b")).unwrap().unwrap();
        assert_eq!(k.as_slice(), &[b'c' as i32]);

        // A target past the last key has no match.
        assert!(iter.seek_ceil(&key(b"z")).unwrap().is_none());

        // The empty target finds the very first key.
        let (k, _) = iter.seek_ceil(&key(b"")).unwrap().unwrap();
        assert_eq!(k.as_slice(), &[b'a' as i32]);
    }

    #[test]
    fn seek_ceil_matches_a_full_scan_oracle() {
        // A key set exercising shared prefixes, terminal-with-children, and
        // keys that are prefixes of each other.
        let fst = byte_fst(&[
            ("a", ""),
            ("ab", ""),
            ("abc", ""),
            ("abd", ""),
            ("b", ""),
            ("ba", ""),
            ("z", ""),
        ]);
        let mut serializer = FstEnum::new(&fst);
        let mut oracle: Vec<Vec<i32>> = Vec::new();
        while let Some((k, _)) = serializer.next().unwrap() {
            oracle.push(k.as_slice().to_vec());
        }

        // Probe labels 0..=0x7f plus the empty key and a few multi-byte tails.
        let mut probes: Vec<Vec<i32>> = vec![Vec::new()];
        for byte in 0i32..=0x7f {
            probes.push(vec![byte]);
        }
        for probe in [
            "a", "ab", "abc", "abe", "az", "b", "bab", "zz", "aa", "abcc",
        ] {
            probes.push(probe.bytes().map(i32::from).collect());
        }

        let mut iter = FstEnum::new(&fst);
        for probe in &probes {
            let expected = oracle
                .iter()
                .find(|key| key.as_slice() >= probe.as_slice())
                .cloned();
            let actual = iter
                .seek_ceil(&IntsRef::new(probe.clone()))
                .unwrap()
                .map(|(key, _)| key.as_slice().to_vec());
            assert_eq!(actual, expected, "probe {probe:?}");
        }
    }

    #[test]
    fn seek_ceil_then_next_skips_prefix_keys() {
        // A key that is a proper prefix of the matched path must not be
        // re-emitted by the following `next`.
        let fst = byte_fst(&[("a", "1"), ("ab", "2")]);
        let mut iter = FstEnum::new(&fst);
        let (k, _) = iter.seek_ceil(&key(b"ab")).unwrap().unwrap();
        assert_eq!(k.as_slice(), &[b'a' as i32, b'b' as i32]);
        assert!(iter.next().unwrap().is_none());

        // Multi-level backtrack: seeking "aby" lands on "ac", and the next key
        // is "b" — not the prefix "a".
        let fst = byte_fst(&[("a", ""), ("ab", ""), ("abx", ""), ("ac", ""), ("b", "")]);
        let mut iter = FstEnum::new(&fst);
        let (k, _) = iter.seek_ceil(&key(b"aby")).unwrap().unwrap();
        assert_eq!(k.as_slice(), key(b"ac").as_slice());
        let (k, _) = iter.next().unwrap().unwrap();
        assert_eq!(k.as_slice(), key(b"b").as_slice());
        assert!(iter.next().unwrap().is_none());

        // Target fully matched on a non-terminal node, with a prefix key present.
        let fst = byte_fst(&[("a", "1"), ("abc", "2")]);
        let mut iter = FstEnum::new(&fst);
        let (k, _) = iter.seek_ceil(&key(b"ab")).unwrap().unwrap();
        assert_eq!(k.as_slice(), key(b"abc").as_slice());
        assert!(iter.next().unwrap().is_none());
    }

    #[test]
    fn enumerates_shared_suffix_keys_once_each() {
        // "ab"/"cb" share a suffix node; each key is still yielded once.
        let fst = byte_fst(&[("ab", "1"), ("cb", "2")]);
        let mut iter = FstEnum::new(&fst);
        let mut outputs = Vec::new();
        while let Some((k, o)) = iter.next().unwrap() {
            let bytes: Vec<u8> = k.as_slice().iter().map(|&b| b as u8).collect();
            outputs.push((String::from_utf8(bytes).unwrap(), o.utf8_to_string_lossy()));
        }
        assert_eq!(
            outputs,
            vec![
                ("ab".to_string(), "1".to_string()),
                ("cb".to_string(), "2".to_string()),
            ]
        );
    }

    #[test]
    fn enumerates_positive_int_outputs() {
        let mut compiler = FstCompiler::new(Arc::new(PositiveIntOutputs::new()));
        for (k, w) in [("a", 5i64), ("ab", 7), ("b", 2)] {
            compiler
                .add(&IntsRef::new(k.bytes().map(i32::from).collect()), w)
                .unwrap();
        }
        let fst = compiler.compile().unwrap();
        let mut iter = FstEnum::new(&fst);
        let mut pairs = Vec::new();
        while let Some((k, o)) = iter.next().unwrap() {
            let bytes: Vec<u8> = k.as_slice().iter().map(|&b| b as u8).collect();
            pairs.push((String::from_utf8(bytes).unwrap(), o));
        }
        assert_eq!(
            pairs,
            vec![
                ("a".to_string(), 5),
                ("ab".to_string(), 7),
                ("b".to_string(), 2),
            ]
        );
    }
}
