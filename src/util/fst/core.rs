//! The transducer itself: [`FstCompiler`] builds a minimized key→output DAG,
//! [`Fst`] reads it back. Mirrors Lucene's `FST`/`FSTCompiler` behaviour with a
//! native (non-byte-compatible) serialization.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::util::IntsRef;

use super::Outputs;

/// One arc of a compiled FST: a label, the node it points at, and the output
/// contributed by taking it.
///
/// Exposed to the crate so sibling modules (the enumerator) can walk the DAG.
#[derive(Clone, Debug)]
pub(crate) struct FstArc<O> {
    pub(crate) label: i32,
    pub(crate) target: usize,
    pub(crate) output: O,
}

/// One node of a compiled FST.
#[derive(Clone, Debug)]
struct Node<O> {
    is_terminal: bool,
    final_output: O,
    arcs: Vec<FstArc<O>>,
}

/// The signature two nodes must share to be merged into one.
#[derive(PartialEq, Eq, Hash)]
struct NodeKey<O> {
    is_terminal: bool,
    final_output: O,
    arcs: Vec<(i32, usize, O)>,
}

/// A minimized finite-state transducer mapping integer-labelled keys to outputs.
///
/// Node `0`-based, read through [`get`](Fst::get). Equivalent inputs (same
/// labels) yield the same output; keys are matched in full, never as prefixes.
pub struct Fst<O> {
    outputs: Arc<dyn Outputs<O>>,
    nodes: Vec<Node<O>>,
    root: usize,
}

impl<O: Clone> Fst<O> {
    /// The output for `input`, or `None` when the key is absent.
    pub fn get(&self, input: &IntsRef) -> Result<Option<O>> {
        let mut node = &self.nodes[self.root];
        let mut accumulated = self.outputs.get_no_output();
        for &label in input.as_slice() {
            let Some(arc) = node.arcs.iter().find(|arc| arc.label == label) else {
                return Ok(None);
            };
            accumulated = self.outputs.add(&accumulated, &arc.output);
            node = &self.nodes[arc.target];
        }
        if node.is_terminal {
            Ok(Some(self.outputs.add(&accumulated, &node.final_output)))
        } else {
            Ok(None)
        }
    }

    /// The output for a byte key, treating each byte as one label.
    pub fn get_bytes(&self, key: &[u8]) -> Result<Option<O>> {
        let input = IntsRef::new(key.iter().map(|&byte| i32::from(byte)).collect());
        self.get(&input)
    }

    /// The number of nodes after minimization.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// The total number of arcs.
    pub fn arc_count(&self) -> usize {
        self.nodes.iter().map(|node| node.arcs.len()).sum()
    }

    /// The outputs algebra this FST was built with.
    pub(crate) fn outputs(&self) -> &Arc<dyn Outputs<O>> {
        &self.outputs
    }

    /// The index of the root node.
    pub(crate) fn root_index(&self) -> usize {
        self.root
    }

    /// The arcs leaving `node`, in ascending label order.
    pub(crate) fn node_arcs(&self, node: usize) -> &[FstArc<O>] {
        &self.nodes[node].arcs
    }

    /// The index of the arc leaving `node` labelled `label`, if any.
    ///
    /// Lucene's `FST.findTargetArc`; arc labels are sorted, so this is a binary
    /// search.
    pub(crate) fn find_arc_index(&self, node: usize, label: i32) -> Option<usize> {
        self.nodes[node]
            .arcs
            .binary_search_by_key(&label, |arc| arc.label)
            .ok()
    }

    /// The index of the first arc leaving `node` whose label is at least `min`.
    ///
    /// Lucene's `Util.readCeilArc`; the caller walks forward from here with
    /// [`node_arcs`](Fst::node_arcs) to visit larger labels.
    pub(crate) fn ceil_arc_index(&self, node: usize, min: i32) -> Option<usize> {
        let arcs = &self.nodes[node].arcs;
        let index = arcs.partition_point(|arc| arc.label < min);
        (index < arcs.len()).then_some(index)
    }

