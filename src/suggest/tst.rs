//! Ternary-search-tree suggestions, Lucene's
//! `org.apache.lucene.search.suggest.tst`.
//!
//! A [ternary search tree](https://en.wikipedia.org/wiki/Ternary_search_tree)
//! stores a sorted string dictionary as a series of binary search trees: each
//! node splits on one code unit and links to a *lo* child (smaller unit), a
//! *hi* child (greater unit) and an *eq* child (the next unit of the key). Keys
//! are indexed by UTF-16 code unit, exactly as Lucene's `char`-keyed tree does,
//! and [`TSTLookup`] sorts its input into that same order before building a
//! balanced tree.

use std::cmp::Ordering;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::util::BoundedPriorityQueue;

use super::{Lookup, LookupResult};

/// One node of a ternary search tree, Lucene's `TernaryTreeNode`.
///
/// A node that ends a key carries the whole key in `token` and its weight in
/// `val`; internal nodes carry neither. A key that is a prefix of another key
/// is both: it has a `token` *and* an `eq_kid`.
#[derive(Clone, Debug, Default)]
pub struct TernaryTreeNode {
    /// The UTF-16 code unit this node splits on, Lucene's `char splitchar`.
    pub splitchar: u16,
    /// The subtree of smaller split units.
    pub lo_kid: Option<Box<TernaryTreeNode>>,
    /// The subtree continuing with the key's next unit.
    pub eq_kid: Option<Box<TernaryTreeNode>>,
    /// The subtree of greater split units.
    pub hi_kid: Option<Box<TernaryTreeNode>>,
    /// The complete key, stored at the node that ends it.
    pub token: Option<String>,
    /// The key's weight, stored beside `token`.
    pub val: Option<i64>,
}

impl TernaryTreeNode {
    /// Creates a node splitting on `splitchar`.
    pub fn new(splitchar: u16) -> Self {
        TernaryTreeNode {
            splitchar,
            ..TernaryTreeNode::default()
        }
    }
}

/// The insert/auto-complete operations over a [`TernaryTreeNode`] tree,
/// Lucene's `TSTAutocomplete`.
#[derive(Debug, Default)]
pub struct TSTAutocomplete;

impl TSTAutocomplete {
    /// Creates the (stateless) helper.
    pub fn new() -> Self {
        TSTAutocomplete
    }

    /// Inserts the already-sorted `tokens` in middle/small/big order, which
    /// balances the resulting tree, Lucene's `balancedTree`.
    ///
    /// `vals` holds one weight per token and `root` the tree to fill; the
    /// recursion is over the index range `lo..=hi`.
    pub fn balanced_tree(
        &self,
        tokens: &[Vec<u16>],
        vals: &[i64],
        lo: isize,
        hi: isize,
        root: &mut Option<Box<TernaryTreeNode>>,
    ) {
        if lo > hi {
            return;
        }
        let mid = (lo + hi) / 2;
        let index = mid as usize;
        Self::insert(root, &tokens[index], vals[index], 0);
        self.balanced_tree(tokens, vals, lo, mid - 1, root);
        self.balanced_tree(tokens, vals, mid + 1, hi, root);
    }

    /// Inserts `key` below `node`, descending one code unit at a time, Lucene's
    /// `insert`.
    ///
    /// Lucene's version returns the (possibly new) subtree root so its caller
    /// can reassign; here the subtree is threaded as a mutable `Option`, so the
    /// node is written in place. Inserting a key that already exists replaces
    /// its weight.
    pub fn insert(node: &mut Option<Box<TernaryTreeNode>>, key: &[u16], val: i64, x: usize) {
        if x >= key.len() {
            return;
        }
        let unit = key[x];
        match node {
            None => {
                let mut created = TernaryTreeNode::new(unit);
                if x + 1 < key.len() {
                    Self::insert(&mut created.eq_kid, key, val, x + 1);
                } else {
                    created.token = Some(decode_units(key));
                    created.val = Some(val);
                }
                *node = Some(Box::new(created));
            }
            Some(existing) => match existing.splitchar.cmp(&unit) {
                Ordering::Greater => Self::insert(&mut existing.lo_kid, key, val, x),
                Ordering::Less => Self::insert(&mut existing.hi_kid, key, val, x),
                Ordering::Equal => {
                    if x + 1 < key.len() {
                        Self::insert(&mut existing.eq_kid, key, val, x + 1);
                    } else {
                        existing.token = Some(decode_units(key));
                        existing.val = Some(val);
                    }
                }
            },
        }
    }

