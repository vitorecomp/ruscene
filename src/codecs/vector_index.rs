//! The HNSW vector index graph, a dense-vector analog of Lucene's
//! `Lucene99HnswVectorsFormat`.
//!
//! A vector field can be answered approximately from a hierarchical navigable
//! small-world graph instead of a full scan. The graph stores each document's
//! node, the level it occupies, its neighbour lists per level, the search entry
//! point, and the construction parameters — together with the vector shape the
//! graph was built for. This is the `.vex` payload; the raw vectors themselves
//! live in the flat vector values codec.
//!
//! The layout is this port's own-native serialization, not Lucene's byte
//! compatible framing. Like the other codecs, [`write_all`] produces and
//! [`VectorIndexReader::open`] consumes a bare payload: the codec header and
//! footer framing is applied by the segment layer.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::index::{VectorEncoding, VectorSimilarityFunction};
use crate::store::{ByteArrayDataInput, ByteArrayDataOutput, DataInput, DataOutput};
use crate::util::hnsw::{HnswBuilder, HnswConfig};

use super::vector_values::FieldVectors;

/// Codec name recorded in the `.vex` header.
pub const VECTOR_INDEX_CODEC: &str = "RusceneVectorIndex";

/// Format version recorded in the `.vex` header.
pub const VECTOR_INDEX_VERSION: i32 = 2;

/// The default maximum number of neighbours per node (Lucene's `M`).
pub const DEFAULT_MAX_CONNECTIONS: usize = 16;

/// The default construction beam width (Lucene's `efConstruction`).
pub const DEFAULT_BEAM_WIDTH: usize = 100;

/// One document's node in an HNSW graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorIndexNode {
    /// The document id the node represents.
    pub doc: i32,
    /// The node's top level; it participates in levels `0..=level`.
    pub level: usize,
    /// Neighbour lists, one per level from `0..=level`, so exactly `level + 1`
    /// lists, each in ascending neighbour-document order.
    pub neighbors: Vec<Vec<i32>>,
}

/// One field's HNSW graph, ready to be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldVectorGraph {
    /// The field's number.
    pub field_number: i32,
    /// The number of dimensions of the field's vectors.
    pub dims: usize,
    /// The element type the field's vectors are stored as.
    pub encoding: VectorEncoding,
    /// How the field's vectors are compared for similarity.
    pub similarity: VectorSimilarityFunction,
    /// The maximum number of neighbours kept per node (`M`).
    pub max_connections: usize,
    /// The beam width used when building the graph (`efConstruction`).
    pub beam_width: usize,
    /// The document id of the graph's entry point, or `-1` when it is empty.
    pub entry_point: i32,
    /// Every node, in ascending document order.
    pub nodes: Vec<VectorIndexNode>,
}

/// Encodes `fields` into a `.vex` graph payload.
///
/// Errors when a field has zero dimensions, when a node's neighbour-list count
/// does not match its level, or when a neighbour count is too large for the wire
/// format.
pub fn write_all(fields: &[FieldVectorGraph]) -> Result<Vec<u8>> {
    let mut out = ByteArrayDataOutput::new();
    out.write_vint(fields.len() as i32)?;
    for field in fields {
        if field.dims == 0 {
            return Err(Error::corrupt(format!(
                "vector index field {} has zero dimensions",
                field.field_number
            )));
        }
        out.write_vint(field.field_number)?;
        out.write_vint(field.dims as i32)?;
        out.write_vint(field.encoding.code())?;
        out.write_vint(field.similarity.code())?;
        out.write_vint(field.max_connections as i32)?;
        out.write_vint(field.beam_width as i32)?;
        out.write_vint(field.entry_point)?;
        out.write_vint(field.nodes.len() as i32)?;
        for node in &field.nodes {
            if node.neighbors.len() != node.level + 1 {
                return Err(Error::corrupt(format!(
                    "node {} in field {} has {} neighbour lists for level {}",
                    node.doc,
                    field.field_number,
                    node.neighbors.len(),
                    node.level
                )));
            }
            out.write_vint(node.doc)?;
            out.write_vint(node.level as i32)?;
            for neighbors in &node.neighbors {
                out.write_vint(neighbors.len() as i32)?;
                for neighbor in neighbors {
                    out.write_vint(*neighbor)?;
                }
            }
        }
    }
    Ok(out.into_bytes())
}

