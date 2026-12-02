//! The Lucene 10.3 block-tree terms dictionary, `Lucene103BlockTreeTermsWriter`.
//!
//! This is the terms dictionary that pairs with the Lucene104 postings format.
//! It assigns terms to variable-length blocks according to shared prefixes, and
//! stores the blocks in a `.tim` **data** file, a prefix trie in a `.tip`
//! **index** file, and per-field metadata in a `.tmd` **meta** file.
//!
//! Terms arrive sorted; runs sharing a prefix of at least
//! [`MIN_ITEMS_IN_BLOCK`] entries are packed into their own block once a
//! different prefix starts (a "floor" split happens when a run exceeds
//! [`MAX_ITEMS_IN_BLOCK`]). Each block records the suffix bytes, their lengths,
//! the term statistics and the postings term state supplied by the caller. The
//! trie maps block prefixes to their `.tim` file pointers so a reader can seek
//! straight to a block.
//!
//! A block whose suffix bytes are large enough to be worth compressing is
//! written with LZ4 or `LowercaseAsciiCompression` (or left uncompressed when
//! neither helps), exactly as Lucene chooses.

use crate::error::{Error, Result};
use crate::index::IndexOptions;
use crate::store::ByteArrayDataInput;
use crate::store::ByteArrayDataOutput;
use crate::store::data_output::DataOutput;
use crate::util::lowercase_ascii_compression;
use crate::util::lz4::{self, HighCompressionHashTable};
use std::collections::BTreeMap;

/// Minimum number of entries in a block (`DEFAULT_MIN_BLOCK_SIZE`).
pub const MIN_ITEMS_IN_BLOCK: usize = 25;
/// Maximum number of entries in a block before it is split (`DEFAULT_MAX_BLOCK_SIZE`).
pub const MAX_ITEMS_IN_BLOCK: usize = 48;

/// Codec name written into a `.tim` header (`TERMS_CODEC_NAME`).
pub const TIM_CODEC: &str = "BlockTreeTermsDict";
/// Codec name written into a `.tip` header (`TERMS_INDEX_CODEC_NAME`).
pub const TIP_CODEC: &str = "BlockTreeTermsIndex";
/// Codec name written into a `.tmd` header (`TERMS_META_CODEC_NAME`).
pub const TMD_CODEC: &str = "BlockTreeTermsMeta";
/// On-disk version of the block-tree layout (`VERSION_CURRENT`).
pub const TERMS_VERSION: i32 = 0;

/// The postings term state the block tree stores in each term's metadata.
///
/// These are absolute file pointers (they count the postings file headers),
/// matching `Lucene104PostingsWriter.IntBlockTermState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TermState {
    /// Absolute pointer to the term's docs enumeration in `.doc`.
    pub doc_start_fp: u64,
    /// Absolute pointer to the term's positions enumeration in `.pos`.
    pub pos_start_fp: u64,
    /// Absolute pointer to the term's payloads enumeration in `.pay`.
    pub pay_start_fp: u64,
    /// Number of documents containing the term.
    pub doc_freq: i32,
    /// Total number of occurrences of the term.
    pub total_term_freq: i64,
    /// The document of a single-document term, or `-1`.
    pub singleton_doc_id: i32,
    /// Offset of the last positions block in `.pos`, or `-1`.
    pub last_pos_block_offset: i64,
}

/// One term and its postings state, in sorted term order.
#[derive(Clone, Debug)]
pub struct Term {
    /// The term bytes.
    pub bytes: Vec<u8>,
    /// The postings state for the term.
    pub state: TermState,
}

/// One field's terms, ready to be written.
#[derive(Clone, Debug)]
pub struct FieldTerms {
    /// The Lucene field number.
    pub field_number: i32,
    /// The field's index options, which select freqs/positions.
    pub index_options: IndexOptions,
    /// Whether the field stores per-position payloads.
    pub has_payloads: bool,
    /// The terms in ascending byte order.
    pub terms: Vec<Term>,
    /// Number of documents that have this field.
    pub doc_count: i32,
    /// The smallest term.
    pub min_term: Vec<u8>,
    /// The largest term.
    pub max_term: Vec<u8>,
}

/// The terms dictionary bodies a write produces, framing excluded.
#[derive(Clone, Debug, Default)]
pub struct TermsFiles {
    /// The `.tim` body (after the index header).
    pub tim: Vec<u8>,
    /// The `.tip` body (after the index header).
    pub tip: Vec<u8>,
    /// The `.tmd` body after the postings terms header: the field count, the
    /// per-field metadata and the two trailing file lengths.
    pub tmd: Vec<u8>,
    /// Per-field summary metadata, in write order.
    pub fields: Vec<FieldMetadata>,
}

/// One field's summary metadata, as stored in `.tmd`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldMetadata {
    /// The Lucene field number.
    pub field_number: i32,
    /// Number of terms.
    pub num_terms: i64,
    /// Sum of term frequencies (`-1` when frequencies are omitted).
    pub sum_total_term_freq: i64,
    /// Sum of document frequencies.
    pub sum_doc_freq: i64,
    /// Number of documents that have the field.
    pub doc_count: i32,
    /// The smallest term.
    pub min_term: Vec<u8>,
    /// The largest term.
    pub max_term: Vec<u8>,
    /// Absolute `.tip` offset where this field's trie starts.
    pub index_start: u64,
    /// The trie's root offset, relative to `index_start`.
    pub root_fp: u64,
    /// Absolute `.tip` offset just past this field's trie.
    pub index_end: u64,
    /// The `.tim` body offset of the root block.
    pub root_block_fp: u64,
}

/// A decodable vlong needs at most this many low bytes.
fn bytes_required_vlong(v: u64) -> usize {
    8 - ((v | 1).leading_zeros() >> 3) as usize
}

/// Writes the low `n` bytes of `v`, little-endian.
fn write_long_n_bytes(out: &mut Vec<u8>, v: u64, n: usize) {
    let mut v = v;
    for _ in 0..n {
        out.push(v as u8);
        v >>= 8;
    }
}

/// The output of a trie node: the `.tim` block it points at.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TrieOutput {
    fp: u64,
    has_terms: bool,
    floor_data: Option<Vec<u8>>,
}

/// Encodes a non-leaf node's output pointer.
fn encode_fp(output: &TrieOutput) -> u64 {
    (u64::from(output.floor_data.is_some())) | (u64::from(output.has_terms) << 1) | (output.fp << 2)
}

/// How a multi-child trie node stores its child labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChildSaveStrategy {
    Bits = 2,
    Array = 1,
    ReverseArray = 0,
}

impl ChildSaveStrategy {
    /// Number of bytes needed to store the labels.
    fn need_bytes(self, min_label: i32, max_label: i32, label_cnt: usize) -> usize {
        match self {
            ChildSaveStrategy::Bits => ((max_label - min_label + 1 + 7) >> 3) as usize,
            ChildSaveStrategy::Array => label_cnt - 1,
            ChildSaveStrategy::ReverseArray => (max_label - min_label + 1) as usize - label_cnt + 1,
        }
    }

    /// Chooses the cheapest strategy, preferring bits on ties.
    fn choose(min_label: i32, max_label: i32, label_cnt: usize) -> Self {
        let mut best = ChildSaveStrategy::Bits;
        let mut best_cost = usize::MAX;
        for strategy in [
            ChildSaveStrategy::Bits,
            ChildSaveStrategy::Array,
            ChildSaveStrategy::ReverseArray,
        ] {
            let cost = strategy.need_bytes(min_label, max_label, label_cnt);
            if cost < best_cost {
                best = strategy;
                best_cost = cost;
            }
        }
        best
    }

    /// Writes the child labels.
    fn save(self, labels: &[i32], out: &mut Vec<u8>) {
        match self {
            ChildSaveStrategy::Bits => {
                let mut presence_bits = 1u8;
                let mut presence_index = 0i32;
                let mut previous = labels[0];
                for &label in &labels[1..] {
                    presence_index += label - previous;
                    while presence_index >= 8 {
                        out.push(presence_bits);
                        presence_bits = 0;
                        presence_index -= 8;
                    }
                    presence_bits |= 1 << presence_index;
                    previous = label;
                }
                out.push(presence_bits);
            }
            ChildSaveStrategy::Array => {
                for &label in &labels[1..] {
                    out.push(label as u8);
                }
            }
            ChildSaveStrategy::ReverseArray => {
                out.push(*labels.last().unwrap() as u8);
                let mut last = labels[0];
                for &label in &labels[1..] {
                    while last + 1 < label {
                        last += 1;
                        out.push(last as u8);
                    }
                    last = label;
                }
            }
        }
    }
}

/// A prefix trie over the block prefixes, saved to `.tip`.
///
/// Matches `org.apache.lucene.codecs.lucene103.blocktree.TrieBuilder`.
#[derive(Clone, Debug, Default)]
struct TrieBuilder {
    empty_output: Option<TrieOutput>,
    min_key: Vec<u8>,
    min_output: Option<TrieOutput>,
    /// Prefix-coded entries after `min_key`.
    buffer: Vec<u8>,
    last_key: Vec<u8>,
    max_key_depth: usize,
}

impl TrieBuilder {
    /// Creates a trie containing only output for `key`.
    fn new(key: &[u8], output: TrieOutput) -> Self {
        let mut builder = TrieBuilder {
            max_key_depth: key.len(),
            ..Default::default()
        };
        if key.is_empty() {
            builder.empty_output = Some(output);
        } else {
            builder.min_key = key.to_vec();
            builder.min_output = Some(output);
            builder.last_key = key.to_vec();
        }
        builder
    }

    /// Appends every entry of `other`, whose keys must sort after this trie's.
    fn append(&mut self, other: &TrieBuilder) {
        if other.empty_output.is_some() && self.empty_output.is_none() {
            self.empty_output = other.empty_output.clone();
        }
        if let Some(min_output) = &other.min_output {
            let mismatch = common_prefix(&self.last_key, &other.min_key);
            let suffix_len = other.min_key.len() - mismatch;
            self.buffer.extend_from_slice(&encode_vint(mismatch as u32));
            self.buffer
                .extend_from_slice(&encode_vint(suffix_len as u32));
            self.buffer.extend_from_slice(&other.min_key[mismatch..]);
            self.buffer.extend_from_slice(&encode_vlong(min_output.fp));
            self.buffer.push(u8::from(min_output.has_terms));
            match &min_output.floor_data {
                Some(floor) => {
                    self.buffer
                        .extend_from_slice(&encode_vint(floor.len() as u32));
                    self.buffer.extend_from_slice(floor);
                }
                None => self.buffer.extend_from_slice(&encode_vint(0)),
            }
            self.buffer.extend_from_slice(&other.buffer);
        }
        self.last_key = other.last_key.clone();
        self.max_key_depth = self.max_key_depth.max(other.max_key_depth);
    }

    /// Materializes every non-empty-key entry.
    fn entries(&self) -> Vec<(Vec<u8>, TrieOutput)> {
        let mut out = Vec::new();
        if let Some(output) = &self.min_output {
            out.push((self.min_key.clone(), output.clone()));
        }
        let mut key = self.min_key.clone();
        let mut pos = 0usize;
        while pos < self.buffer.len() {
            let prefix_len = read_vint(&self.buffer, &mut pos);
            let suffix_len = read_vint(&self.buffer, &mut pos);
            key.truncate(prefix_len as usize);
            key.extend_from_slice(&self.buffer[pos..pos + suffix_len as usize]);
            pos += suffix_len as usize;
            let fp = read_vlong(&self.buffer, &mut pos);
            let has_terms = self.buffer[pos] == 1;
            pos += 1;
            let floor_len = read_vint(&self.buffer, &mut pos);
            let floor_data = if floor_len > 0 {
                let data = self.buffer[pos..pos + floor_len as usize].to_vec();
                pos += floor_len as usize;
                Some(data)
            } else {
                None
            };
            out.push((
                key.clone(),
                TrieOutput {
                    fp,
                    has_terms,
                    floor_data,
                },
            ));
        }
        out
    }

