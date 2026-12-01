//! An incremental HNSW (hierarchical navigable small world) graph builder.
//!
//! Mirrors the graph Lucene's `Lucene99HnswVectorsFormat` builds for
//! approximate nearest-neighbour search. Nodes are inserted one at a time: each
//! gets a random level, is linked to its nearest neighbours on every level up to
//! its own, and its neighbours' lists are pruned back to the connection budget.
//!
//! The builder is generic over a **distance** closure `Fn(&[f32], &[f32]) -> f32`
//! where a **lower** value means the vectors are closer. It therefore lives in
//! `util` and does not depend on the index module; a caller derives the closure
//! from a [`VectorSimilarityFunction`](crate::index::VectorSimilarityFunction).

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashSet};

/// The highest level a node may occupy, capping the random level assignment.
const MAX_LEVEL: usize = 32;

/// The construction parameters of an HNSW graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HnswConfig {
    max_connections: usize,
    beam_width: usize,
}

impl HnswConfig {
    /// Creates a configuration with `max_connections` neighbours per node
    /// (`M`) and the given construction beam width (`efConstruction`).
    pub const fn new(max_connections: usize, beam_width: usize) -> Self {
        HnswConfig {
            max_connections,
            beam_width,
        }
    }

    /// The maximum number of neighbours kept per node above level 0 (`M`).
    pub const fn max_connections(&self) -> usize {
        self.max_connections
    }

    /// The construction beam width (`efConstruction`).
    pub const fn beam_width(&self) -> usize {
        self.beam_width
    }
}

/// One node of a built HNSW graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HnswNode {
    /// The node's top level; it participates in levels `0..=level`.
    pub level: usize,
    /// Neighbour lists, one per level from `0..=level`, in insertion order.
    pub neighbors: Vec<Vec<u32>>,
}

/// A built HNSW graph over the inserted vectors.
pub struct HnswGraph {
    nodes: Vec<HnswNode>,
    vectors: Vec<Vec<f32>>,
    entry_point: u32,
    max_level: usize,
    config: HnswConfig,
}

impl HnswGraph {
    /// The number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the graph has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Every node, in insertion order.
    pub fn nodes(&self) -> &[HnswNode] {
        &self.nodes
    }

    /// One node, if its index is in range.
    pub fn node(&self, index: u32) -> Option<&HnswNode> {
        self.nodes.get(index as usize)
    }

    /// The vector stored for `index`, if it is in range.
    pub fn vector(&self, index: u32) -> Option<&[f32]> {
        self.vectors.get(index as usize).map(Vec::as_slice)
    }

    /// The entry-point node index; `0` for an empty graph.
    pub fn entry_point(&self) -> u32 {
        self.entry_point
    }

    /// The highest level any node occupies.
    pub fn max_level(&self) -> usize {
        self.max_level
    }

    /// The construction parameters.
    pub fn config(&self) -> HnswConfig {
        self.config
    }