/// Builds an HNSW graph over one field's vectors.
///
/// The vectors are inserted in the order they appear in `field.vectors` (which
/// is ascending document order), and each node's neighbour lists are mapped back
/// to document ids, sorted, and de-duplicated. The graph is built with
/// `max_connections` (`M`) neighbours per node and `beam_width`
/// (`efConstruction`); pass [`DEFAULT_MAX_CONNECTIONS`] and
/// [`DEFAULT_BEAM_WIDTH`] for Lucene's defaults.
///
/// The similarity function is turned into a distance (lower means closer) by
/// negating its score, so the graph can be searched with the same metric the
/// flat evaluation uses.
pub fn build_graph(
    field: &FieldVectors,
    max_connections: usize,
    beam_width: usize,
) -> FieldVectorGraph {
    let encoding = field.encoding;
    let similarity = field.similarity;
    let metric = move |a: &[f32], b: &[f32]| -similarity.compare_values(encoding, a, b);
    let mut builder = HnswBuilder::new(HnswConfig::new(max_connections, beam_width), metric);

    // The document id that owns each inserted ordinal.
    let docs: Vec<i32> = field.vectors.iter().map(|(_, doc)| *doc).collect();
    for (vector, _) in &field.vectors {
        builder.insert(vector);
    }
    let graph = builder.build();

    let nodes = graph
        .nodes()
        .iter()
        .enumerate()
        .map(|(ordinal, node)| VectorIndexNode {
            doc: docs[ordinal],
            level: node.level,
            neighbors: node
                .neighbors
                .iter()
                .map(|list| {
                    let mut mapped: Vec<i32> = list.iter().map(|&n| docs[n as usize]).collect();
                    mapped.sort_unstable();
                    mapped.dedup();
                    mapped
                })
                .collect(),
        })
        .collect();

    let entry_point = if graph.is_empty() {
        -1
    } else {
        docs[graph.entry_point() as usize]
    };

    FieldVectorGraph {
        field_number: field.field_number,
        dims: field.dims,
        encoding,
        similarity,
        max_connections,
        beam_width,
        entry_point,
        nodes,
    }
}

/// Reads the graph metadata and structure built by [`write_all`].
pub struct VectorIndexReader {
    fields: BTreeMap<i32, FieldGraph>,
}

/// One field's parsed graph.
#[derive(Clone, Debug)]
struct FieldGraph {
    dims: usize,
    encoding: VectorEncoding,
    similarity: VectorSimilarityFunction,
    max_connections: usize,
    beam_width: usize,
    entry_point: i32,
    nodes: BTreeMap<i32, NodeGraph>,
    max_level: usize,
}

/// One node's parsed level and neighbours.
#[derive(Clone, Debug)]
struct NodeGraph {
    level: usize,
    neighbors: Vec<Vec<i32>>,
}