    /// Whether `node` is a final (key-terminating) node.
    pub(crate) fn node_is_terminal(&self, node: usize) -> bool {
        self.nodes[node].is_terminal
    }

    /// The final output stored on `node`.
    pub(crate) fn node_final_output(&self, node: usize) -> &O {
        &self.nodes[node].final_output
    }

    /// Serializes the FST.
    pub fn write_to(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vint(self.nodes.len() as i32)?;
        out.write_vint(self.root as i32)?;
        for node in &self.nodes {
            out.write_byte(u8::from(node.is_terminal))?;
            if node.is_terminal {
                self.outputs.write_final_output(&node.final_output, out)?;
            }
            out.write_vint(node.arcs.len() as i32)?;
            for arc in &node.arcs {
                out.write_vint(arc.label)?;
                out.write_vint(arc.target as i32)?;
                self.outputs.write(&arc.output, out)?;
            }
        }
        Ok(())
    }

    /// Deserializes an FST written by [`write_to`](Fst::write_to).
    ///
    /// Arc targets and ordering are validated; a malformed stream is rejected
    /// rather than trusted. The stream must describe an acyclic graph (the
    /// writer's invariant) — a hand-crafted cycle would make enumeration loop.
    pub fn read_from(input: &mut dyn DataInput, outputs: Arc<dyn Outputs<O>>) -> Result<Self> {
        let num_nodes = input.read_vint()?;
        if num_nodes < 0 {
            return Err(Error::corrupt("negative FST node count"));
        }
        let root = input.read_vint()?;
        if root < 0 {
            return Err(Error::corrupt("negative FST root"));
        }
        // Grown as bytes are actually read: never pre-size from the untrusted
        // count, which a corrupt file could set near `i32::MAX`.
        let mut nodes = Vec::new();
        for _ in 0..num_nodes {
            let flags = input.read_byte()?;
            let is_terminal = flags & 1 != 0;
            let final_output = if is_terminal {
                outputs.read_final_output(input)?
            } else {
                outputs.get_no_output()
            };
            let num_arcs = input.read_vint()?;
            if num_arcs < 0 {
                return Err(Error::corrupt("negative FST arc count"));
            }
            let mut arcs = Vec::new();
            for _ in 0..num_arcs {
                let label = input.read_vint()?;
                let target = input.read_vint()?;
                if target < 0 || target >= num_nodes {
                    return Err(Error::corrupt(format!(
                        "FST arc target out of range: {target}"
                    )));
                }
                // Enumeration relies on arcs being in strictly ascending label
                // order (the writer's invariant); a duplicate or descending
                // label would silently break `FstEnum` ordering.
                if arcs
                    .last()
                    .is_some_and(|prev: &FstArc<O>| prev.label >= label)
                {
                    return Err(Error::corrupt(format!(
                        "FST arcs out of order at label {label}"
                    )));
                }
                arcs.push(FstArc {
                    label,
                    target: target as usize,
                    output: outputs.read(input)?,
                });
            }
            nodes.push(Node {
                is_terminal,
                final_output,
                arcs,
            });
        }
        if root as usize >= nodes.len() {
            return Err(Error::corrupt(format!("FST root out of range: {root}")));
        }
        Ok(Fst {
            outputs,
            nodes,
            root: root as usize,
        })
    }
}

/// One node of the uncompiled trie the compiler grows.
struct TrieNode<O> {
    children: BTreeMap<i32, TrieNode<O>>,
    terminal_output: Option<O>,
}

impl<O> Default for TrieNode<O> {
    fn default() -> Self {
        TrieNode {
            children: BTreeMap::new(),
            terminal_output: None,
        }
    }
}

/// Builds an [`Fst`] from keys added in strictly increasing order.
pub struct FstCompiler<O> {
    outputs: Arc<dyn Outputs<O>>,
    root: TrieNode<O>,
    last_input: Option<Vec<i32>>,
}