    /// Serializes the trie, appending it and an 8-byte over-read guard to
    /// `index`; returns the root node's offset relative to `start_fp`.
    fn save(&self, index: &mut Vec<u8>, start_fp: u64) -> u64 {
        let root_fp = self.save_nodes(index, start_fp);
        index.extend_from_slice(&[0u8; 8]);
        root_fp
    }

    /// Serializes the trie nodes, returning the root's relative offset.
    fn save_nodes(&self, index: &mut Vec<u8>, start_fp: u64) -> u64 {
        let mut frontier: Vec<FrontierNode> = (0..=self.max_key_depth)
            .map(|_| FrontierNode::default())
            .collect();
        frontier[0].output = self.empty_output.clone();

        let entries = self.entries();
        let mut prev_key: Vec<u8> = Vec::new();
        for (key, output) in entries {
            let prev_key_len = prev_key.len();
            let prefix_len = common_prefix(&prev_key, &key);
            freeze_from(
                &prev_key,
                prev_key_len,
                prefix_len,
                &mut frontier,
                start_fp,
                index,
            );
            frontier[key.len()].output = Some(output);
            prev_key = key;
        }
        freeze_from(&prev_key, prev_key.len(), 0, &mut frontier, start_fp, index);
        freeze_node(&mut frontier[0], start_fp, index)
    }
}

/// One depth level of the trie reconstruction frontier.
#[derive(Clone, Debug, Default)]
struct FrontierNode {
    output: Option<TrieOutput>,
    child_labels: Vec<i32>,
    child_fps: Vec<u64>,
}

impl FrontierNode {
    fn add_child(&mut self, label: i32, fp: u64) {
        self.child_labels.push(label);
        self.child_fps.push(fp);
    }

    fn reset(&mut self) {
        self.output = None;
        self.child_labels.clear();
        self.child_fps.clear();
    }
}

/// Freezes nodes from `key_len` down to `to_depth + 1`, registering each as a
/// child of its parent.
fn freeze_from(
    key: &[u8],
    key_len: usize,
    to_depth: usize,
    frontier: &mut [FrontierNode],
    start_fp: u64,
    index: &mut Vec<u8>,
) {
    let mut d = key_len;
    while d > to_depth {
        let fp = freeze_node(&mut frontier[d], start_fp, index);
        frontier[d - 1].add_child(i32::from(key[d - 1]), fp);
        frontier[d].reset();
        d -= 1;
    }
}

/// Serializes a single node, returning its offset relative to `start_fp`.
fn freeze_node(node: &mut FrontierNode, start_fp: u64, index: &mut Vec<u8>) -> u64 {
    let children_num = node.child_labels.len();

    if children_num == 0 {
        let bottom_fp = index.len() as u64 - start_fp;
        let output = node.output.as_ref().expect("leaf nodes have output");
        let output_fp_bytes = bytes_required_vlong(output.fp);
        let header = ((output_fp_bytes as u32 - 1) << 2)
            | (u32::from(output.has_terms) << 5)
            | (u32::from(output.floor_data.is_some()) << 6);
        index.push(header as u8);
        write_long_n_bytes(index, output.fp, output_fp_bytes);
        if let Some(floor) = &output.floor_data {
            index.extend_from_slice(floor);
        }
        return bottom_fp;
    }

    if children_num == 1 {
        let bottom_fp = index.len() as u64 - start_fp;
        let child_delta = bottom_fp - node.child_fps[0];
        let child_fp_bytes = bytes_required_vlong(child_delta);
        let encoded_output_fp_bytes = match &node.output {
            Some(output) => bytes_required_vlong(output.fp << 2),
            None => 0,
        };
        let sign = if node.output.is_some() { 1u32 } else { 2u32 };
        let header = sign
            | ((child_fp_bytes as u32 - 1) << 2)
            | ((encoded_output_fp_bytes as u32).wrapping_sub(1) << 5);
        index.push(header as u8);
        index.push(node.child_labels[0] as u8);
        write_long_n_bytes(index, child_delta, child_fp_bytes);
        if let Some(output) = &node.output {
            let encoded_fp = encode_fp(output);
            write_long_n_bytes(index, encoded_fp, encoded_output_fp_bytes);
            if let Some(floor) = &output.floor_data {
                index.extend_from_slice(floor);
            }
        }
        return bottom_fp;
    }

    let bottom_fp = index.len() as u64 - start_fp;
    let min_label = node.child_labels[0];
    let max_label = node.child_labels[children_num - 1];
    let strategy = ChildSaveStrategy::choose(min_label, max_label, children_num);
    let strategy_bytes = strategy.need_bytes(min_label, max_label, children_num);
    let max_child_delta = bottom_fp - node.child_fps[0];
    let children_fp_bytes = bytes_required_vlong(max_child_delta);
    let encoded_output_fp_bytes = match &node.output {
        Some(output) => bytes_required_vlong(output.fp << 2),
        None => 1,
    };
    let header = 3u64
        | ((children_fp_bytes as u64 - 1) << 2)
        | (u64::from(node.output.is_some()) << 5)
        | ((encoded_output_fp_bytes as u64 - 1) << 6)
        | ((strategy as u64) << 9)
        | ((strategy_bytes as u64 - 1) << 11)
        | ((min_label as u64) << 16);
    write_long_n_bytes(index, header, 3);

    if let Some(output) = &node.output {
        let encoded_fp = encode_fp(output);
        write_long_n_bytes(index, encoded_fp, encoded_output_fp_bytes);
        if output.floor_data.is_some() {
            index.push((children_num - 1) as u8);
        }
    }
    let mut strategy_out = Vec::new();
    strategy.save(&node.child_labels, &mut strategy_out);
    debug_assert_eq!(strategy_out.len(), strategy_bytes);
    index.extend_from_slice(&strategy_out);
    for &child_fp in &node.child_fps {
        write_long_n_bytes(index, bottom_fp - child_fp, children_fp_bytes);
    }
    if let Some(output) = &node.output
        && let Some(floor) = &output.floor_data
    {
        index.extend_from_slice(floor);
    }
    bottom_fp
}