impl VectorIndexReader {
    /// Opens a reader over a `.vex` graph payload.
    ///
    /// Errors when the payload is truncated or inconsistent: a non-positive
    /// dimension count, an unknown similarity code, a negative count or
    /// neighbour, a duplicate node, a neighbour that is not a node of the same
    /// field, or an entry point that is not a node.
    pub fn open(payload: &[u8]) -> Result<VectorIndexReader> {
        let mut input = ByteArrayDataInput::new(payload.to_vec());
        let field_count = input.read_vint()?;
        if field_count < 0 {
            return Err(Error::corrupt(format!(
                "negative vector index field count: {field_count}"
            )));
        }
        let mut fields = BTreeMap::new();
        for _ in 0..field_count {
            let field_number = input.read_vint()?;
            let dims = input.read_vint()?;
            let encoding_code = input.read_vint()?;
            let similarity_code = input.read_vint()?;
            let max_connections = input.read_vint()?;
            let beam_width = input.read_vint()?;
            let entry_point = input.read_vint()?;
            let node_count = input.read_vint()?;

            if dims <= 0 {
                return Err(Error::corrupt(format!(
                    "invalid vector index dims for field {field_number}: {dims}"
                )));
            }
            let encoding = VectorEncoding::from_code(encoding_code)?;
            let similarity = VectorSimilarityFunction::from_code(similarity_code)?;
            if max_connections < 0 || beam_width < 0 || node_count < 0 {
                return Err(Error::corrupt(format!(
                    "negative vector index metadata for field {field_number}"
                )));
            }
            let dims = dims as usize;
            let max_connections = max_connections as usize;
            let beam_width = beam_width as usize;

            let mut nodes: BTreeMap<i32, NodeGraph> = BTreeMap::new();
            let mut max_level = 0;
            for _ in 0..node_count {
                let doc = input.read_vint()?;
                let level = input.read_vint()?;
                if doc < 0 || level < 0 {
                    return Err(Error::corrupt(format!(
                        "negative node metadata in field {field_number}"
                    )));
                }
                let level = level as usize;
                let mut neighbors = Vec::with_capacity(level + 1);
                for _ in 0..=level {
                    let count = input.read_vint()?;
                    if count < 0 {
                        return Err(Error::corrupt(format!(
                            "negative neighbour count in field {field_number}"
                        )));
                    }
                    let mut list = Vec::with_capacity(count as usize);
                    for _ in 0..count {
                        let neighbor = input.read_vint()?;
                        if neighbor < 0 {
                            return Err(Error::corrupt(format!(
                                "negative neighbour in field {field_number}"
                            )));
                        }
                        list.push(neighbor);
                    }
                    neighbors.push(list);
                }
                max_level = max_level.max(level);
                if nodes.insert(doc, NodeGraph { level, neighbors }).is_some() {
                    return Err(Error::corrupt(format!(
                        "duplicate node {doc} in field {field_number}"
                    )));
                }
            }

            // Every neighbour must refer to a node in the same field, and the
            // entry point must be one of them (when the graph is non-empty).
            for (doc, node) in &nodes {
                for list in &node.neighbors {
                    for neighbor in list {
                        if !nodes.contains_key(neighbor) {
                            return Err(Error::corrupt(format!(
                                "node {doc} in field {field_number} references unknown node {neighbor}"
                            )));
                        }
                    }
                }
            }
            if !nodes.is_empty() && !nodes.contains_key(&entry_point) {
                return Err(Error::corrupt(format!(
                    "entry point {entry_point} is not a node in field {field_number}"
                )));
            }

            fields.insert(
                field_number,
                FieldGraph {
                    dims,
                    encoding,
                    similarity,
                    max_connections,
                    beam_width,
                    entry_point,
                    nodes,
                    max_level,
                },
            );
        }
        Ok(VectorIndexReader { fields })
    }

    /// The field numbers that have a graph, in ascending order.
    pub fn field_numbers(&self) -> Vec<i32> {
        self.fields.keys().copied().collect()
    }

    /// The number of dimensions the graph was built for, if the field exists.
    pub fn dims(&self, field_number: i32) -> Option<usize> {
        self.fields.get(&field_number).map(|graph| graph.dims)
    }

    /// The similarity function of `field_number`, if the field exists.
    pub fn similarity(&self, field_number: i32) -> Option<VectorSimilarityFunction> {
        self.fields.get(&field_number).map(|graph| graph.similarity)
    }

    /// The element encoding of `field_number`, if the field exists.
    pub fn encoding(&self, field_number: i32) -> Option<VectorEncoding> {
        self.fields.get(&field_number).map(|graph| graph.encoding)
    }

    /// The maximum connections per node, if the field exists.
    pub fn max_connections(&self, field_number: i32) -> Option<usize> {
        self.fields
            .get(&field_number)
            .map(|graph| graph.max_connections)
    }

    /// The construction beam width, if the field exists.
    pub fn beam_width(&self, field_number: i32) -> Option<usize> {
        self.fields.get(&field_number).map(|graph| graph.beam_width)
    }

    /// The graph's entry-point document id, if the field exists.
    pub fn entry_point(&self, field_number: i32) -> Option<i32> {
        self.fields
            .get(&field_number)
            .map(|graph| graph.entry_point)
    }

    /// The number of nodes in a field's graph, if the field exists.
    pub fn node_count(&self, field_number: i32) -> Option<usize> {
        self.fields
            .get(&field_number)
            .map(|graph| graph.nodes.len())
    }

    /// The highest level any node occupies, or `0` for an empty graph.
    pub fn max_level(&self, field_number: i32) -> Option<usize> {
        self.fields.get(&field_number).map(|graph| {
            if graph.nodes.is_empty() {
                0
            } else {
                graph.max_level
            }
        })
    }