    /// The indices of the `k` nodes nearest `query`.
    ///
    /// Searches with beam width `ef` (raised to at least `k`), descending the
    /// graph from the entry point and refining at level 0. `distance` must match
    /// the metric the graph was built with.
    pub fn search(
        &self,
        query: &[f32],
        k: usize,
        ef: usize,
        distance: &impl Fn(&[f32], &[f32]) -> f32,
    ) -> Vec<u32> {
        if self.nodes.is_empty() || k == 0 {
            return Vec::new();
        }
        let ef = ef.max(k).max(1);

        // Greedy descent from the top level down to level 1.
        let mut current = self.entry_point;
        let mut current_distance = distance(&self.vectors[current as usize], query);
        for level in (1..=self.max_level).rev() {
            loop {
                let mut changed = false;
                let neighbors = self.nodes[current as usize]
                    .neighbors
                    .get(level)
                    .cloned()
                    .unwrap_or_default();
                for neighbor in neighbors {
                    let d = distance(&self.vectors[neighbor as usize], query);
                    if d < current_distance {
                        current = neighbor;
                        current_distance = d;
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
        }

        // Beam search at level 0.
        let found = search_level(
            &[current],
            ef,
            0,
            &|node: u32| distance(&self.vectors[node as usize], query),
            &|node: u32, level: usize| {
                self.nodes[node as usize]
                    .neighbors
                    .get(level)
                    .cloned()
                    .unwrap_or_default()
            },
        );
        found.into_iter().take(k).map(|(node, _)| node).collect()
    }
}

/// Beam-searches one graph level, returning up to `ef` nearest nodes, closest
/// first.
///
/// `distance(node)` returns the distance from `node` to the query, and
/// `neighbors(node, level)` returns the node's neighbours at `level`. The result
/// is sorted by ascending distance with ties broken by ascending node index.
pub fn search_level(
    entry_points: &[u32],
    ef: usize,
    level: usize,
    distance: &impl Fn(u32) -> f32,
    neighbors: &impl Fn(u32, usize) -> Vec<u32>,
) -> Vec<(u32, f32)> {
    search_level_filtered(entry_points, ef, level, distance, neighbors, &|_| true)
}

/// Beam-searches one graph level, keeping only nodes `accept` admits.
///
/// The walk is identical to [`search_level`], but a node is added to the result
/// set only when `accept(node)` holds; other nodes are still expanded so the
/// beam can travel *through* rejected regions to reach accepted ones. The result
/// therefore holds at most `ef` accepted nodes, closest first.
pub fn search_level_filtered(
    entry_points: &[u32],
    ef: usize,
    level: usize,
    distance: &impl Fn(u32) -> f32,
    neighbors: &impl Fn(u32, usize) -> Vec<u32>,
    accept: &impl Fn(u32) -> bool,
) -> Vec<(u32, f32)> {
    let ef = ef.max(1);
    let mut visited: HashSet<u32> = HashSet::new();
    // Min-heap of candidates to expand, max-heap of the best `ef` found.
    let mut candidates: BinaryHeap<Reverse<DistanceNode>> = BinaryHeap::new();
    let mut results: BinaryHeap<DistanceNode> = BinaryHeap::new();

    for &entry in entry_points {
        if visited.insert(entry) {
            let d = distance(entry);
            candidates.push(Reverse(DistanceNode {
                distance: d,
                node: entry,
            }));
            if accept(entry) {
                results.push(DistanceNode {
                    distance: d,
                    node: entry,
                });
            }
        }
    }
    while results.len() > ef {
        results.pop();
    }

    while let Some(Reverse(current)) = candidates.pop() {
        if results.len() >= ef
            && results
                .peek()
                .is_some_and(|worst| current.distance > worst.distance)
        {
            break;
        }
        for neighbor in neighbors(current.node, level) {
            if !visited.insert(neighbor) {
                continue;
            }
            let d = distance(neighbor);
            let worst = results.peek().map(|node| node.distance);
            if results.len() < ef || worst.is_some_and(|w| d < w) {
                candidates.push(Reverse(DistanceNode {
                    distance: d,
                    node: neighbor,
                }));
                if accept(neighbor) {
                    results.push(DistanceNode {
                        distance: d,
                        node: neighbor,
                    });
                    if results.len() > ef {
                        results.pop();
                    }
                }
            }
        }
    }

    let mut found: Vec<(u32, f32)> = results
        .into_iter()
        .map(|node| (node.node, node.distance))
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    found
}

/// A node paired with its distance, ordered so a max-heap keeps the farthest.
#[derive(Clone, Copy, Debug)]
struct DistanceNode {
    distance: f32,
    node: u32,
}

impl PartialEq for DistanceNode {
    fn eq(&self, other: &Self) -> bool {
        self.distance == other.distance && self.node == other.node
    }
}

impl Eq for DistanceNode {}

impl PartialOrd for DistanceNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DistanceNode {
    fn cmp(&self, other: &Self) -> Ordering {
        self.distance
            .total_cmp(&other.distance)
            .then_with(|| self.node.cmp(&other.node))
    }
}

/// Builds an HNSW graph incrementally.
pub struct HnswBuilder<F> {
    config: HnswConfig,
    metric: F,
    vectors: Vec<Vec<f32>>,
    levels: Vec<usize>,
    neighbors: Vec<Vec<Vec<u32>>>,
    entry_point: Option<u32>,
    max_level: usize,
    rng: HnswRng,
}

impl<F: Fn(&[f32], &[f32]) -> f32> HnswBuilder<F> {
    /// Creates an empty builder using `metric` (lower means closer).
    pub fn new(config: HnswConfig, metric: F) -> Self {
        HnswBuilder {
            config,
            metric,
            vectors: Vec::new(),
            levels: Vec::new(),
            neighbors: Vec::new(),
            entry_point: None,
            max_level: 0,
            rng: HnswRng::new(0x9E37_79B9_7F4A_7C15),
        }
    }

    /// The number of vectors inserted so far.
    pub fn len(&self) -> usize {
        self.vectors.len()
    }

    /// Whether nothing has been inserted.
    pub fn is_empty(&self) -> bool {
        self.vectors.is_empty()
    }

    /// Inserts `vector` and returns its node index.
    pub fn insert(&mut self, vector: &[f32]) -> u32 {
        let index = self.vectors.len() as u32;
        let level = self.random_level();
        self.vectors.push(vector.to_vec());
        self.levels.push(level);
        self.neighbors.push(vec![Vec::new(); level + 1]);

        let Some(entry) = self.entry_point else {
            self.entry_point = Some(index);
            self.max_level = level;
            return index;
        };

        // Greedy descent through the levels above the new node's top level.
        let mut current = entry;
        let mut current_distance = self.distance_to(current, vector);
        for l in (level + 1..=self.max_level).rev() {
            loop {
                let mut changed = false;
                let neighbors = self.neighbors[current as usize]
                    .get(l)
                    .cloned()
                    .unwrap_or_default();
                for neighbor in neighbors {
                    let d = self.distance_to(neighbor, vector);
                    if d < current_distance {
                        current = neighbor;
                        current_distance = d;
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
        }

        // Link at each level from the new node's top down to level 0.
        let top = level.min(self.max_level);
        let mut entry_points = vec![current];
        for l in (0..=top).rev() {
            let candidates = search_level(
                &entry_points,
                self.config.beam_width,
                l,
                &|node: u32| self.distance_to(node, vector),
                &|node: u32, level: usize| {
                    self.neighbors[node as usize]
                        .get(level)
                        .cloned()
                        .unwrap_or_default()
                },
            );
            let selected = self.select_neighbors(&candidates, self.max_connections_for(l));
            self.neighbors[index as usize][l] = selected.clone();
            for &neighbor in &selected {
                self.neighbors[neighbor as usize][l].push(index);
                self.prune(neighbor, l);
            }
            entry_points = candidates.iter().map(|&(node, _)| node).collect();
            if entry_points.is_empty() {
                entry_points = vec![current];
            }
        }

        if level > self.max_level {
            self.max_level = level;
            self.entry_point = Some(index);
        }
        index
    }

    /// Consumes the builder, returning the built graph.
    pub fn build(self) -> HnswGraph {
        let nodes = (0..self.vectors.len())
            .map(|index| HnswNode {
                level: self.levels[index],
                neighbors: self.neighbors[index].clone(),
            })
            .collect();
        HnswGraph {
            nodes,
            vectors: self.vectors,
            entry_point: self.entry_point.unwrap_or(0),
            max_level: self.max_level,
            config: self.config,
        }
    }

    fn distance_to(&self, node: u32, query: &[f32]) -> f32 {
        (self.metric)(&self.vectors[node as usize], query)
    }

    fn distance_between(&self, a: u32, b: u32) -> f32 {
        (self.metric)(&self.vectors[a as usize], &self.vectors[b as usize])
    }

    /// The neighbour budget: `2 * M` at level 0, `M` above.
    fn max_connections_for(&self, level: usize) -> usize {
        if level == 0 {
            self.config.max_connections * 2
        } else {
            self.config.max_connections
        }
    }

    /// Picks up to `m` neighbours from `candidates` (closest first) using the
    /// HNSW diversity heuristic: a candidate is kept only when it is closer to
    /// the query than to every already-kept neighbour.
    fn select_neighbors(&self, candidates: &[(u32, f32)], m: usize) -> Vec<u32> {
        let mut selected: Vec<u32> = Vec::with_capacity(m.min(candidates.len()));
        for &(candidate, candidate_distance) in candidates {
            if selected.len() >= m {
                break;
            }
            let keep = selected
                .iter()
                .all(|&chosen| self.distance_between(candidate, chosen) >= candidate_distance);
            if keep {
                selected.push(candidate);
            }
        }
        selected
    }

    /// Pushes a random top level from the geometric distribution with `p = 1/M`.
    fn random_level(&mut self) -> usize {
        let p = 1.0 / self.config.max_connections.max(2) as f32;
        let mut level = 0;
        while level < MAX_LEVEL && self.rng.next_unit() < p {
            level += 1;
        }
        level
    }

    /// Prunes `node`'s level-`level` neighbours back to the connection budget.
    fn prune(&mut self, node: u32, level: usize) {
        let m = self.max_connections_for(level);
        if self.neighbors[node as usize][level].len() <= m {
            return;
        }
        let mut candidates: Vec<(u32, f32)> = self.neighbors[node as usize][level]
            .iter()
            .map(|&neighbor| (neighbor, self.distance_between(node, neighbor)))
            .collect();
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        self.neighbors[node as usize][level] = self.select_neighbors(&candidates, m);
    }
}

/// A small xorshift64* generator, seeded for reproducible graphs.
struct HnswRng {
    state: u64,
}

impl HnswRng {
    fn new(seed: u64) -> Self {
        HnswRng { state: seed | 1 }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A value in `[0, 1)`.
    fn next_unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// Squared Euclidean distance: lower means closer.
    fn squared_euclidean(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b)
            .map(|(x, y)| {
                let diff = x - y;
                diff * diff
            })
            .sum()
    }

    fn random_vectors(count: usize, dims: usize, seed: u64) -> Vec<Vec<f32>> {
        let mut rng = HnswRng::new(seed);
        (0..count)
            .map(|_| (0..dims).map(|_| rng.next_unit() * 2.0 - 1.0).collect())
            .collect()
    }

    #[test]
    fn links_every_node_with_one_list_per_level() {
        let mut builder = HnswBuilder::new(HnswConfig::new(4, 16), squared_euclidean);
        for i in 0..12 {
            builder.insert(&[i as f32, 0.0]);
        }
        let graph = builder.build();

        assert_eq!(graph.len(), 12);
        assert!(!graph.is_empty());
        assert_eq!(
            graph.max_level(),
            graph.nodes().iter().map(|node| node.level).max().unwrap()
        );
        for node in graph.nodes() {
            assert_eq!(node.neighbors.len(), node.level + 1);
        }
        // On a line, the query at the origin finds the three closest nodes.
        let mut found = graph.search(&[0.0, 0.0], 3, 32, &squared_euclidean);
        found.sort_unstable();
        assert_eq!(found, vec![0, 1, 2]);
    }

    #[test]
    fn graph_recall_matches_brute_force() {
        let vectors = random_vectors(300, 8, 42);
        let mut builder = HnswBuilder::new(HnswConfig::new(16, 100), squared_euclidean);
        for vector in &vectors {
            builder.insert(vector);
        }
        let graph = builder.build();

        let k = 10;
        let mut hits = 0usize;
        for query in &vectors[..30] {
            let mut brute: Vec<(usize, f32)> = vectors
                .iter()
                .enumerate()
                .map(|(index, vector)| (index, squared_euclidean(vector, query)))
                .collect();
            brute.sort_by(|a, b| a.1.total_cmp(&b.1));
            let expected: HashSet<usize> = brute.iter().take(k).map(|(index, _)| *index).collect();

            let found = graph.search(query, k, 64, &squared_euclidean);
            assert_eq!(found.len(), k);
            for node in found {
                assert!(expected.contains(&(node as usize)));
            }
            hits += k;
        }
        assert_eq!(hits, 30 * k);
    }

    #[test]
    fn search_level_returns_closest_first() {
        // A path graph 0-1-2-3-4 where the query is at node 0.
        let neighbors = |node: u32, _level: usize| -> Vec<u32> {
            let mut result = Vec::new();
            if node > 0 {
                result.push(node - 1);
            }
            if node < 4 {
                result.push(node + 1);
            }
            result
        };
        let distance = |node: u32| node as f32;
        let found = search_level(&[0], 4, 0, &distance, &neighbors);
        assert_eq!(found, vec![(0, 0.0), (1, 1.0), (2, 2.0), (3, 3.0)]);
    }

    #[test]
    fn empty_builder_builds_an_empty_graph() {
        let builder = HnswBuilder::new(HnswConfig::new(4, 16), squared_euclidean);
        let graph = builder.build();
        assert!(graph.is_empty());
        assert_eq!(graph.search(&[0.0], 3, 8, &squared_euclidean), Vec::new());
    }
}