impl<O: Clone + Eq + std::hash::Hash> FstCompiler<O> {
    /// Creates a compiler for FSTs using `outputs`.
    pub fn new(outputs: Arc<dyn Outputs<O>>) -> Self {
        FstCompiler {
            outputs,
            root: TrieNode::default(),
            last_input: None,
        }
    }

    /// Adds `input -> output`.
    ///
    /// Keys must be added in strictly increasing order (Lucene's caller
    /// contract); a repeat or an out-of-order key is rejected.
    pub fn add(&mut self, input: &IntsRef, output: O) -> Result<()> {
        if let Some(last) = &self.last_input
            && input.as_slice() <= last.as_slice()
        {
            return Err(Error::illegal_argument(
                "FST inputs must be added in strictly increasing order",
            ));
        }
        let mut current = &mut self.root;
        for &label in input.as_slice() {
            current = current.children.entry(label).or_default();
        }
        current.terminal_output = Some(output);
        self.last_input = Some(input.as_slice().to_vec());
        Ok(())
    }

    /// Minimizes the accumulated keys into an [`Fst`].
    pub fn compile(self) -> Result<Fst<O>> {
        let mut nodes: Vec<Node<O>> = Vec::new();
        let mut seen: HashMap<NodeKey<O>, usize> = HashMap::new();
        let root = self.emit(&self.root, true, &mut nodes, &mut seen);
        Ok(Fst {
            outputs: self.outputs,
            nodes,
            root: root.1,
        })
    }