    /// Collects every stored key below `root` that starts with `key`, Lucene's
    /// `prefixCompletion`.
    ///
    /// The walk first descends to the node ending `key`, then depth-first
    /// traverses its subtree, pushing each node that ends a key. An empty
    /// prefix yields nothing (Lucene's would raise an index error).
    pub fn prefix_completion<'a>(
        &self,
        root: &'a Option<Box<TernaryTreeNode>>,
        key: &[u16],
    ) -> Vec<&'a TernaryTreeNode> {
        let mut suggest = Vec::new();
        if key.is_empty() {
            return suggest;
        }

        let mut current = root.as_deref();
        let mut x = 0usize;
        while let Some(node) = current {
            if key[x] < node.splitchar {
                current = node.lo_kid.as_deref();
            } else if key[x] == node.splitchar {
                if x == key.len() - 1 {
                    break;
                }
                x += 1;
                current = node.eq_kid.as_deref();
            } else {
                current = node.hi_kid.as_deref();
            }
        }

        let Some(found) = current else {
            return suggest;
        };
        match (found.eq_kid.is_none(), found.token.is_some()) {
            // A dead end: the prefix is not a key and leads nowhere.
            (true, false) => return suggest,
            // A leaf: it holds the only match.
            (true, true) => {
                suggest.push(found);
                return suggest;
            }
            // A key that is also a prefix of longer keys: it leads the list.
            (false, true) => suggest.push(found),
            (false, false) => {}
        }

        let mut stack: Vec<&TernaryTreeNode> = Vec::new();
        stack.push(found.eq_kid.as_deref().expect("checked above"));
        while let Some(top) = stack.pop() {
            if top.token.is_some() {
                suggest.push(top);
            }
            if let Some(kid) = top.eq_kid.as_deref() {
                stack.push(kid);
            }
            if let Some(kid) = top.lo_kid.as_deref() {
                stack.push(kid);
            }
            if let Some(kid) = top.hi_kid.as_deref() {
                stack.push(kid);
            }
        }
        suggest
    }
}