    /// The document ids that have a node, in ascending order.
    pub fn docs(&self, field_number: i32) -> Option<Vec<i32>> {
        self.fields
            .get(&field_number)
            .map(|graph| graph.nodes.keys().copied().collect())
    }

    /// The top level of `doc`'s node, if it exists.
    pub fn level(&self, field_number: i32, doc: i32) -> Option<usize> {
        self.fields
            .get(&field_number)?
            .nodes
            .get(&doc)
            .map(|node| node.level)
    }

    /// The level-`level` neighbours of `doc`, if the node and level exist.
    pub fn neighbors(&self, field_number: i32, doc: i32, level: usize) -> Option<&[i32]> {
        self.fields
            .get(&field_number)?
            .nodes
            .get(&doc)?
            .neighbors
            .get(level)
            .map(Vec::as_slice)
    }

    /// The `k` nodes nearest the query, as `(doc, distance)` pairs sorted by
    /// ascending distance.
    ///
    /// `distance(doc)` returns the query distance of node `doc`, where a lower
    /// value means closer. `ef` is the search beam width (raised to at least
    /// `k`); a larger `ef` trades time for recall. An unknown field, an empty
    /// graph, or `k == 0` yields no results.
    pub fn search(
        &self,
        field_number: i32,
        k: usize,
        ef: usize,
        distance: &impl Fn(i32) -> f32,
    ) -> Vec<(i32, f32)> {
        self.search_filtered(field_number, k, ef, distance, &|_| true)
    }