    /// Emits `node` (and its subtree), returning its accumulated output and id.
    ///
    /// `node_acc` is the longest prefix common to every full output below
    /// `node`. Arc outputs and the final output store only the part beyond it,
    /// so the root — which nothing accumulates above — starts from "no output".
    fn emit(
        &self,
        node: &TrieNode<O>,
        is_root: bool,
        nodes: &mut Vec<Node<O>>,
        seen: &mut HashMap<NodeKey<O>, usize>,
    ) -> (O, usize) {
        let mut children: Vec<(i32, O, usize)> = Vec::with_capacity(node.children.len());
        for (&label, child) in &node.children {
            let (acc, id) = self.emit(child, false, nodes, seen);
            children.push((label, acc, id));
        }

        let mut common: Option<O> = node.terminal_output.clone();
        for (_, acc, _) in &children {
            common = Some(match common {
                None => acc.clone(),
                Some(current) => self.outputs.common(&current, acc),
            });
        }
        let true_acc = common.unwrap_or_else(|| self.outputs.get_no_output());
        let effective = if is_root {
            self.outputs.get_no_output()
        } else {
            true_acc.clone()
        };

        let arcs: Vec<FstArc<O>> = children
            .into_iter()
            .map(|(label, acc, target)| FstArc {
                label,
                target,
                output: self.outputs.subtract(&acc, &effective),
            })
            .collect();
        let final_output = node.terminal_output.as_ref().map_or_else(
            || self.outputs.get_no_output(),
            |o| self.outputs.subtract(o, &effective),
        );
        let is_terminal = node.terminal_output.is_some();

        let key = NodeKey {
            is_terminal,
            final_output: final_output.clone(),
            arcs: arcs
                .iter()
                .map(|arc| (arc.label, arc.target, arc.output.clone()))
                .collect(),
        };
        // The root is never merged: it has no parent and must stay distinct.
        if !is_root && let Some(&existing) = seen.get(&key) {
            return (true_acc, existing);
        }
        let id = nodes.len();
        nodes.push(Node {
            is_terminal,
            final_output,
            arcs,
        });
        if !is_root {
            seen.insert(key, id);
        }
        (true_acc, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};
    use crate::util::BytesRef;
    use crate::util::fst::{ByteSequenceOutputs, PositiveIntOutputs};

    fn keys(pairs: &[(&str, &str)]) -> Fst<BytesRef> {
        let outputs = Arc::new(ByteSequenceOutputs::new());
        let mut compiler = FstCompiler::new(outputs);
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

    #[test]
    fn get_returns_exact_outputs() {
        let fst = keys(&[("ab", "3"), ("abc", "1"), ("abd", "2"), ("x", "4")]);
        assert_eq!(fst.get_bytes(b"abc").unwrap(), Some(BytesRef::from("1")));
        assert_eq!(fst.get_bytes(b"abd").unwrap(), Some(BytesRef::from("2")));
        assert_eq!(fst.get_bytes(b"ab").unwrap(), Some(BytesRef::from("3")));
        assert_eq!(fst.get_bytes(b"x").unwrap(), Some(BytesRef::from("4")));
        assert_eq!(fst.get_bytes(b"abe").unwrap(), None);
        assert_eq!(fst.get_bytes(b"").unwrap(), None);
        assert_eq!(fst.get_bytes(b"z").unwrap(), None);
    }

    #[test]
    fn empty_key_is_supported() {
        let fst = keys(&[("", "root"), ("a", "leaf")]);
        assert_eq!(fst.get_bytes(b"").unwrap(), Some(BytesRef::from("root")));
        assert_eq!(fst.get_bytes(b"a").unwrap(), Some(BytesRef::from("leaf")));
    }

    #[test]
    fn shared_prefixes_and_suffixes_are_merged() {
        // "ab"/"ac": the two terminal leaves are identical, so they merge; the
        // 'a' node is shared by both keys.
        let prefix = keys(&[("ab", ""), ("ac", "")]);
        assert_eq!(prefix.node_count(), 3); // root, 'a', one shared terminal leaf
        assert_eq!(prefix.arc_count(), 3); // root->a, a->b, a->c

        // "ab"/"cb": the 'a' and 'c' nodes are identical (both point at the same
        // 'b' leaf), so they merge into a single shared node.
        let suffix = keys(&[("ab", ""), ("cb", "")]);
        assert_eq!(suffix.node_count(), 3); // root, one shared mid node, one leaf
        assert_eq!(suffix.arc_count(), 3); // root->a, root->c, mid->b
    }

    #[test]
    fn roundtrips_through_bytes() {
        let fst = keys(&[("ab", "3"), ("abc", "1"), ("x", "4")]);
        let mut out = ByteArrayDataOutput::new();
        fst.write_to(&mut out).unwrap();

        let outputs = Arc::new(ByteSequenceOutputs::new());
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = Fst::read_from(&mut input, outputs).unwrap();
        assert_eq!(restored.node_count(), fst.node_count());
        assert_eq!(
            restored.get_bytes(b"abc").unwrap(),
            Some(BytesRef::from("1"))
        );
        assert_eq!(restored.get_bytes(b"x").unwrap(), Some(BytesRef::from("4")));
        assert_eq!(restored.get_bytes(b"zz").unwrap(), None);
    }

    #[test]
    fn positive_int_outputs_sum_along_the_path() {
        let outputs = Arc::new(PositiveIntOutputs::new());
        let mut compiler = FstCompiler::new(outputs);
        for (key, weight) in [("a", 5i64), ("ab", 7), ("b", 2)] {
            compiler
                .add(&IntsRef::new(key.bytes().map(i32::from).collect()), weight)
                .unwrap();
        }
        let fst = compiler.compile().unwrap();
        assert_eq!(fst.get_bytes(b"a").unwrap(), Some(5));
        assert_eq!(fst.get_bytes(b"ab").unwrap(), Some(7));
        assert_eq!(fst.get_bytes(b"b").unwrap(), Some(2));
        assert_eq!(fst.get_bytes(b"c").unwrap(), None);
    }

    #[test]
    fn out_of_order_inputs_are_rejected() {
        let outputs = Arc::new(ByteSequenceOutputs::new());
        let mut compiler = FstCompiler::new(outputs);
        compiler
            .add(&IntsRef::new(vec![b'b' as i32]), BytesRef::new())
            .unwrap();
        assert!(
            compiler
                .add(&IntsRef::new(vec![b'a' as i32]), BytesRef::new())
                .is_err()
        );
        assert!(
            compiler
                .add(&IntsRef::new(vec![b'b' as i32]), BytesRef::new())
                .is_err()
        );
    }
}