/// The number of leading bytes two keys share.
fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// Encodes a non-negative vint (Lucene's `writeVInt`).
fn encode_vint(mut value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    while value & !0x7F != 0 {
        out.push((value as u8 & 0x7F) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

/// Encodes a non-negative vlong (Lucene's `writeVLong`).
fn encode_vlong(mut value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while value & !0x7F != 0 {
        out.push((value as u8 & 0x7F) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

/// Reads a vint from `data`, advancing `pos`.
fn read_vint(data: &[u8], pos: &mut usize) -> u32 {
    let mut value = 0u32;
    let mut shift = 0;
    loop {
        let byte = data[*pos];
        *pos += 1;
        value |= u32::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

/// Reads a vlong from `data`, advancing `pos`.
fn read_vlong(data: &[u8], pos: &mut usize) -> u64 {
    let mut value = 0u64;
    let mut shift = 0;
    loop {
        let byte = data[*pos];
        *pos += 1;
        value |= u64::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

/// A pending term or a pending block on the terms writer's stack.
#[allow(clippy::large_enum_variant)]
enum PendingEntry {
    Term(usize),
    Block(PendingBlock),
}

/// A completed block whose terms have already been written to `.tim`.
struct PendingBlock {
    prefix: Vec<u8>,
    fp: u64,
    has_terms: bool,
    is_floor: bool,
    floor_lead_byte: i32,
    sub_indices: Option<Vec<TrieBuilder>>,
    index: Option<TrieBuilder>,
}

/// Writes the terms dictionary bodies for a sequence of fields.
///
/// `header_lengths` are the `.tim`, `.tip` and `.tmd` index-header lengths, so
/// block and trie pointers can be recorded as absolute file offsets.
pub fn write_terms(fields: &[FieldTerms], header_lengths: [u64; 3]) -> Result<TermsFiles> {
    let mut writer = TermsDictWriter {
        tim: ByteArrayDataOutput::new(),
        tip: Vec::new(),
        fields_meta: Vec::new(),
        fields: Vec::new(),
        num_fields: 0,
        tim_header_length: header_lengths[0],
        tip_header_length: header_lengths[1],
    };
    for field in fields {
        writer.write_field(field)?;
    }
    let mut tmd = ByteArrayDataOutput::new();
    tmd.write_vint(writer.num_fields)?;
    tmd.write_bytes(&writer.fields_meta)?;
    let index_len = header_lengths[1] + writer.tip.len() as u64 + 16;
    let tim_len = header_lengths[0] + writer.tim.len() as u64 + 16;
    tmd.write_long(index_len as i64)?;
    tmd.write_long(tim_len as i64)?;
    Ok(TermsFiles {
        tim: writer.tim.into_bytes(),
        tip: writer.tip,
        tmd: tmd.into_bytes(),
        fields: writer.fields,
    })
}

/// The mutable state shared across fields.
struct TermsDictWriter {
    tim: ByteArrayDataOutput,
    tip: Vec<u8>,
    fields_meta: Vec<u8>,
    fields: Vec<FieldMetadata>,
    num_fields: i32,
    tim_header_length: u64,
    tip_header_length: u64,
}

impl TermsDictWriter {
    /// Writes one field's blocks, trie and metadata.
    fn write_field(&mut self, field: &FieldTerms) -> Result<()> {
        if field.terms.is_empty() {
            return Ok(());
        }
        let mut field_writer = TermsWriter::new(field, self.tim_header_length, &mut self.tim);
        for (index, _) in field.terms.iter().enumerate() {
            field_writer.push_term(&field.terms[index].bytes)?;
            field_writer.pending.push(PendingEntry::Term(index));
        }
        field_writer.finish()?;

        // The root is the last pending entry and owns the trie.
        let root = match field_writer.into_root() {
            Some(PendingEntry::Block(block)) => block,
            _ => return Err(Error::Other("block tree: missing root block".to_string())),
        };
        let index = root.index.expect("root block has an index");
        let root_block_fp = root.fp - self.tim_header_length;

        let mut field_meta = ByteArrayDataOutput::new();
        field_meta.write_vint(field.field_number)?;
        field_meta.write_vlong(field.terms.len() as i64)?;
        let has_freqs = field.index_options != IndexOptions::Docs;
        let sum_total_term_freq: i64 = field
            .terms
            .iter()
            .map(|term| term.state.total_term_freq)
            .sum();
        let sum_doc_freq: i64 = field
            .terms
            .iter()
            .map(|term| term.state.doc_freq as i64)
            .sum();
        if has_freqs {
            field_meta.write_vlong(sum_total_term_freq)?;
        }
        field_meta.write_vlong(sum_doc_freq)?;
        field_meta.write_vint(field.doc_count)?;
        write_bytes_ref(&mut field_meta, &field.min_term)?;
        write_bytes_ref(&mut field_meta, &field.max_term)?;

        let trie_start = self.tip.len() as u64;
        let index_start = self.tip_header_length + trie_start;
        let root_fp = index.save(&mut self.tip, trie_start);
        let index_end = self.tip_header_length + self.tip.len() as u64;
        field_meta.write_vlong(index_start as i64)?;
        field_meta.write_vlong(root_fp as i64)?;
        field_meta.write_vlong(index_end as i64)?;

        self.fields_meta.extend_from_slice(&field_meta.into_bytes());
        self.fields.push(FieldMetadata {
            field_number: field.field_number,
            num_terms: field.terms.len() as i64,
            sum_total_term_freq: if has_freqs {
                sum_total_term_freq
            } else {
                sum_doc_freq
            },
            sum_doc_freq,
            doc_count: field.doc_count,
            min_term: field.min_term.clone(),
            max_term: field.max_term.clone(),
            index_start,
            root_fp,
            index_end,
            root_block_fp,
        });
        self.num_fields += 1;
        Ok(())
    }
}

/// Writes a length-prefixed byte string (`writeBytesRef`).
fn write_bytes_ref(out: &mut ByteArrayDataOutput, bytes: &[u8]) -> Result<()> {
    out.write_vint(bytes.len() as i32)?;
    out.write_bytes(bytes)
}

/// Encodes a signed value into an unsigned one (`BitUtil.zigZagEncode`).
fn zig_zag_encode(value: i64) -> u64 {
    ((value >> 63) ^ (value << 1)) as u64
}

/// Run-length encodes term statistics (`StatsWriter`).
struct StatsWriter {
    out: ByteArrayDataOutput,
    has_freqs: bool,
    singleton_count: i32,
}

impl StatsWriter {
    fn new(has_freqs: bool) -> Self {
        StatsWriter {
            out: ByteArrayDataOutput::new(),
            has_freqs,
            singleton_count: 0,
        }
    }

    fn add(&mut self, df: i32, ttf: i64) -> Result<()> {
        if df == 1 && (!self.has_freqs || ttf == 1) {
            self.singleton_count += 1;
        } else {
            self.finish()?;
            self.out.write_vint(df << 1)?;
            if self.has_freqs {
                self.out.write_vlong(ttf - df as i64)?;
            }
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<()> {
        if self.singleton_count > 0 {
            self.out.write_vint(((self.singleton_count - 1) << 1) | 1)?;
            self.singleton_count = 0;
        }
        Ok(())
    }
}

/// Writes one term's postings state (`Lucene104PostingsWriter.encodeTerm`).
fn encode_term(
    out: &mut ByteArrayDataOutput,
    state: &TermState,
    last: &mut TermState,
    absolute: bool,
    write_positions: bool,
    write_payloads: bool,
) -> Result<()> {
    if absolute {
        *last = TermState {
            doc_start_fp: 0,
            pos_start_fp: 0,
            pay_start_fp: 0,
            doc_freq: 0,
            total_term_freq: 0,
            singleton_doc_id: -1,
            last_pos_block_offset: -1,
        };
    }
    if last.singleton_doc_id != -1
        && state.singleton_doc_id != -1
        && state.doc_start_fp == last.doc_start_fp
    {
        let delta = i64::from(state.singleton_doc_id) - i64::from(last.singleton_doc_id);
        out.write_vlong(((zig_zag_encode(delta) << 1) | 1) as i64)?;
    } else {
        out.write_vlong(((state.doc_start_fp - last.doc_start_fp) << 1) as i64)?;
        if state.singleton_doc_id != -1 {
            out.write_vint(state.singleton_doc_id)?;
        }
    }
    if write_positions {
        out.write_vlong((state.pos_start_fp - last.pos_start_fp) as i64)?;
        if write_payloads {
            out.write_vlong((state.pay_start_fp - last.pay_start_fp) as i64)?;
        }
    }
    if write_positions && state.last_pos_block_offset != -1 {
        out.write_vlong(state.last_pos_block_offset)?;
    }
    *last = *state;
    Ok(())
}

/// Per-field block assembly, matching `Lucene103BlockTreeTermsWriter.TermsWriter`.
struct TermsWriter<'a> {
    field: &'a FieldTerms,
    tim: &'a mut ByteArrayDataOutput,
    pending: Vec<PendingEntry>,
    prefix_starts: Vec<i32>,
    last_term: Vec<u8>,
    new_blocks: Vec<PendingBlock>,
    last_state: TermState,
    tim_header_length: u64,
    write_freqs: bool,
    write_positions: bool,
    write_payloads: bool,
    /// The LZ4 hash table shared by every compressed block of this field
    /// (`Lucene103BlockTreeTermsWriter.TermsWriter.compressionHashTable`).
    compression_hash_table: Option<HighCompressionHashTable>,
}

impl<'a> TermsWriter<'a> {
    fn new(
        field: &'a FieldTerms,
        tim_header_length: u64,
        tim: &'a mut ByteArrayDataOutput,
    ) -> Self {
        let write_freqs = field.index_options != IndexOptions::Docs;
        let write_positions = field
            .index_options
            .subsumes(IndexOptions::DocsAndFreqsAndPositions);
        TermsWriter {
            field,
            tim,
            pending: Vec::new(),
            prefix_starts: Vec::new(),
            last_term: Vec::new(),
            new_blocks: Vec::new(),
            last_state: TermState::default(),
            tim_header_length,
            write_freqs,
            write_positions,
            write_payloads: field.has_payloads,
            compression_hash_table: None,
        }
    }

    /// Pushes a new term, closing any prefix runs that are now complete.
    fn push_term(&mut self, text: &[u8]) -> Result<()> {
        let prefix_length = common_prefix(&self.last_term, text);
        let mut i = self.last_term.len() as isize - 1;
        while i >= prefix_length as isize {
            let prefix_top_size = self.pending.len() as i32 - self.prefix_starts[i as usize];
            if prefix_top_size >= MIN_ITEMS_IN_BLOCK as i32 {
                self.write_blocks(i as usize + 1, prefix_top_size as usize)?;
                self.prefix_starts[i as usize] -= prefix_top_size - 1;
            }
            i -= 1;
        }
        if self.prefix_starts.len() < text.len() {
            self.prefix_starts.resize(text.len(), 0);
        }
        for slot in self
            .prefix_starts
            .iter_mut()
            .take(text.len())
            .skip(prefix_length)
        {
            *slot = self.pending.len() as i32;
        }
        self.last_term = text.to_vec();
        Ok(())
    }

    /// Writes the top `count` pending entries as blocks.
    fn write_blocks(&mut self, prefix_length: usize, count: usize) -> Result<()> {
        let start = self.pending.len() - count;
        let end = self.pending.len();
        let mut next_block_start = start;
        let mut next_floor_lead_label = -1i32;
        let mut last_suffix_lead_label = -1i32;
        let mut has_terms = false;
        let mut has_sub_blocks = false;

        for i in start..end {
            let suffix_lead_label = match &self.pending[i] {
                PendingEntry::Term(t) => {
                    let term = &self.field.terms[*t].bytes;
                    if term.len() == prefix_length {
                        -1
                    } else {
                        i32::from(term[prefix_length])
                    }
                }
                PendingEntry::Block(block) => i32::from(block.prefix[prefix_length]),
            };

            if suffix_lead_label != last_suffix_lead_label {
                let items_in_block = i - next_block_start;
                if items_in_block >= MIN_ITEMS_IN_BLOCK
                    && end - next_block_start > MAX_ITEMS_IN_BLOCK
                {
                    let is_floor = items_in_block < count;
                    let block = self.write_block(
                        prefix_length,
                        is_floor,
                        next_floor_lead_label,
                        next_block_start,
                        i,
                        has_terms,
                        has_sub_blocks,
                    )?;
                    self.new_blocks.push(block);
                    has_terms = false;
                    has_sub_blocks = false;
                    next_floor_lead_label = suffix_lead_label;
                    next_block_start = i;
                }
                last_suffix_lead_label = suffix_lead_label;
            }

            match &self.pending[i] {
                PendingEntry::Term(_) => has_terms = true,
                PendingEntry::Block(_) => has_sub_blocks = true,
            }
        }

        if next_block_start < end {
            let items_in_block = end - next_block_start;
            let is_floor = items_in_block < count;
            let block = self.write_block(
                prefix_length,
                is_floor,
                next_floor_lead_label,
                next_block_start,
                end,
                has_terms,
                has_sub_blocks,
            )?;
            self.new_blocks.push(block);
        }

        let mut blocks = std::mem::take(&mut self.new_blocks);
        let mut first = blocks.remove(0);
        let mut scratch = ByteArrayDataOutput::new();
        let floor_data = if first.is_floor {
            scratch.write_vint(blocks.len() as i32)?;
            for sub in &blocks {
                scratch.write_byte(sub.floor_lead_byte as u8)?;
                scratch
                    .write_vlong((((sub.fp - first.fp) << 1) | u64::from(sub.has_terms)) as i64)?;
            }
            Some(scratch.as_slice().to_vec())
        } else {
            None
        };
        let mut trie = TrieBuilder::new(
            &first.prefix,
            TrieOutput {
                fp: first.fp,
                has_terms: first.has_terms,
                floor_data,
            },
        );
        for sub in first.sub_indices.take().unwrap_or_default() {
            trie.append(&sub);
        }
        for block in &mut blocks {
            for sub in block.sub_indices.take().unwrap_or_default() {
                trie.append(&sub);
            }
        }
        first.index = Some(trie);

        self.pending.truncate(self.pending.len() - count);
        self.pending.push(PendingEntry::Block(first));
        Ok(())
    }

    /// Finishes the field, leaving the root block in `pending`.
    fn finish(&mut self) -> Result<()> {
        self.push_term(&[])?;
        self.push_term(&[])?;
        let count = self.pending.len();
        self.write_blocks(0, count)
    }

    /// Consumes the writer, returning the single remaining pending entry.
    fn into_root(mut self) -> Option<PendingEntry> {
        if self.pending.len() == 1 {
            self.pending.pop()
        } else {
            None
        }
    }
}

impl TermsWriter<'_> {
    /// Writes the slice `pending[start..end]` as one block.
    #[allow(clippy::too_many_arguments)]
    fn write_block(
        &mut self,
        prefix_length: usize,
        is_floor: bool,
        floor_lead_label: i32,
        start: usize,
        end: usize,
        has_terms: bool,
        has_sub_blocks: bool,
    ) -> Result<PendingBlock> {
        let start_fp = self.tim_header_length + self.tim.len() as u64;
        let has_floor_lead_label = is_floor && floor_lead_label != -1;
        let mut prefix = self.last_term[..prefix_length].to_vec();

        let num_entries = end - start;
        let mut code = (num_entries << 1) as i32;
        if end == self.pending.len() {
            code |= 1;
        }
        self.tim.write_vint(code)?;

        let is_leaf_block = !has_sub_blocks;
        let mut sub_indices = if is_leaf_block {
            None
        } else {
            Some(Vec::new())
        };
        let mut suffix_lengths = ByteArrayDataOutput::new();
        let mut suffix_writer: Vec<u8> = Vec::new();
        let mut stats = StatsWriter::new(self.write_freqs);
        let mut meta_writer = ByteArrayDataOutput::new();
        let mut absolute = true;

        for i in start..end {
            match &self.pending[i] {
                PendingEntry::Term(t) => {
                    let term = &self.field.terms[*t];
                    let suffix = term.bytes.len() - prefix_length;
                    if is_leaf_block {
                        suffix_lengths.write_vint(suffix as i32)?;
                    } else {
                        suffix_lengths.write_vint((suffix << 1) as i32)?;
                    }
                    suffix_writer.extend_from_slice(&term.bytes[prefix_length..]);
                    stats.add(term.state.doc_freq, term.state.total_term_freq)?;
                    encode_term(
                        &mut meta_writer,
                        &term.state,
                        &mut self.last_state,
                        absolute,
                        self.write_positions,
                        self.write_payloads,
                    )?;
                    absolute = false;
                }
                PendingEntry::Block(block) => {
                    let suffix = block.prefix.len() - prefix_length;
                    suffix_lengths.write_vint(((suffix << 1) | 1) as i32)?;
                    suffix_writer.extend_from_slice(&block.prefix[prefix_length..]);
                    suffix_lengths.write_vlong((start_fp - block.fp) as i64)?;
                    sub_indices
                        .as_mut()
                        .unwrap()
                        .push(block.index.clone().expect("sub-block has an index"));
                }
            }
        }
        stats.finish()?;

        // Write the suffix blob, compressed with LZ4 or
        // `LowercaseAsciiCompression` when that shrinks it enough.
        let mut compression_code = 0i64;
        let mut compressed: Vec<u8> = Vec::new();
        if suffix_writer.len() > 2 * num_entries && prefix_length > 2 {
            // LZ4 only inserts references for runs of 4+ bytes, so only try it
            // when the average suffix is longer than 6.
            if suffix_writer.len() > 6 * num_entries {
                let hash_table = self
                    .compression_hash_table
                    .get_or_insert_with(HighCompressionHashTable::new);
                let mut spare = ByteArrayDataOutput::new();
                lz4::compress(
                    &suffix_writer,
                    0,
                    suffix_writer.len(),
                    &mut spare,
                    hash_table,
                )?;
                let spare = spare.into_bytes();
                if spare.len() < suffix_writer.len() - (suffix_writer.len() >> 2) {
                    // LZ4 saved more than 25%, go for it.
                    compression_code = 2;
                    compressed = spare;
                }
            }
            if compression_code == 0 {
                let mut spare = ByteArrayDataOutput::new();
                if lowercase_ascii_compression::compress(&suffix_writer, &mut spare)? {
                    compression_code = 1;
                    compressed = spare.into_bytes();
                }
            }
        }
        let mut token: i64 = (suffix_writer.len() as i64) << 3;
        if is_leaf_block {
            token |= 0x04;
        }
        token |= compression_code;
        self.tim.write_vlong(token)?;
        if compression_code == 0 {
            self.tim.write_bytes(&suffix_writer)?;
        } else {
            self.tim.write_bytes(&compressed)?;
        }

        let length_bytes = suffix_lengths.into_bytes();
        let num_suffix_bytes = length_bytes.len();
        if length_bytes[1..].iter().all(|&b| b == length_bytes[0]) {
            self.tim.write_vint(((num_suffix_bytes << 1) | 1) as i32)?;
            self.tim.write_byte(length_bytes[0])?;
        } else {
            self.tim.write_vint((num_suffix_bytes << 1) as i32)?;
            self.tim.write_bytes(&length_bytes)?;
        }

        let stats_bytes = stats.out.as_slice().to_vec();
        self.tim.write_vint(stats_bytes.len() as i32)?;
        self.tim.write_bytes(&stats_bytes)?;

        let meta_bytes = meta_writer.into_bytes();
        self.tim.write_vint(meta_bytes.len() as i32)?;
        self.tim.write_bytes(&meta_bytes)?;

        if has_floor_lead_label {
            prefix.push(floor_lead_label as u8);
        }

        Ok(PendingBlock {
            prefix,
            fp: start_fp,
            has_terms,
            is_floor,
            floor_lead_byte: floor_lead_label,
            sub_indices,
            index: None,
        })
    }
}

/// Decodes a zig-zag encoded signed value.
fn zig_zag_decode(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

/// Decodes a block's suffix blob at `*pos`, advancing it past the bytes read.
///
/// `code` selects the compression algorithm: `0` is uncompressed, `1` is
/// `LowercaseAsciiCompression` and `2` is LZ4; `len` is the *uncompressed*
/// length (`CompressionAlgorithm`).
fn decode_suffixes(tim: &[u8], pos: &mut usize, len: usize, code: u64) -> Result<Vec<u8>> {
    match code {
        0 => {
            let suffixes = tim[*pos..*pos + len].to_vec();
            *pos += len;
            Ok(suffixes)
        }
        1 => {
            let mut input = ByteArrayDataInput::from_slice(&tim[*pos..]);
            let mut suffixes = vec![0u8; len];
            lowercase_ascii_compression::decompress(&mut input, &mut suffixes)?;
            *pos += input.position();
            Ok(suffixes)
        }
        2 => {
            let mut input = ByteArrayDataInput::from_slice(&tim[*pos..]);
            let mut suffixes = vec![0u8; len];
            lz4::decompress(&mut input, len, &mut suffixes, 0)?;
            *pos += input.position();
            Ok(suffixes)
        }
        _ => Err(Error::corrupt(format!(
            "block tree: unknown suffix compression code {code}"
        ))),
    }
}

/// Reads every `(term, state)` pair of a field, in term order.
///
/// Starts at the root block (`root_fp`) and walks the blocks sequentially,
/// following sub-block pointers and floor siblings, exactly like
/// `SegmentTermsEnum.computeBlockStats`.
pub fn read_field(
    tim: &[u8],
    index_options: IndexOptions,
    has_payloads: bool,
    root_fp: u64,
) -> Result<Vec<(Vec<u8>, TermState)>> {
    let mut out = Vec::new();
    read_block(
        tim,
        &[],
        root_fp as usize,
        index_options,
        has_payloads,
        &mut out,
    )?;
    Ok(out)
}

/// Reads one block at `fp`, recursing into sub-blocks and floor siblings.
fn read_block(
    tim: &[u8],
    prefix: &[u8],
    fp: usize,
    index_options: IndexOptions,
    has_payloads: bool,
    out: &mut Vec<(Vec<u8>, TermState)>,
) -> Result<()> {
    let has_freqs = index_options != IndexOptions::Docs;
    let write_positions = index_options.subsumes(IndexOptions::DocsAndFreqsAndPositions);

    let mut pos = fp;
    let code = read_vint(tim, &mut pos);
    let ent_count = (code >> 1) as usize;
    let is_last_in_floor = code & 1 != 0;

    let token = read_vlong(tim, &mut pos);
    let is_leaf = token & 0x04 != 0;
    let num_suffix_bytes = (token >> 3) as usize;
    let suffixes = decode_suffixes(tim, &mut pos, num_suffix_bytes, token & 0x03)?;

    let suffix_len_code = read_vint(tim, &mut pos);
    let all_equal = suffix_len_code & 1 != 0;
    let num_suffix_len_bytes = (suffix_len_code >> 1) as usize;
    let suffix_lengths = if all_equal {
        let byte = tim[pos];
        pos += 1;
        vec![byte; num_suffix_len_bytes]
    } else {
        let bytes = tim[pos..pos + num_suffix_len_bytes].to_vec();
        pos += num_suffix_len_bytes;
        bytes
    };

    let num_stats_bytes = read_vint(tim, &mut pos) as usize;
    let stats_start = pos;
    pos += num_stats_bytes;
    let num_meta_bytes = read_vint(tim, &mut pos) as usize;
    let meta_start = pos;
    pos += num_meta_bytes;
    let fp_end = pos;

    let mut suffix_pos = 0usize;
    let mut len_cursor = 0usize;
    let mut stats_cursor = stats_start;
    let mut meta_cursor = meta_start;
    let mut stat_run = 0i32;
    let mut state = TermState {
        singleton_doc_id: -1,
        last_pos_block_offset: -1,
        ..Default::default()
    };

    let mut absolute = true;

    for _ in 0..ent_count {
        let (suffix_length, is_sub_block) = if is_leaf {
            (read_vint(&suffix_lengths, &mut len_cursor) as usize, false)
        } else {
            let entry = read_vint(&suffix_lengths, &mut len_cursor);
            ((entry >> 1) as usize, entry & 1 != 0)
        };
        let suffix = &suffixes[suffix_pos..suffix_pos + suffix_length];
        suffix_pos += suffix_length;
        let mut term = prefix.to_vec();
        term.extend_from_slice(suffix);

        if is_sub_block {
            let sub_code = read_vlong(&suffix_lengths, &mut len_cursor);
            let sub_fp = fp as u64 - sub_code;
            read_block(
                tim,
                &term,
                sub_fp as usize,
                index_options,
                has_payloads,
                out,
            )?;
            continue;
        }

        let (doc_freq, total_term_freq) =
            decode_stats(tim, &mut stats_cursor, has_freqs, &mut stat_run);
        state.doc_freq = doc_freq;
        state.total_term_freq = total_term_freq;
        decode_term(
            tim,
            &mut meta_cursor,
            &mut state,
            absolute,
            write_positions,
            has_payloads,
        );
        out.push((term, state));
        absolute = false;
    }

    if !is_last_in_floor {
        read_block(tim, prefix, fp_end, index_options, has_payloads, out)?;
    }
    Ok(())
}

/// Decodes one term's document/term frequencies.
fn decode_stats(tim: &[u8], cursor: &mut usize, has_freqs: bool, stat_run: &mut i32) -> (i32, i64) {
    if *stat_run > 0 {
        *stat_run -= 1;
        return (1, 1);
    }
    let token = read_vint(tim, cursor);
    if token & 1 == 1 {
        *stat_run = (token >> 1) as i32;
        (1, 1)
    } else {
        let doc_freq = (token >> 1) as i32;
        if has_freqs {
            let delta = read_vlong(tim, cursor);
            (doc_freq, i64::from(doc_freq) + delta as i64)
        } else {
            (doc_freq, i64::from(doc_freq))
        }
    }
}

/// Decodes one term's postings state (`Lucene104PostingsReader.decodeTerm`).
fn decode_term(
    tim: &[u8],
    cursor: &mut usize,
    state: &mut TermState,
    absolute: bool,
    write_positions: bool,
    has_payloads: bool,
) {
    if absolute {
        state.doc_start_fp = 0;
        state.pos_start_fp = 0;
        state.pay_start_fp = 0;
    }
    let l = read_vlong(tim, cursor);
    if l & 1 == 0 {
        state.doc_start_fp += l >> 1;
        if state.doc_freq == 1 {
            state.singleton_doc_id = read_vint(tim, cursor) as i32;
        } else {
            state.singleton_doc_id = -1;
        }
    } else {
        state.singleton_doc_id += zig_zag_decode(l >> 1) as i32;
    }
    if write_positions {
        state.pos_start_fp += read_vlong(tim, cursor);
        if has_payloads {
            state.pay_start_fp += read_vlong(tim, cursor);
        }
        if state.total_term_freq > 256 {
            state.last_pos_block_offset = read_vlong(tim, cursor) as i64;
        } else {
            state.last_pos_block_offset = -1;
        }
    }
}

/// Seeks `target` in a field's terms dictionary, returning its postings state.
///
/// Walks the `.tip` trie from the root, descending while a child node has an
/// output block, then scans that block for the exact term (following floor
/// siblings). `tim_header_length` converts the trie's absolute `.tim` pointers
/// into offsets within the `.tim` body.
pub fn seek_exact(
    tim: &[u8],
    tim_header_length: u64,
    tip: &[u8],
    root_fp: u64,
    index_options: IndexOptions,
    has_payloads: bool,
    target: &[u8],
) -> Result<Option<TermState>> {
    let trie = TrieReader::new(tip, root_fp);
    let mut node = trie.root().clone();
    let mut frame_fp = match node.output_fp {
        Some(fp) => fp - tim_header_length,
        None => return Ok(None),
    };
    let mut prefix_len = 0usize;
    for (i, &label) in target.iter().enumerate() {
        let child = match trie.lookup_child(label, &node) {
            Some(child) => child,
            None => break,
        };
        if let Some(fp) = child.output_fp {
            frame_fp = fp - tim_header_length;
            prefix_len = i + 1;
        }
        node = child;
    }
    let prefix = &target[..prefix_len.min(target.len())];
    scan_block(
        tim,
        frame_fp as usize,
        prefix,
        target,
        index_options,
        has_payloads,
    )
}

/// Scans one block (and its floor siblings) for `target`.
fn scan_block(
    tim: &[u8],
    fp: usize,
    prefix: &[u8],
    target: &[u8],
    index_options: IndexOptions,
    has_payloads: bool,
) -> Result<Option<TermState>> {
    let has_freqs = index_options != IndexOptions::Docs;
    let write_positions = index_options.subsumes(IndexOptions::DocsAndFreqsAndPositions);

    let mut pos = fp;
    let code = read_vint(tim, &mut pos);
    let ent_count = (code >> 1) as usize;
    let is_last_in_floor = code & 1 != 0;

    let token = read_vlong(tim, &mut pos);
    let is_leaf = token & 0x04 != 0;
    let num_suffix_bytes = (token >> 3) as usize;
    let suffixes = decode_suffixes(tim, &mut pos, num_suffix_bytes, token & 0x03)?;

    let suffix_len_code = read_vint(tim, &mut pos);
    let all_equal = suffix_len_code & 1 != 0;
    let num_suffix_len_bytes = (suffix_len_code >> 1) as usize;
    let suffix_lengths = if all_equal {
        let byte = tim[pos];
        pos += 1;
        vec![byte; num_suffix_len_bytes]
    } else {
        let bytes = tim[pos..pos + num_suffix_len_bytes].to_vec();
        pos += num_suffix_len_bytes;
        bytes
    };

    let num_stats_bytes = read_vint(tim, &mut pos) as usize;
    let stats_start = pos;
    pos += num_stats_bytes;
    let num_meta_bytes = read_vint(tim, &mut pos) as usize;
    let meta_start = pos;
    pos += num_meta_bytes;
    let fp_end = pos;

    let mut suffix_pos = 0usize;
    let mut len_cursor = 0usize;
    let mut stats_cursor = stats_start;
    let mut meta_cursor = meta_start;
    let mut stat_run = 0i32;
    let mut absolute = true;
    let mut state = TermState {
        singleton_doc_id: -1,
        last_pos_block_offset: -1,
        ..Default::default()
    };

    for _ in 0..ent_count {
        let (suffix_length, is_sub_block) = if is_leaf {
            (read_vint(&suffix_lengths, &mut len_cursor) as usize, false)
        } else {
            let entry = read_vint(&suffix_lengths, &mut len_cursor);
            ((entry >> 1) as usize, entry & 1 != 0)
        };
        let suffix = &suffixes[suffix_pos..suffix_pos + suffix_length];
        suffix_pos += suffix_length;
        let mut term = prefix.to_vec();
        term.extend_from_slice(suffix);

        if is_sub_block {
            let sub_code = read_vlong(&suffix_lengths, &mut len_cursor);
            if target.starts_with(&term)
                && let Some(found) = scan_block(
                    tim,
                    (fp as u64 - sub_code) as usize,
                    &term,
                    target,
                    index_options,
                    has_payloads,
                )?
            {
                return Ok(Some(found));
            }
            continue;
        }

        let (doc_freq, total_term_freq) =
            decode_stats(tim, &mut stats_cursor, has_freqs, &mut stat_run);
        state.doc_freq = doc_freq;
        state.total_term_freq = total_term_freq;
        decode_term(
            tim,
            &mut meta_cursor,
            &mut state,
            absolute,
            write_positions,
            has_payloads,
        );
        absolute = false;

        if term == target {
            return Ok(Some(state));
        }
        if term.as_slice() > target {
            return Ok(None);
        }
    }

    if !is_last_in_floor {
        return scan_block(tim, fp_end, prefix, target, index_options, has_payloads);
    }
    Ok(None)
}

/// A reader for the block-tree terms dictionary (`.tim`/`.tip`/`.tmd`).
///
/// Opening parses the field metadata; term lookups go through the trie
/// ([`seek_exact`]) and full iteration through [`read_field`].
pub struct BlockTreeTermsReader {
    tim: Vec<u8>,
    tim_header_length: u64,
    tip: Vec<u8>,
    tip_header_length: u64,
    fields: BTreeMap<i32, FieldMetadata>,
    options: BTreeMap<i32, FieldOptions>,
}

/// The per-field information a reader needs from the field infos.
#[derive(Clone, Copy, Debug)]
pub struct FieldOptions {
    /// The field's index options, which select freqs/positions.
    pub index_options: IndexOptions,
    /// Whether the field stores per-position payloads.
    pub has_payloads: bool,
}

impl BlockTreeTermsReader {
    /// Parses a `.tmd` body and prepares to read the matching `.tim`/`.tip`.
    pub fn open(
        tim: Vec<u8>,
        tim_header_length: u64,
        tip: Vec<u8>,
        tip_header_length: u64,
        tmd: &[u8],
        options: BTreeMap<i32, FieldOptions>,
    ) -> Result<Self> {
        let mut cursor = 0usize;
        let num_fields = read_vint(tmd, &mut cursor) as i32;
        if num_fields < 0 {
            return Err(Error::corrupt("negative terms field count"));
        }
        let mut fields = BTreeMap::new();
        for _ in 0..num_fields {
            let field_number = read_vint(tmd, &mut cursor) as i32;
            let opts = options.get(&field_number).copied().ok_or_else(|| {
                Error::corrupt(format!("block tree: no options for field {field_number}"))
            })?;
            let num_terms = read_vlong(tmd, &mut cursor) as i64;
            let sum_total_term_freq = read_vlong(tmd, &mut cursor) as i64;
            let sum_doc_freq = if opts.index_options == IndexOptions::Docs {
                sum_total_term_freq
            } else {
                read_vlong(tmd, &mut cursor) as i64
            };
            let doc_count = read_vint(tmd, &mut cursor) as i32;
            let min_term = read_bytes_ref(tmd, &mut cursor);
            let max_term = read_bytes_ref(tmd, &mut cursor);
            let index_start = read_vlong(tmd, &mut cursor);
            let root_fp = read_vlong(tmd, &mut cursor);
            let index_end = read_vlong(tmd, &mut cursor);
            fields.insert(
                field_number,
                FieldMetadata {
                    field_number,
                    num_terms,
                    sum_total_term_freq,
                    sum_doc_freq,
                    doc_count,
                    min_term,
                    max_term,
                    index_start,
                    root_fp,
                    index_end,
                    root_block_fp: 0,
                },
            );
        }
        Ok(BlockTreeTermsReader {
            tim,
            tim_header_length,
            tip,
            tip_header_length,
            fields,
            options,
        })
    }

    /// The number of terms indexed for `field_number`.
    pub fn num_terms(&self, field_number: i32) -> Option<u64> {
        self.fields.get(&field_number).map(|m| m.num_terms as u64)
    }

    /// The smallest and largest terms of `field_number`.
    pub fn term_range(&self, field_number: i32) -> Option<(&[u8], &[u8])> {
        self.fields
            .get(&field_number)
            .map(|m| (m.min_term.as_slice(), m.max_term.as_slice()))
    }

    /// Loads the trie for `field_number`, returning it and the root block fp.
    fn trie(&self, field_number: i32) -> Result<Option<(TrieReader<'_>, u64)>> {
        let Some(meta) = self.fields.get(&field_number) else {
            return Ok(None);
        };
        let trie_fp = (meta.index_start - self.tip_header_length) + meta.root_fp;
        let trie = TrieReader::new(&self.tip, trie_fp);
        let root_fp = match trie.root().output_fp {
            Some(fp) => fp - self.tim_header_length,
            None => return Ok(None),
        };
        Ok(Some((trie, root_fp)))
    }

    /// Looks up one term's dictionary entry, or `None` when it is absent.
    pub fn term_info(&self, field_number: i32, term: &str) -> Option<TermState> {
        let meta = self.fields.get(&field_number)?;
        let opts = self.options.get(&field_number)?;
        let trie_fp = (meta.index_start - self.tip_header_length) + meta.root_fp;
        seek_exact(
            &self.tim,
            self.tim_header_length,
            &self.tip,
            trie_fp,
            opts.index_options,
            opts.has_payloads,
            term.as_bytes(),
        )
        .ok()
        .flatten()
    }

    /// Reads every `(term, state)` of `field_number`, in term order.
    pub fn terms(&self, field_number: i32) -> Result<Vec<(Vec<u8>, TermState)>> {
        let Some(opts) = self.options.get(&field_number).copied() else {
            return Ok(Vec::new());
        };
        let Some((_trie, root_fp)) = self.trie(field_number)? else {
            return Ok(Vec::new());
        };
        read_field(&self.tim, opts.index_options, opts.has_payloads, root_fp)
    }

    /// An owned enumerator over every term of `field_number`, or `None` when
    /// the field has no terms.
    ///
    /// The terms are read eagerly; the enumerator supports [`next`] and
    /// [`seek_ceil`], matching the native terms dictionary's [`TermsEnum`].
    ///
    /// [`next`]: BlockTreeTermsEnum::next
    /// [`seek_ceil`]: BlockTreeTermsEnum::seek_ceil
    /// [`TermsEnum`]: crate::codecs::terms_dict::TermsEnum
    pub fn terms_enum(&self, field_number: i32) -> Option<BlockTreeTermsEnum> {
        if !self.options.contains_key(&field_number) {
            return None;
        }
        let terms = self.terms(field_number).ok()?;
        Some(BlockTreeTermsEnum { terms, pos: 0 })
    }
}

/// An owned, forward-only enumerator over a field's terms.
///
/// Terms are decoded as UTF-8 so callers see the same `String` keys the native
/// terms dictionary exposes.
pub struct BlockTreeTermsEnum {
    terms: Vec<(Vec<u8>, TermState)>,
    pos: usize,
}

impl BlockTreeTermsEnum {
    /// Advances to the next term, in byte order.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Option<(String, TermState)>> {
        if self.pos >= self.terms.len() {
            return Ok(None);
        }
        let (term, state) = self.terms[self.pos].clone();
        self.pos += 1;
        Ok(Some((term_to_string(&term)?, state)))
    }

    /// Positions on the smallest term at or after `target`, in byte order.
    pub fn seek_ceil(&mut self, target: &str) -> Result<Option<(String, TermState)>> {
        let index = self
            .terms
            .partition_point(|(term, _)| term.as_slice() < target.as_bytes());
        if index >= self.terms.len() {
            self.pos = self.terms.len();
            return Ok(None);
        }
        let (term, state) = self.terms[index].clone();
        self.pos = index + 1;
        Ok(Some((term_to_string(&term)?, state)))
    }
}

/// Decodes a term's bytes as UTF-8.
fn term_to_string(term: &[u8]) -> Result<String> {
    String::from_utf8(term.to_vec())
        .map_err(|_| Error::corrupt("block tree: term is not valid UTF-8".to_string()))
}

/// Reads a length-prefixed byte string (`readBytesRef`).
fn read_bytes_ref(data: &[u8], cursor: &mut usize) -> Vec<u8> {
    let length = read_vint(data, cursor) as usize;
    let bytes = data[*cursor..*cursor + length].to_vec();
    *cursor += length;
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codecs::lucene104_postings::{self, TermPostingsMetadata};
    use crate::codecs::postings::{FieldPostings, Posting};
    use crate::util::BytesRef;
    use std::collections::BTreeMap;

    /// Oracle vector: 52 terms, 260 docs, one term per doc (`Lucene 10.6.0`).
    const TIM: &str = "35d4016162636465666768696a6b6c6d6e6f707172737475767778797a3501340a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a001a7e0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c35d4016162636465666768696a6b6c6d6e6f707172737475767778797a3501340a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a001bb6030c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c051061620a03df0103700000";
    const TIP: &str = "203720a663046158040304020000000000000000";
    const TMD: &str = "01003484028402840202616102627a38044c5c000000000000003201000000000000";

    /// Oracle vector: 60 terms `a{0,1}NN`, 300 docs (`Lucene 10.6.0`).
    const FLOOR_TIM: &str = "50c4073030303030313030323030333030343030353030363030373030383030393031303031313031323031333031343031353031363031373031383031393130303130313130323130333130343130353130363130373130383130393131303131313131323131333131343131353131363131373131383131395103500a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a00287e0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c29e4033230303230313230323230333230343230353230363230373230383230393231303231313231323231333231343231353231363231373231383231392903280a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a000a0015de040c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0308610603f7020000";
    const FLOOR_TIP: &str = "60370132ef03216106b8060000000000000000";
    const FLOOR_TMD: &str =
        "01003cac02ac02ac020461303030046132313938064b5b00000000000000c701000000000000";

    const COMPRESS_TIM: &str = "32a506e2a2e2efa2adb5a4a2b9adb3e3abe6e8a3b6b8b7e4a8f1aca4b4a93b25e6a230a531b5e52623adb4666fe6a9e67af87867ac71ad2778aae2a8aae2f1a8b5b5e66967ed35e973a62aeaa4f800330401311a7e0005050505050505050505050505050505050505050505050543a508ede8b8faadf4f1afeee6aaa4aef2e2f3afe3b5e8efefedb7affba6acf0ecf8fbb078b1f071aaaaa5f1b6a2f472e7b5a9b273adb83325a66db3b0b9a23462b13174eeaa26f47ae235f56bb56a75b7ed79366926aeb674f9a3b7a631f237b2eae7f864220043040141227e19050505050505050505050505050505050505050505050505050505050505050532a506a2a5edbbe2b1a6f0a3a2f9a5a3aeb1b4e3baaae9a4ace2f8e4b7b56d25a9ae6265f5a631e666f9266632f1f5a7a4eaaa2770e2b927bbb5ee686deee368b92632e9aaf927a9763136aa68ea00330401311a7e3a05050505050505050505050505050505050505050505050543a508adeceaacedf8a2fbaee9f5f0eef5aea5efe7a6b4aff2f9e9f0e4b1b8b0f0eaadf1a2a322716db571b1f9ae2632aba635b236b9ea3368b1b97374aaaef4a6a36374b13532f5a3ee67356f2676357af9abb6ac31bab6f86aaf776a23e4f7b575f3f8a72e0043040141227e53050505050505050505050505050505050505050505050505050505050505050536e506a2a8f9ade2f4f2a2a3e6aab1e3b2e3a6a4a3b5b5a4efeeaae4bba6b965acb96ea538f263266aea32a676e36727a7f5f667b3eeabe8e566bae8f0396f2922b2a4692eaab3297a23e86a6bf5772a77eeac6b00370401351c7e7405050505050505050505050505050505050505050505050505053fe507eeeda7e2aeb8f9f1efaab2e6aff6aaf5f0a8e3eab0b3b5f9b1e5eeeef1f1a76332a2b9b2b2aeb26732faaa76732ca32bf337b53a7469aeefb475a7a435a6b9b3757232a836642af776b063acb6bb75bb77edeef0b7f9a76578eab9b4b8003f04013d217e8f0105050505050505050505050505050505050505050505050505050505050534c506e2ecaab9e2b8a3eea3a9b6a3a3f5aef2e4a7a7a7a4f2b9f6a5a4b2aba5f02afaa6a2a32fe6ad3624e6796e73e76be768e73679b76828f22ca874ea3be9a623b0e9713665aaa36ef4aa6f67e9eaba00350401331c7eae01050505050505050505050505050505050505050505050505053fe507aea4b9f9eeb0f2eeafe2abe3efaee3f2afb9b6e7f0ebaef6b0f7e7ebf1a8b9fab174b2af3266aba472b2a373f3a3b6a873efae77b33ba76c342cb93bb478b2f0b52aabe57576e3b4b667f6a976b36ef8b7a527adf7f0baa2b8e2b2f1f8003f04013d217ec80105050505050505050505050505050505050505050505050505050505050532a506a2a4e3f6e2afb6aba2bbeebae3ade7efa3b8baa4a4aaf2b3e476ab282568a377a5b3b62c26a5aebb66f1e7f0e722faa5672eb2b4a7ba6be928eca3f828f776ede9a9af2269f5e7316ae6ba00330401311b7ee70105050505050505050505050505050505050505050505050543a508adeafae7edf6b2b6aee8ababeef4e3faafe5b6efeff1efa4b0e3a7b3b0eefae8f03ab237712cab2cf178a3fb7269b6b0b2b5afe533a7a7b4b3f2baa97464b2787430eb2d75a2a462f5edf671f5f9af66b6abe7b536b6baaa37e8f2f9b7342bee78a6e40043040141237e8002050505050505050505050505050505050505050505050505050505050505050536e506a2e7efa8e2b3a7b7a3a4faace3f0b2bba4e2abb0a4aee4a5e4b9b674656baf29e5b7e77866a8fa2da6f4f3222766ebf1a732e4a668a3f6b5a8efefeae83b67f9a92c3aaee978b3e32a6aabf2ea76a4272b00370401351d7ea10205050505050505050505050505050505050505050505050505053fe507eeabb6f7aef7efecefe9a7fbafb4faf0f0a6b3e5f0f2ebf4b1a4e4e9f1afb678b17baf6db22da82232b8ba71b36ab32673f6abb574a8a4eaf433b6b9b5656f2e3571a8a3f662baf236ae33e7f6ba2b3637ace4abf7f776fa38e96f2f78003f04013d217ebc0205050505050505050505050505050505050505050505050505050505050534c506a2eabab4a2b6b3e9e3e8abb8e3b4a4eda4e5b7a2a4f1aff1e5a3e826a5aebab5a57ab36ae6ac2bf9e678a4aee7697723e7356f72e8e7e8e72832fab6a9e4332be9302b3aeae264af2a2d7764ea7900350401331c7edb020505050505050505050505050505050505050505050505050537e506aee3aff4aeafe8e9eebabaf8afecf3edeff8ece2b0aaa4f1f0b5f72671a76ff5f17368aab2e4baf9b2b0b3ae3322aca3f36ea4727379f7e734ebeff6f4f7e82b35283abaf53433ef3666ac247672a4333700370401351d7ef50205050505050505050505050505050505050505050505050505050fe001616263616162636261626363616263646162636561626366616263672a09d50d09d90b09dd0909e00709e60509e80309ea010000";
    const COMPRESS_TIP: &str = "6037016cdd01643301016cdd01642f02016ded01642c03016de701642604016cdf01642405016def01642206016de7010304617f302a231c150e07e2630be26203216103301c0000000000000000";
    const COMPRESS_TMD: &str = "0100900390039003900308616263616161616e0861626367787563733841860196000000000000005307000000000000";
    const LZ4_TIM: &str = "3cf610b430305f73756666697830310900143209001433090014340900143509001436090014370900143809001339090014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a009032395f7375666669783d09013b1f7e0005050505050505050505050505050505050505050505050505050505053cf610b433305f73756666697833310900143209001433090014340900143509001436090014370900143809001339090014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a009035395f7375666669783d09013b1f7e1e050505050505050505050505050505050505050505050505050505050551c616b436305f73756666697836310900143209001433090014340900143509001436090014370900143809001339090014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a009039395f7375666669785109014f297e3c0505050505050505050505050505050505050505050505050505050505050505050505050505053cf610b430305f73756666697830310900143209001433090014340900143509001436090014370900143809001339090014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a009032395f7375666669783d09013b1f7e6405050505050505050505050505050505050505050505050505050505053cf610b433305f73756666697833310900143209001433090014340900143509001436090014370900143809001339090014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a009035395f7375666669783d09013b207e8201050505050505050505050505050505050505050505050505050505050551c616b436305f73756666697836310900143209001433090014340900143509001436090014370900143809001339090014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a009039395f7375666669785109014f2a7ea0010505050505050505050505050505050505050505050505050505050505050505050505050505053cf610b430305f73756666697830310900143209001433090014340900143509001436090014370900143809001339090014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a009032395f7375666669783d09013b207ec80105050505050505050505050505050505050505050505050505050505053cf610b433305f73756666697833310900143209001433090014340900143509001436090014370900143809001339090014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a009035395f7375666669783d09013b207ee601050505050505050505050505050505050505050505050505050505050551c616b436305f73756666697836310900143209001433090014340900143509001436090014370900143809001339090014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a009039395f7375666669785109014f2a7e84020505050505050505050505050505050505050505050505050505050505050505050505050505053cf610b430305f73756666697830310900143209001433090014340900143509001436090014370900143809001339090014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014315a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a0014325a009032395f7375666669783d09013b207eac0205050505050505050505050505050505050505050505050505050505053cf610b433305f73756666697833310900143209001433090014340900143509001436090014370900143809001339090014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014345a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a0014355a009035395f7375666669783d09013b207eca02050505050505050505050505050505050505050505050505050505050551c616b436305f73756666697836310900143209001433090014340900143509001436090014370900143809001339090014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014375a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014385a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a0014395a009039395f7375666669785109014f2a7ee80205050505050505050505050505050505050505050505050505050505050505050505050505050509a0037072656669785f3030303030307072656669785f3030303030317072656669785f3030303030327072656669785f303030303033181bd4111ba10d1bec081bb6040000";
    const LZ4_TIP: &str = "60370233d70236ad05646a020233d70236af05649f040233d90236b10564d5060233d90236b1050304300f271e140ae23008e23003e23003e23003e23003e25f03e27803e26903e26603e26503e272032170032c240000000000000000";
    const LZ4_TMD: &str = "01009003900390039003167072656669785f30303030303030305f737566666978167072656669785f30303030303339395f73756666697838509501a5000000000000006109000000000000";

    fn decode(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    }

    /// The payload corpus: term `a` in 260 docs whose payload length is `d % 3`,
    /// then a singleton term `b` with three positioned payloads. Matches the
    /// postings payload oracle.
    fn payload_corpus() -> FieldPostings {
        let a = (0..260i32)
            .map(|doc| {
                let length = (doc % 3) as usize;
                let payload = if length == 0 {
                    None
                } else {
                    Some(BytesRef::from_slice(
                        &(0..length)
                            .map(|j| (doc + j as i32) as u8)
                            .collect::<Vec<u8>>(),
                    ))
                };
                Posting {
                    doc,
                    freq: 1,
                    positions: vec![0],
                    payloads: vec![payload],
                }
            })
            .collect();
        let b = vec![Posting {
            doc: 260,
            freq: 3,
            positions: vec![0, 1, 2],
            payloads: vec![
                None,
                Some(BytesRef::from_slice(&[7, 8])),
                Some(BytesRef::from_slice(&[9])),
            ],
        }];
        let mut terms = BTreeMap::new();
        terms.insert("a".to_string(), a);
        terms.insert("b".to_string(), b);
        FieldPostings {
            field_number: 0,
            write_freqs: true,
            has_positions: true,
            has_payloads: true,
            terms,
        }
    }

    /// Oracle vector for [`payload_corpus`] (`Lucene 10.6.0`).
    const PAY_TIM: &str = "0514616205010588040002020a7e3f3f022884020ec202";
    const PAY_TIP: &str = "20370000000000000000";
    const PAY_TMD: &str = "0100028702850285020161016238004252000000000000005e00000000000000";

    #[test]
    fn terms_dict_payload_matches_lucene() {
        let postings = payload_corpus();
        let files = lucene104_postings::write_all(
            std::slice::from_ref(&postings),
            [63, 63, 63],
            &BTreeMap::new(),
        )
        .unwrap();
        let expected = field_terms(&postings, &files.terms[&0], 261);
        let terms = write_terms(std::slice::from_ref(&expected), [55, 56, 55]).unwrap();
        assert_eq!(terms.tim, decode(PAY_TIM), ".tim body");
        assert_eq!(terms.tip, decode(PAY_TIP), ".tip body");
        assert_eq!(terms.tmd, decode(PAY_TMD), ".tmd body");

        // And the reader recovers both terms with their payload pointers.
        let mut options = BTreeMap::new();
        options.insert(
            0,
            FieldOptions {
                index_options: expected.index_options,
                has_payloads: true,
            },
        );
        let reader =
            BlockTreeTermsReader::open(terms.tim, 55, terms.tip, 56, &terms.tmd, options).unwrap();
        let got = reader.terms(0).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, b"a");
        assert_eq!(got[0].1, expected.terms[0].state);
        assert_eq!(got[1].0, b"b");
        assert_eq!(got[1].1, expected.terms[1].state);
        // The pay pointer is recorded (it is the first term, so it is absolute).
        assert!(got[0].1.pay_start_fp > 0);
        assert!(got[1].1.pay_start_fp > got[0].1.pay_start_fp);
    }

    fn vocab_ab() -> Vec<String> {
        (0..26)
            .map(|i| String::from_utf8(vec![b'a', b'a' + i]).unwrap())
            .chain((0..26).map(|i| String::from_utf8(vec![b'b', b'a' + i]).unwrap()))
            .collect()
    }

    fn vocab_floor() -> Vec<String> {
        let mut v = Vec::new();
        for &c in b"012" {
            for i in 0..20u8 {
                v.push(format!("a{}{:02}", c as char, i));
            }
        }
        v
    }

    /// 400 terms with a shared 3-char prefix and a spread 5-letter suffix, so
    /// no deeper prefix is dense and blocks compress with
    /// `LowercaseAsciiCompression`.
    fn vocab_compress() -> Vec<String> {
        (0..400)
            .map(|i| {
                let mut x = (i * 7919 + 13) % 11_881_376; // 26^5
                let mut suffix = [0u8; 5];
                for slot in suffix.iter_mut().rev() {
                    *slot = b'a' + (x % 26) as u8;
                    x /= 26;
                }
                format!("abc{}", std::str::from_utf8(&suffix).unwrap())
            })
            .collect()
    }

    /// 400 terms with a shared 6-char prefix and a long, repetitive suffix, so
    /// blocks compress with LZ4.
    fn vocab_lz4() -> Vec<String> {
        (0..400).map(|i| format!("prefix_{i:08}_suffix")).collect()
    }

    fn corpus_from(vocab: &[String], num_docs: i32, with_positions: bool) -> FieldPostings {
        let mut terms: BTreeMap<String, Vec<Posting>> = BTreeMap::new();
        for d in 0..num_docs {
            terms
                .entry(vocab[d as usize % vocab.len()].clone())
                .or_default()
                .push(Posting {
                    doc: d,
                    freq: 1,
                    positions: if with_positions { vec![0] } else { Vec::new() },
                    payloads: Vec::new(),
                });
        }
        FieldPostings {
            field_number: 0,
            write_freqs: true,
            has_positions: with_positions,
            has_payloads: false,
            terms,
        }
    }

    fn field_terms(
        postings: &FieldPostings,
        meta: &BTreeMap<String, TermPostingsMetadata>,
        doc_count: i32,
    ) -> FieldTerms {
        let terms = postings
            .terms
            .keys()
            .map(|term| {
                let m = meta[term];
                Term {
                    bytes: term.as_bytes().to_vec(),
                    state: TermState {
                        doc_start_fp: 63 + m.doc_start_fp,
                        pos_start_fp: 63 + m.pos_start_fp,
                        pay_start_fp: 63 + m.pay_start_fp,
                        doc_freq: m.doc_freq,
                        total_term_freq: m.total_term_freq,
                        singleton_doc_id: m.singleton_doc_id,
                        last_pos_block_offset: m.last_pos_block_offset,
                    },
                }
            })
            .collect();
        let min_term = postings.terms.keys().next().unwrap().as_bytes().to_vec();
        let max_term = postings
            .terms
            .keys()
            .next_back()
            .unwrap()
            .as_bytes()
            .to_vec();
        FieldTerms {
            field_number: 0,
            index_options: if postings.has_positions {
                IndexOptions::DocsAndFreqsAndPositions
            } else {
                IndexOptions::DocsAndFreqs
            },
            has_payloads: postings.has_payloads,
            terms,
            doc_count,
            min_term,
            max_term,
        }
    }

    fn run(vocab: &[String], docs: i32, expect: (&str, &str, &str)) {
        let postings = corpus_from(vocab, docs, false);
        let files = lucene104_postings::write_all(
            std::slice::from_ref(&postings),
            [63, 63, 63],
            &BTreeMap::new(),
        )
        .unwrap();
        let terms = write_terms(
            &[field_terms(&postings, &files.terms[&0], docs)],
            [55, 56, 55],
        )
        .unwrap();
        assert_eq!(terms.tim, decode(expect.0), ".tim body");
        assert_eq!(terms.tip, decode(expect.1), ".tip body");
        assert_eq!(terms.tmd, decode(expect.2), ".tmd body");
    }

    #[test]
    fn terms_dict_matches_lucene() {
        run(&vocab_ab(), 260, (TIM, TIP, TMD));
    }

    #[test]
    fn terms_dict_floor_matches_lucene() {
        run(&vocab_floor(), 300, (FLOOR_TIM, FLOOR_TIP, FLOOR_TMD));
    }

    #[test]
    fn terms_dict_lowercase_ascii_compression_matches_lucene() {
        run(
            &vocab_compress(),
            400,
            (COMPRESS_TIM, COMPRESS_TIP, COMPRESS_TMD),
        );
    }

    #[test]
    fn terms_dict_lz4_compression_matches_lucene() {
        run(&vocab_lz4(), 400, (LZ4_TIM, LZ4_TIP, LZ4_TMD));
    }

    /// The compressed corpora also read back term-for-term.
    #[test]
    fn compressed_terms_read_back() {
        for vocab in [vocab_compress(), vocab_lz4()] {
            let postings = corpus_from(&vocab, 400, false);
            let files = lucene104_postings::write_all(
                std::slice::from_ref(&postings),
                [63, 63, 63],
                &BTreeMap::new(),
            )
            .unwrap();
            let expected = field_terms(&postings, &files.terms[&0], 400);
            let terms = write_terms(std::slice::from_ref(&expected), [55, 56, 55]).unwrap();
            let got = read_field(
                &terms.tim,
                IndexOptions::DocsAndFreqs,
                false,
                terms.fields[0].root_block_fp,
            )
            .unwrap();
            let want: Vec<(Vec<u8>, TermState)> = expected
                .terms
                .iter()
                .map(|t| {
                    let mut state = t.state;
                    state.pos_start_fp = 0;
                    state.pay_start_fp = 0;
                    (t.bytes.clone(), state)
                })
                .collect();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn trie_reader_recovers_entries() {
        let mut trie = TrieBuilder::new(
            b"a",
            TrieOutput {
                fp: 10,
                has_terms: true,
                floor_data: None,
            },
        );
        trie.append(&TrieBuilder::new(
            b"b",
            TrieOutput {
                fp: 20,
                has_terms: false,
                floor_data: Some(vec![1, 2, 3]),
            },
        ));
        trie.append(&TrieBuilder::new(
            b"cd",
            TrieOutput {
                fp: 30,
                has_terms: true,
                floor_data: None,
            },
        ));

        let mut index = Vec::new();
        let root_fp = trie.save(&mut index, 0);
        let reader = TrieReader::new(&index, root_fp);

        let mut got = Vec::new();
        collect(&reader, reader.root(), &mut Vec::new(), &mut got);
        let mut expected: Vec<(Vec<u8>, u64, bool)> = trie
            .entries()
            .into_iter()
            .map(|(key, out)| (key, out.fp, out.has_terms))
            .collect();
        expected.sort_by(|a, b| a.0.cmp(&b.0));
        got.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(got, expected);

        let b_node = reader.lookup_child(b'b', reader.root()).unwrap();
        assert_eq!(&reader.floor_data(&b_node).unwrap()[..3], &[1u8, 2, 3][..]);
    }

    #[test]
    fn read_field_recovers_terms_and_states() {
        for with_positions in [false, true] {
            for (vocab, docs) in [(&vocab_ab()[..], 260i32), (&vocab_floor()[..], 300)] {
                let postings = corpus_from(vocab, docs, with_positions);
                let files = lucene104_postings::write_all(
                    std::slice::from_ref(&postings),
                    [63, 63, 63],
                    &BTreeMap::new(),
                )
                .unwrap();
                let expected = field_terms(&postings, &files.terms[&0], docs);
                let terms = write_terms(std::slice::from_ref(&expected), [55, 56, 55]).unwrap();
                let root_block_fp = terms.fields[0].root_block_fp;
                let got =
                    read_field(&terms.tim, expected.index_options, false, root_block_fp).unwrap();
                let write_positions = expected
                    .index_options
                    .subsumes(IndexOptions::DocsAndFreqsAndPositions);
                let want: Vec<(Vec<u8>, TermState)> = expected
                    .terms
                    .iter()
                    .map(|t| {
                        let mut state = t.state;
                        if !write_positions {
                            state.pos_start_fp = 0;
                        }
                        if !write_positions || !postings.has_payloads {
                            state.pay_start_fp = 0;
                        }
                        (t.bytes.clone(), state)
                    })
                    .collect();
                assert_eq!(got, want);
            }
        }
    }

    #[test]
    fn seek_exact_matches_read_field() {
        for with_positions in [false, true] {
            for (vocab, docs) in [(&vocab_ab()[..], 260i32), (&vocab_floor()[..], 300)] {
                let postings = corpus_from(vocab, docs, with_positions);
                let files = lucene104_postings::write_all(
                    std::slice::from_ref(&postings),
                    [63, 63, 63],
                    &BTreeMap::new(),
                )
                .unwrap();
                let expected = field_terms(&postings, &files.terms[&0], docs);
                let terms = write_terms(std::slice::from_ref(&expected), [55, 56, 55]).unwrap();
                let root_fp = terms.fields[0].root_fp;
                let write_positions = expected
                    .index_options
                    .subsumes(IndexOptions::DocsAndFreqsAndPositions);

                // Every term is found, with the same state the full scan reads.
                let scanned = read_field(
                    &terms.tim,
                    expected.index_options,
                    false,
                    terms.fields[0].root_block_fp,
                )
                .unwrap();
                for (term, want) in &scanned {
                    let mut want = *want;
                    if !write_positions {
                        want.pos_start_fp = 0;
                        want.pay_start_fp = 0;
                    }
                    let found = seek_exact(
                        &terms.tim,
                        55,
                        &terms.tip,
                        root_fp,
                        expected.index_options,
                        false,
                        term,
                    )
                    .unwrap();
                    assert_eq!(found, Some(want), "term {term:?}");
                }

                // A term that is not indexed is not found.
                let missing: &[u8] = if docs == 260 { b"zz" } else { b"a999" };
                assert_eq!(
                    seek_exact(
                        &terms.tim,
                        55,
                        &terms.tip,
                        root_fp,
                        expected.index_options,
                        false,
                        missing,
                    )
                    .unwrap(),
                    None,
                    "missing {missing:?}"
                );
            }
        }
    }

    #[test]
    fn block_tree_reader_lookup_matches_field_terms() {
        for with_positions in [false, true] {
            for (vocab, docs) in [(&vocab_ab()[..], 260i32), (&vocab_floor()[..], 300)] {
                let postings = corpus_from(vocab, docs, with_positions);
                let files = lucene104_postings::write_all(
                    std::slice::from_ref(&postings),
                    [63, 63, 63],
                    &BTreeMap::new(),
                )
                .unwrap();
                let expected = field_terms(&postings, &files.terms[&0], docs);
                let terms = write_terms(std::slice::from_ref(&expected), [55, 56, 55]).unwrap();

                let mut options = BTreeMap::new();
                options.insert(
                    0,
                    FieldOptions {
                        index_options: expected.index_options,
                        has_payloads: false,
                    },
                );
                let reader = BlockTreeTermsReader::open(
                    terms.tim.clone(),
                    55,
                    terms.tip.clone(),
                    56,
                    &terms.tmd,
                    options,
                )
                .unwrap();

                assert_eq!(reader.num_terms(0), Some(vocab.len() as u64));
                assert_eq!(
                    reader.term_range(0),
                    Some((
                        vocab.first().unwrap().as_bytes(),
                        vocab.last().unwrap().as_bytes()
                    ))
                );

                // Full iteration recovers every term, in order, with the same
                // state the caller supplied.
                let all = reader.terms(0).unwrap();
                let write_positions = expected
                    .index_options
                    .subsumes(IndexOptions::DocsAndFreqsAndPositions);
                let want: Vec<(Vec<u8>, TermState)> = expected
                    .terms
                    .iter()
                    .map(|t| {
                        let mut state = t.state;
                        if !write_positions {
                            state.pos_start_fp = 0;
                        }
                        if !write_positions || !postings.has_payloads {
                            state.pay_start_fp = 0;
                        }
                        (t.bytes.clone(), state)
                    })
                    .collect();
                assert_eq!(all, want);

                // Point lookups match too, and absent terms return `None`.
                for (term, state) in &want {
                    let key = std::str::from_utf8(term).unwrap();
                    assert_eq!(reader.term_info(0, key), Some(*state), "{term:?}");
                }
                assert_eq!(reader.term_info(0, "not-a-term"), None);
                assert_eq!(reader.num_terms(7), None);

                // The enumerator walks the same terms and supports `seek_ceil`.
                let mut iter = reader.terms_enum(0).unwrap();
                for (term, state) in &want {
                    let (got_term, got_state) = iter.next().unwrap().unwrap();
                    assert_eq!(got_term.as_bytes(), term.as_slice());
                    assert_eq!(got_state, *state);
                }
                assert!(iter.next().unwrap().is_none());

                let first = String::from_utf8(want.first().unwrap().0.clone()).unwrap();
                let mut iter = reader.terms_enum(0).unwrap();
                let (got, _) = iter.seek_ceil(&first).unwrap().unwrap();
                assert_eq!(got, first);
                assert!(reader.terms_enum(7).is_none());
            }
        }
    }

    /// Depth-first collects every non-empty entry from a trie.
    fn collect(
        reader: &TrieReader<'_>,
        node: &TrieNode,
        prefix: &mut Vec<u8>,
        out: &mut Vec<(Vec<u8>, u64, bool)>,
    ) {
        if let Some(fp) = node.output_fp {
            out.push((prefix.clone(), fp, node.has_terms));
        }
        for label in 0..=255u8 {
            if let Some(child) = reader.lookup_child(label, node) {
                prefix.push(label);
                collect(reader, &child, prefix, out);
                prefix.pop();
            }
        }
    }
}

/// Reads a little-endian `u64` at `fp`.
fn read_long_le(data: &[u8], fp: usize) -> u64 {
    let mut value = 0u64;
    for i in 0..8 {
        value |= u64::from(data[fp + i]) << (8 * i);
    }
    value
}

/// The masks for reading 1..=8 little-endian bytes.
const BYTES_MINUS_1_MASK: [u64; 8] = [
    0xFF,
    0xFFFF,
    0xFFFFFF,
    0xFFFFFFFF,
    0xFFFFFFFFFF,
    0xFFFFFFFFFFFF,
    0xFFFFFFFFFFFFFF,
    0xFFFFFFFFFFFFFFFF,
];

/// A node in the terms-index trie.
///
/// Matches `org.apache.lucene.codecs.lucene103.blocktree.TrieReader.Node`.
#[derive(Clone, Debug, Default)]
pub struct TrieNode {
    sign: u32,
    fp: u64,
    child_delta_fp: u64,
    strategy_fp: u64,
    child_save_strategy: u32,
    strategy_bytes: usize,
    children_delta_fp_bytes: usize,
    min_children_label: u8,
    /// The label that led to this node from its parent.
    pub label: u8,
    /// The `.tim` pointer of the block this node points at, if any.
    pub output_fp: Option<u64>,
    /// Whether the pointed-at block contains terms (not only sub-blocks).
    pub has_terms: bool,
    floor_data_fp: Option<u64>,
}

/// Navigates the terms-index trie stored in `.tip`.
///
/// Matches `org.apache.lucene.codecs.lucene103.blocktree.TrieReader`.
pub struct TrieReader<'a> {
    data: &'a [u8],
    root: TrieNode,
}

impl<'a> TrieReader<'a> {
    /// Loads the trie rooted at `root_fp` within `data`.
    pub fn new(data: &'a [u8], root_fp: u64) -> Self {
        let mut reader = TrieReader {
            data,
            root: TrieNode::default(),
        };
        let root = reader.load(root_fp as usize);
        reader.root = root;
        reader
    }

    /// The root node.
    pub fn root(&self) -> &TrieNode {
        &self.root
    }

    /// The floor data bytes of a node, if it has any.
    pub fn floor_data(&self, node: &TrieNode) -> Option<&'a [u8]> {
        node.floor_data_fp.map(|fp| &self.data[fp as usize..])
    }

    /// Loads the node at `fp`.
    fn load(&self, fp: usize) -> TrieNode {
        let term_flags_long = read_long_le(self.data, fp);
        let term_flags = term_flags_long as u32;
        let sign = term_flags & 0x03;
        let mut node = TrieNode {
            sign,
            fp: fp as u64,
            ..Default::default()
        };
        match sign {
            0 => self.load_leaf_node(fp, term_flags, term_flags_long, &mut node),
            3 => self.load_multi_children_node(fp, term_flags, term_flags_long, &mut node),
            _ => self.load_single_child_node(fp, term_flags, term_flags_long, &mut node),
        }
        node
    }

    fn load_leaf_node(&self, fp: usize, term: u32, term_long: u64, node: &mut TrieNode) {
        let fp_bytes_minus_1 = ((term >> 2) & 0x07) as usize;
        node.output_fp = Some(if fp_bytes_minus_1 <= 6 {
            (term_long >> 8) & BYTES_MINUS_1_MASK[fp_bytes_minus_1]
        } else {
            read_long_le(self.data, fp + 1)
        });
        node.has_terms = (term & (1 << 5)) != 0;
        node.floor_data_fp = if (term & (1 << 6)) != 0 {
            Some((fp + 2 + fp_bytes_minus_1) as u64)
        } else {
            None
        };
    }

    fn load_single_child_node(&self, fp: usize, term: u32, term_long: u64, node: &mut TrieNode) {
        let child_delta_fp_bytes_minus_1 = ((term >> 2) & 0x07) as usize;
        let l = if child_delta_fp_bytes_minus_1 <= 5 {
            term_long >> 16
        } else {
            read_long_le(self.data, fp + 2)
        };
        node.child_delta_fp = l & BYTES_MINUS_1_MASK[child_delta_fp_bytes_minus_1];
        node.min_children_label = ((term >> 8) & 0xFF) as u8;

        if node.sign == 2 {
            node.output_fp = None;
        } else {
            let encoded_output_fp_bytes_minus_1 = ((term >> 5) & 0x07) as usize;
            let offset = fp + child_delta_fp_bytes_minus_1 + 3;
            let encoded_fp = read_long_le(self.data, offset)
                & BYTES_MINUS_1_MASK[encoded_output_fp_bytes_minus_1];
            node.output_fp = Some(encoded_fp >> 2);
            node.has_terms = (encoded_fp & 2) != 0;
            node.floor_data_fp = if (encoded_fp & 1) != 0 {
                Some((offset + encoded_output_fp_bytes_minus_1 + 1) as u64)
            } else {
                None
            };
        }
    }

    fn load_multi_children_node(&self, fp: usize, term: u32, term_long: u64, node: &mut TrieNode) {
        node.children_delta_fp_bytes = (((term >> 2) & 0x07) + 1) as usize;
        node.child_save_strategy = (term >> 9) & 0x03;
        node.strategy_bytes = (((term >> 11) & 0x1F) + 1) as usize;
        node.min_children_label = ((term >> 16) & 0xFF) as u8;

        if (term & 0x20) != 0 {
            let encoded_output_fp_bytes_minus_1 = ((term >> 6) & 0x07) as usize;
            let l = if encoded_output_fp_bytes_minus_1 <= 4 {
                term_long >> 24
            } else {
                read_long_le(self.data, fp + 3)
            };
            let encoded_fp = l & BYTES_MINUS_1_MASK[encoded_output_fp_bytes_minus_1];
            node.output_fp = Some(encoded_fp >> 2);
            node.has_terms = (encoded_fp & 2) != 0;
            if (encoded_fp & 1) != 0 {
                let offset = fp + 4 + encoded_output_fp_bytes_minus_1;
                let children_num = (u64::from(self.data[offset]) & 0xFF) + 1;
                node.strategy_fp = (offset + 1) as u64;
                node.floor_data_fp = Some(
                    node.strategy_fp
                        + node.strategy_bytes as u64
                        + children_num * node.children_delta_fp_bytes as u64,
                );
            } else {
                node.floor_data_fp = None;
                node.strategy_fp = (fp + 4 + encoded_output_fp_bytes_minus_1) as u64;
            }
        } else {
            node.output_fp = None;
            node.strategy_fp = (fp + 3) as u64;
        }
    }

    /// Loads the child reached by `target_label`, or `None` if absent.
    ///
    /// Matches `TrieReader.lookupChild`.
    pub fn lookup_child(&self, target_label: u8, parent: &TrieNode) -> Option<TrieNode> {
        if parent.sign == 0 {
            return None;
        }
        if parent.sign != 3 {
            if target_label != parent.min_children_label {
                return None;
            }
            let mut child = self.load((parent.fp - parent.child_delta_fp) as usize);
            child.label = target_label;
            return Some(child);
        }

        let strategy_bytes_start_fp = parent.strategy_fp;
        let min_label = parent.min_children_label;
        let strategy_bytes = parent.strategy_bytes;

        let position = if target_label == min_label {
            0i64
        } else if target_label > min_label {
            lookup_strategy(
                parent.child_save_strategy,
                target_label,
                self.data,
                strategy_bytes_start_fp,
                strategy_bytes,
                min_label,
            )
        } else {
            -1
        };

        if position < 0 {
            return None;
        }

        let bytes_per_entry = parent.children_delta_fp_bytes;
        let pos = strategy_bytes_start_fp
            + strategy_bytes as u64
            + bytes_per_entry as u64 * position as u64;
        let delta = read_long_le(self.data, pos as usize) & BYTES_MINUS_1_MASK[bytes_per_entry - 1];
        let mut child = self.load((parent.fp - delta) as usize);
        child.label = target_label;
        Some(child)
    }
}

/// Looks up a child's position within a multi-child node's strategy data.
fn lookup_strategy(
    strategy: u32,
    target_label: u8,
    data: &[u8],
    offset: u64,
    strategy_bytes: usize,
    min_label: u8,
) -> i64 {
    match strategy {
        2 => {
            // BITS
            let bit_index = i32::from(target_label) - i32::from(min_label);
            if bit_index >= (strategy_bytes as i32) << 3 {
                return -1;
            }
            let word_index = bit_index >> 6;
            let word_fp = offset + (word_index as u64) * 8;
            let word = read_long_le(data, word_fp as usize);
            let mask = 1u64 << bit_index;
            if (word & mask) == 0 {
                return -1;
            }
            let mut pos = 0i64;
            let mut fp = offset;
            while fp < word_fp {
                pos += read_long_le(data, fp as usize).count_ones() as i64;
                fp += 8;
            }
            pos += (word & (mask - 1)).count_ones() as i64;
            pos
        }
        1 => {
            // ARRAY
            let mut low = 0i64;
            let mut high = strategy_bytes as i64 - 1;
            while low <= high {
                let mid = (low + high) >> 1;
                let mid_label = data[offset as usize + mid as usize];
                if mid_label < target_label {
                    low = mid + 1;
                } else if mid_label > target_label {
                    high = mid - 1;
                } else {
                    return mid + 1;
                }
            }
            -1
        }
        _ => {
            // REVERSE_ARRAY
            let max_label = data[offset as usize];
            if target_label >= max_label {
                return if target_label == max_label {
                    i64::from(max_label) - i64::from(min_label) - strategy_bytes as i64 + 1
                } else {
                    -1
                };
            }
            if strategy_bytes == 1 {
                return i64::from(target_label) - i64::from(min_label);
            }
            let mut low = 0i64;
            let mut high = strategy_bytes as i64 - 2;
            while low <= high {
                let mid = (low + high) >> 1;
                let mid_label = data[offset as usize + 1 + mid as usize];
                if mid_label < target_label {
                    low = mid + 1;
                } else if mid_label > target_label {
                    high = mid - 1;
                } else {
                    return -1;
                }
            }
            i64::from(target_label) - i64::from(min_label) - low
        }
    }
}