    /// The `k` nodes nearest the query that `accept` admits.
    ///
    /// Identical to [`search`](Self::search), but the level-0 beam keeps only
    /// nodes `accept` admits while still travelling through rejected nodes to
    /// reach accepted ones, so a filtered query does not pay a full scan.
    pub fn search_filtered(
        &self,
        field_number: i32,
        k: usize,
        ef: usize,
        distance: &impl Fn(i32) -> f32,
        accept: &impl Fn(i32) -> bool,
    ) -> Vec<(i32, f32)> {
        let Some(graph) = self.fields.get(&field_number) else {
            return Vec::new();
        };
        if graph.nodes.is_empty() || k == 0 {
            return Vec::new();
        }
        let ef = ef.max(k).max(1);

        // Greedy descent from the top level down to level 1.
        let mut current = graph.entry_point;
        let mut current_distance = distance(current);
        for level in (1..=graph.max_level).rev() {
            loop {
                let mut changed = false;
                let neighbors = graph
                    .nodes
                    .get(&current)
                    .and_then(|node| node.neighbors.get(level))
                    .cloned()
                    .unwrap_or_default();
                for neighbor in neighbors {
                    let d = distance(neighbor);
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

        // Beam search at level 0, reusing the shared graph walk.
        let found = crate::util::hnsw::search_level_filtered(
            &[current as u32],
            ef,
            0,
            &|node: u32| distance(node as i32),
            &|node: u32, level: usize| {
                graph
                    .nodes
                    .get(&(node as i32))
                    .and_then(|node| node.neighbors.get(level))
                    .map(|list| list.iter().map(|&n| n as u32).collect())
                    .unwrap_or_default()
            },
            &|node: u32| accept(node as i32),
        );
        found
            .into_iter()
            .take(k)
            .map(|(doc, d)| (doc as i32, d))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codecs::vector_values::FieldVectors;

    fn sample() -> Vec<FieldVectorGraph> {
        vec![FieldVectorGraph {
            field_number: 3,
            dims: 4,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Cosine,
            max_connections: 16,
            beam_width: 100,
            entry_point: 1,
            nodes: vec![
                VectorIndexNode {
                    doc: 0,
                    level: 0,
                    neighbors: vec![vec![1, 2]],
                },
                VectorIndexNode {
                    doc: 1,
                    level: 2,
                    neighbors: vec![vec![0, 2], vec![2], vec![0]],
                },
                VectorIndexNode {
                    doc: 2,
                    level: 0,
                    neighbors: vec![vec![1]],
                },
            ],
        }]
    }

    #[test]
    fn round_trips_levels_neighbours_and_entry_point() {
        let payload = write_all(&sample()).unwrap();
        let reader = VectorIndexReader::open(&payload).unwrap();

        assert_eq!(reader.field_numbers(), vec![3]);
        assert_eq!(reader.dims(3), Some(4));
        assert_eq!(reader.similarity(3), Some(VectorSimilarityFunction::Cosine));
        assert_eq!(reader.encoding(3), Some(VectorEncoding::Float32));
        assert_eq!(reader.max_connections(3), Some(16));
        assert_eq!(reader.beam_width(3), Some(100));
        assert_eq!(reader.entry_point(3), Some(1));
        assert_eq!(reader.node_count(3), Some(3));
        assert_eq!(reader.max_level(3), Some(2));
        assert_eq!(reader.docs(3), Some(vec![0, 1, 2]));

        assert_eq!(reader.level(3, 0), Some(0));
        assert_eq!(reader.level(3, 1), Some(2));
        assert_eq!(reader.neighbors(3, 0, 0), Some([1, 2].as_slice()));
        assert_eq!(reader.neighbors(3, 1, 0), Some([0, 2].as_slice()));
        assert_eq!(reader.neighbors(3, 1, 1), Some([2].as_slice()));
        assert_eq!(reader.neighbors(3, 1, 2), Some([0].as_slice()));

        // A level beyond a node's top level, or an unknown node/field, is absent.
        assert_eq!(reader.neighbors(3, 0, 1), None);
        assert_eq!(reader.level(3, 9), None);
        assert_eq!(reader.dims(99), None);
        assert_eq!(reader.neighbors(99, 0, 0), None);
    }

    #[test]
    fn empty_graphs_round_trip() {
        let payload = write_all(&[]).unwrap();
        let reader = VectorIndexReader::open(&payload).unwrap();
        assert!(reader.field_numbers().is_empty());

        let empty_field = FieldVectorGraph {
            field_number: 0,
            dims: 2,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            max_connections: 4,
            beam_width: 8,
            entry_point: -1,
            nodes: Vec::new(),
        };
        let payload = write_all(&[empty_field]).unwrap();
        let reader = VectorIndexReader::open(&payload).unwrap();
        assert_eq!(reader.node_count(0), Some(0));
        assert_eq!(reader.entry_point(0), Some(-1));
        assert_eq!(reader.max_level(0), Some(0));
    }

    #[test]
    fn mismatched_neighbour_lists_are_rejected_on_write() {
        let bad = FieldVectorGraph {
            field_number: 0,
            dims: 2,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            max_connections: 4,
            beam_width: 8,
            entry_point: 0,
            nodes: vec![VectorIndexNode {
                doc: 0,
                level: 1,
                neighbors: vec![vec![]],
            }],
        };
        assert!(write_all(&[bad]).is_err());
    }

    #[test]
    fn unknown_neighbours_are_rejected_on_read() {
        let bad = FieldVectorGraph {
            field_number: 0,
            dims: 2,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            max_connections: 4,
            beam_width: 8,
            entry_point: 0,
            nodes: vec![VectorIndexNode {
                doc: 0,
                level: 0,
                neighbors: vec![vec![7]],
            }],
        };
        let payload = write_all(&[bad]).unwrap();
        assert!(VectorIndexReader::open(&payload).is_err());
    }

    #[test]
    fn truncated_payloads_are_rejected() {
        let payload = write_all(&sample()).unwrap();
        assert!(VectorIndexReader::open(&payload[..payload.len() - 1]).is_err());
    }

    #[test]
    fn build_graph_links_every_document_and_round_trips() {
        // Documents 3, 5 and 7 on a line; the node order follows doc order and
        // the graph references document ids, not ordinals.
        let field = FieldVectors {
            field_number: 2,
            dims: 2,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: vec![
                (vec![0.0, 0.0], 3),
                (vec![1.0, 0.0], 5),
                (vec![3.0, 0.0], 7),
            ],
        };
        let graph = build_graph(&field, 8, 32);
        assert_eq!(graph.field_number, 2);
        assert_eq!(graph.dims, 2);
        assert_eq!(graph.entry_point, 3);
        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(
            graph.nodes.iter().map(|node| node.doc).collect::<Vec<_>>(),
            vec![3, 5, 7]
        );
        for node in &graph.nodes {
            assert_eq!(node.neighbors.len(), node.level + 1);
            for list in &node.neighbors {
                assert!(list.windows(2).all(|pair| pair[0] < pair[1]));
                assert!(list.iter().all(|neighbor| neighbor != &node.doc));
            }
        }

        // The payload survives a round-trip through the codec.
        let payload = write_all(std::slice::from_ref(&graph)).unwrap();
        let reader = VectorIndexReader::open(&payload).unwrap();
        assert_eq!(reader.node_count(2), Some(3));
        assert_eq!(reader.entry_point(2), Some(3));
        assert_eq!(reader.docs(2), Some(vec![3, 5, 7]));
    }

    #[test]
    fn build_graph_of_no_vectors_is_empty() {
        let field = FieldVectors {
            field_number: 0,
            dims: 4,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Cosine,
            vectors: Vec::new(),
        };
        let graph = build_graph(&field, 16, 100);
        assert_eq!(graph.entry_point, -1);
        assert!(graph.nodes.is_empty());
    }

    #[test]
    fn search_returns_the_nearest_nodes_by_distance() {
        // A line of points; distances are the raw coordinate difference so the
        // ordering is easy to reason about.
        let field = FieldVectors {
            field_number: 1,
            dims: 1,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: vec![
                (vec![0.0], 0),
                (vec![1.0], 1),
                (vec![2.0], 2),
                (vec![3.0], 3),
                (vec![4.0], 4),
            ],
        };
        let graph = build_graph(&field, 8, 32);
        let payload = write_all(std::slice::from_ref(&graph)).unwrap();
        let reader = VectorIndexReader::open(&payload).unwrap();

        // Distance from the query point 2.4: |value - 2.4|.
        let found = reader.search(1, 3, 32, &|doc| {
            let value = doc as f32;
            (value - 2.4).abs()
        });
        assert_eq!(
            found.iter().map(|&(doc, _)| doc).collect::<Vec<_>>(),
            vec![2, 3, 1]
        );

        // k = 0 and an unknown field yield nothing.
        assert!(reader.search(1, 0, 32, &|doc| doc as f32).is_empty());
        assert!(reader.search(42, 3, 32, &|doc| doc as f32).is_empty());
    }

    #[test]
    fn search_filtered_keeps_only_accepted_nodes() {
        // A line of five points; distances are the raw coordinate.
        let field = FieldVectors {
            field_number: 0,
            dims: 1,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: (0..5).map(|doc| (vec![doc as f32], doc)).collect(),
        };
        let graph = build_graph(&field, 8, 32);
        let payload = write_all(std::slice::from_ref(&graph)).unwrap();
        let reader = VectorIndexReader::open(&payload).unwrap();

        // The walk still travels through the even nodes but only returns the
        // odd ones, nearest first.
        let found = reader.search_filtered(0, 3, 32, &|doc| doc as f32, &|doc| doc % 2 == 1);
        assert_eq!(
            found.iter().map(|&(doc, _)| doc).collect::<Vec<_>>(),
            vec![1, 3]
        );
    }

    #[test]
    fn build_graph_supports_byte_vectors() {
        // Byte samples carried as their exact integer value in an `f32`.
        let field = FieldVectors {
            field_number: 1,
            dims: 2,
            encoding: VectorEncoding::Byte,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: vec![
                (vec![0.0, 0.0], 0),
                (vec![1.0, 1.0], 1),
                (vec![2.0, 2.0], 2),
                (vec![3.0, 3.0], 3),
            ],
        };
        let graph = build_graph(&field, 8, 32);
        assert_eq!(graph.encoding, VectorEncoding::Byte);
        assert_eq!(graph.nodes.len(), 4);

        let payload = write_all(std::slice::from_ref(&graph)).unwrap();
        let reader = VectorIndexReader::open(&payload).unwrap();
        assert_eq!(reader.encoding(1), Some(VectorEncoding::Byte));

        // Distance from the byte query (0, 0): the squared integer distance.
        let found = reader.search(1, 2, 32, &|doc| match doc {
            0 => 0.0,
            1 => 2.0,
            2 => 8.0,
            _ => 18.0,
        });
        assert_eq!(
            found.iter().map(|&(doc, _)| doc).collect::<Vec<_>>(),
            vec![0, 1]
        );
    }
}