/// Decodes UTF-16 code units back into a `String`, Lucene's `CharsRef` path.
fn decode_units(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// Encodes a key the way the tree indexes it: by UTF-16 code unit.
fn encode_units(key: &str) -> Vec<u16> {
    key.encode_utf16().collect()
}

/// The tree-node masks Lucene writes for the present children and payload.
const LO_KID: u8 = 0x01;
const EQ_KID: u8 = 0x02;
const HI_KID: u8 = 0x04;
const HAS_TOKEN: u8 = 0x08;
const HAS_VALUE: u8 = 0x10;

/// Writes a node pre-order, Lucene's `writeRecursively`.
fn write_recursively(out: &mut dyn DataOutput, node: &TernaryTreeNode) -> Result<()> {
    // Lucene writes the split unit as a one-code-unit string; an unpaired
    // surrogate becomes `?` exactly as its `UTF16toUTF8` does.
    let splitchar = char::from_u32(u32::from(node.splitchar)).unwrap_or('?');
    out.write_string(&splitchar.to_string())?;

    let mut mask = 0u8;
    if node.eq_kid.is_some() {
        mask |= EQ_KID;
    }
    if node.lo_kid.is_some() {
        mask |= LO_KID;
    }
    if node.hi_kid.is_some() {
        mask |= HI_KID;
    }
    if node.token.is_some() {
        mask |= HAS_TOKEN;
    }
    if node.val.is_some() {
        mask |= HAS_VALUE;
    }
    out.write_byte(mask)?;
    if let Some(token) = &node.token {
        out.write_string(token)?;
    }
    if let Some(val) = node.val {
        out.write_long(val)?;
    }
    if let Some(kid) = node.lo_kid.as_deref() {
        write_recursively(out, kid)?;
    }
    if let Some(kid) = node.eq_kid.as_deref() {
        write_recursively(out, kid)?;
    }
    if let Some(kid) = node.hi_kid.as_deref() {
        write_recursively(out, kid)?;
    }
    Ok(())
}

/// Reads a node pre-order, Lucene's `readRecursively`.
fn read_recursively(input: &mut dyn DataInput, node: &mut TernaryTreeNode) -> Result<()> {
    let splitchar = input.read_string()?;
    node.splitchar = splitchar.encode_utf16().next().unwrap_or(0);
    let mask = input.read_byte()?;
    if mask & HAS_TOKEN != 0 {
        node.token = Some(input.read_string()?);
    }
    if mask & HAS_VALUE != 0 {
        node.val = Some(input.read_long()?);
    }
    if mask & LO_KID != 0 {
        let mut kid = TernaryTreeNode::default();
        read_recursively(input, &mut kid)?;
        node.lo_kid = Some(Box::new(kid));
    }
    if mask & EQ_KID != 0 {
        let mut kid = TernaryTreeNode::default();
        read_recursively(input, &mut kid)?;
        node.eq_kid = Some(Box::new(kid));
    }
    if mask & HI_KID != 0 {
        let mut kid = TernaryTreeNode::default();
        read_recursively(input, &mut kid)?;
        node.hi_kid = Some(Box::new(kid));
    }
    Ok(())
}

/// A suggester backed by a ternary search tree, Lucene's `TSTLookup`.
///
/// Unlike the FST-based suggesters this stores the whole dictionary in memory
/// as a tree keyed by UTF-16 code unit, so it can be built and queried without
/// compiling an automaton; it trades the FST's suffix sharing for a much
/// smaller implementation.
///
/// The tree always keeps Lucene's sentinel root, a node splitting on code unit
/// `0` whose whole subtrees hang off its `hi_kid`.
#[derive(Debug)]
pub struct TSTLookup {
    root: Option<Box<TernaryTreeNode>>,
    autocomplete: TSTAutocomplete,
    count: i64,
}

impl TSTLookup {
    /// Creates an empty suggester.
    pub fn new() -> Self {
        TSTLookup {
            root: Some(Box::new(TernaryTreeNode::default())),
            autocomplete: TSTAutocomplete::new(),
            count: 0,
        }
    }

    /// Builds the suggester from `(surface, weight)` entries, Lucene's
    /// `build(InputIterator)`.
    ///
    /// Entries are sorted into UTF-16 code-unit order (the order the tree
    /// indexes them in) with weights ascending as the tie-break; a surface form
    /// that appears more than once therefore collapses onto whichever of its
    /// entries the balanced insertion visits last. Lucene would reject
    /// payloads and contexts here; this API has neither.
    pub fn build<I>(&mut self, entries: I) -> Result<()>
    where
        I: IntoIterator<Item = (String, i64)>,
    {
        let mut entries: Vec<(String, i64)> = entries.into_iter().collect();
        entries.sort_by(|left, right| {
            encode_units(&left.0)
                .cmp(&encode_units(&right.0))
                .then_with(|| left.1.cmp(&right.1))
        });

        self.root = Some(Box::new(TernaryTreeNode::default()));
        self.count = entries.len() as i64;

        let tokens: Vec<Vec<u16>> = entries.iter().map(|(key, _)| encode_units(key)).collect();
        let vals: Vec<i64> = entries.iter().map(|(_, weight)| *weight).collect();
        if !tokens.is_empty() {
            self.autocomplete.balanced_tree(
                &tokens,
                &vals,
                0,
                tokens.len() as isize - 1,
                &mut self.root,
            );
        }
        Ok(())
    }

    /// Builds the suggester from `(surface, weight)` string pairs.
    pub fn from_pairs(pairs: &[(&str, i64)]) -> Result<Self> {
        let mut lookup = TSTLookup::new();
        lookup.build(
            pairs
                .iter()
                .map(|(surface, weight)| ((*surface).to_string(), *weight)),
        )?;
        Ok(lookup)
    }

    /// Inserts `key` with `value`, replacing any weight already stored,
    /// Lucene's `add`.
    pub fn add(&mut self, key: &str, value: i64) {
        let units = encode_units(key);
        TSTAutocomplete::insert(&mut self.root, &units, value, 0);
    }

    /// The weight stored for `key`, or `None` when it is absent, Lucene's
    /// `get`.
    pub fn get(&self, key: &str) -> Option<i64> {
        let units = encode_units(key);
        self.autocomplete
            .prefix_completion(&self.root, &units)
            .into_iter()
            .find(|node| node.token.as_deref() == Some(key))
            .and_then(|node| node.val)
    }

    /// Looks up `num` suggestions for `key`, choosing the ordering explicitly.
    ///
    /// With `only_more_popular` the `num` *highest-weight* completions are
    /// returned; otherwise the first `num` in tree-traversal order, Lucene's
    /// `lookup(..., boolean onlyMorePopular, int num)`.
    pub fn lookup_with(&self, key: &str, num: usize, only_more_popular: bool) -> Vec<LookupResult> {
        let units = encode_units(key);
        let matches = self.autocomplete.prefix_completion(&self.root, &units);
        if matches.is_empty() {
            return Vec::new();
        }
        if only_more_popular {
            let mut queue = BoundedPriorityQueue::new(num, |left: &LookupResult, right| {
                left.weight < right.weight
            });
            for node in matches {
                queue.insert_with_overflow(LookupResult {
                    key: node.token.clone().unwrap_or_default(),
                    weight: node.val.unwrap_or(0),
                });
            }
            let mut results = queue.into_sorted_vec();
            results.reverse();
            results
        } else {
            let take = num.min(matches.len());
            matches
                .iter()
                .take(take)
                .map(|node| LookupResult {
                    key: node.token.clone().unwrap_or_default(),
                    weight: node.val.unwrap_or(0),
                })
                .collect()
        }
    }

    /// Writes the tree to `out`, Lucene's `store`.
    pub fn store(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vlong(self.count)?;
        match self.root.as_deref() {
            Some(root) => write_recursively(out, root),
            None => Err(Error::corrupt("ternary tree has no root")),
        }
    }

    /// Reads a tree written by [`store`](Self::store), Lucene's `load`.
    pub fn load(input: &mut dyn DataInput) -> Result<Self> {
        let count = input.read_vlong()?;
        if count < 0 {
            return Err(Error::corrupt(format!(
                "negative suggestion count: {count}"
            )));
        }
        let mut root = TernaryTreeNode::default();
        read_recursively(input, &mut root)?;
        Ok(TSTLookup {
            root: Some(Box::new(root)),
            autocomplete: TSTAutocomplete::new(),
            count,
        })
    }
}

impl Default for TSTLookup {
    fn default() -> Self {
        TSTLookup::new()
    }
}

impl Lookup for TSTLookup {
    fn count(&self) -> usize {
        self.count as usize
    }

    fn lookup(&self, key: &str, num: usize) -> Result<Vec<LookupResult>> {
        // Lucene's default is traversal order, not popularity order.
        Ok(self.lookup_with(key, num, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    fn keys(results: &[LookupResult]) -> Vec<&str> {
        results.iter().map(|result| result.key.as_str()).collect()
    }

    fn fruits() -> TSTLookup {
        TSTLookup::from_pairs(&[
            ("apple", 10),
            ("app", 5),
            ("apricot", 3),
            ("banana", 7),
            ("apples", 1),
        ])
        .unwrap()
    }

    #[test]
    fn insert_and_get_round_trip() {
        let mut lookup = TSTLookup::new();
        assert_eq!(lookup.count(), 0);
        lookup.add("cat", 3);
        lookup.add("car", 2);
        lookup.add("cart", 9);
        assert_eq!(lookup.get("cat"), Some(3));
        assert_eq!(lookup.get("car"), Some(2));
        assert_eq!(lookup.get("cart"), Some(9));
        assert_eq!(lookup.get("ca"), None);
        assert_eq!(lookup.get("dogs"), None);

        // Re-adding a key replaces its weight.
        lookup.add("cat", 42);
        assert_eq!(lookup.get("cat"), Some(42));
    }

    #[test]
    fn build_completes_by_prefix_in_traversal_order() {
        let lookup = fruits();
        assert_eq!(lookup.count(), 5);
        // "app" is a key and a prefix of "apple"/"apples".
        let results = lookup.lookup("app", 10).unwrap();
        assert_eq!(keys(&results), ["app", "apple", "apples"]);
        // The depth-first walk visits a node's greater units first, so the
        // apricot branch comes before the apple one.
        assert_eq!(
            keys(&lookup.lookup("ap", 10).unwrap()),
            ["app", "apricot", "apple", "apples"]
        );
        // A leaf.
        assert_eq!(keys(&lookup.lookup("ban", 10).unwrap()), ["banana"]);
        // The limit is respected.
        assert_eq!(keys(&lookup.lookup("app", 2).unwrap()), ["app", "apple"]);
        assert!(lookup.lookup("zzz", 10).unwrap().is_empty());
        assert!(lookup.lookup("", 10).unwrap().is_empty());
    }

    #[test]
    fn lookup_only_more_popular_orders_by_weight() {
        let lookup = fruits();
        let results = lookup.lookup_with("app", 10, true);
        assert_eq!(keys(&results), ["apple", "app", "apples"]);
        assert_eq!(results[0].weight, 10);
        assert_eq!(results[1].weight, 5);
        assert_eq!(results[2].weight, 1);

        // Only the two heaviest survive the bound.
        let top = lookup.lookup_with("ap", 2, true);
        assert_eq!(keys(&top), ["apple", "app"]);
        assert!(lookup.lookup_with("app", 0, true).is_empty());
    }

    #[test]
    fn build_collapses_duplicate_surfaces() {
        // With two entries the balanced insertion visits the heavier duplicate
        // second, so it wins.
        let two = TSTLookup::from_pairs(&[("dup", 1), ("dup", 2)]).unwrap();
        assert_eq!(two.count(), 2);
        assert_eq!(two.get("dup"), Some(2));

        // `count` still records every input row, as Lucene does, even though
        // the tree holds a single node for the surface form.
        let three = TSTLookup::from_pairs(&[("dup", 1), ("dup", 2), ("other", 3)]).unwrap();
        assert_eq!(three.count(), 3);
        assert!(three.get("dup").is_some());
    }

    #[test]
    fn non_bmp_keys_are_indexed_by_utf16_code_unit() {
        // U+1D518 is two UTF-16 code units; the tree must split on each.
        let lookup =
            TSTLookup::from_pairs(&[("𝔘nicode", 1), ("𝔘niform", 2), ("unicorn", 3)]).unwrap();
        assert_eq!(lookup.get("𝔘nicode"), Some(1));
        assert_eq!(lookup.get("𝔘"), None);
        let results = lookup.lookup("𝔘", 10).unwrap();
        assert_eq!(keys(&results).len(), 2);
        assert!(keys(&results).contains(&"𝔘nicode"));
    }

    #[test]
    fn tree_survives_a_store_and_load() {
        let lookup = fruits();
        let mut out = ByteArrayDataOutput::new();
        lookup.store(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let restored = TSTLookup::load(&mut input).unwrap();
        assert_eq!(restored.count(), 5);
        assert_eq!(restored.get("app"), Some(5));
        assert_eq!(
            keys(&restored.lookup("app", 10).unwrap()),
            ["app", "apple", "apples"]
        );
        assert_eq!(
            keys(&restored.lookup_with("app", 10, true)),
            ["apple", "app", "apples"]
        );
    }

    #[test]
    fn autocomplete_prefix_completion_returns_nodes() {
        let lookup = fruits();
        let units = encode_units("app");
        let autocomplete = TSTAutocomplete::new();
        let nodes = autocomplete.prefix_completion(&lookup.root, &units);
        assert_eq!(nodes.len(), 3);
        // The exact key leads, then the longer keys.
        assert_eq!(nodes[0].token.as_deref(), Some("app"));
        assert_eq!(nodes[0].val, Some(5));
        assert!(nodes[1].token.is_some() && nodes[2].token.is_some());

        // A prefix that matches nothing.
        assert!(
            autocomplete
                .prefix_completion(&lookup.root, &encode_units("zz"))
                .is_empty()
        );
        // Reusing the helper is fine: it holds no state.
        let mut root = Some(Box::new(TernaryTreeNode::default()));
        TSTAutocomplete::insert(&mut root, &encode_units("key"), 1, 0);
        assert_eq!(
            autocomplete
                .prefix_completion(&root, &encode_units("k"))
                .len(),
            1
        );
    }
}
