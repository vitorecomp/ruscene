//! The Lucene 10.4 postings format, `Lucene104PostingsFormat`.
//!
//! This is the modern packed-block postings format: each term's postings live in
//! a `.doc` **data** file, with per-position data in `.pos` and payload data in
//! `.pay`. A `.psm` **metadata** file records the global file lengths and the
//! sizes of the largest impact blocks.
//!
//! A term with fewer than [`POSTINGS_BLOCK_SIZE`] documents is stored as one
//! group-varint block (with its non-`1` frequencies trailing as vints). A term
//! with at least that many documents is cut into 256-document blocks: each full
//! block carries its competitive impacts, its position pointers and its doc ids
//! either as frame-of-reference packed deltas or as a bit set, followed by its
//! frequencies as a [`PForUtil`] block. Every 32 blocks a level-1 skip record is
//! written so a reader can jump across 8,192 documents at a time. Position
//! deltas are packed in 256-value [`PForUtil`] blocks with a vint tail.
//!
//! Payloads and offsets in `.pay` are not ported yet and are rejected.

use std::cmp::min;
use std::collections::BTreeMap;

use crate::codecs::postings::{FieldPostings, Posting};
use crate::error::{Error, Result};
use crate::store::{ByteArrayDataOutput, DataOutput};
use crate::util::for_util::{ForUtil, PForUtil};
use crate::util::group_vint::write_group_vints;

/// The number of documents (and positions) in one packed block.
///
/// Matches `Lucene104PostingsFormat.BLOCK_SIZE`.
pub const POSTINGS_BLOCK_SIZE: usize = 256;

/// The number of blocks in one level-1 skip group (`LEVEL1_FACTOR`).
const LEVEL1_FACTOR: usize = 32;

/// The number of documents covered by one level-1 skip record.
const LEVEL1_NUM_DOCS: usize = LEVEL1_FACTOR * POSTINGS_BLOCK_SIZE;

/// The mask that selects the last level-1 block boundary.
const LEVEL1_MASK: usize = LEVEL1_NUM_DOCS - 1;

/// Codec name recorded in the `.doc` header.
pub const DOC_CODEC: &str = "Lucene104PostingsWriterDoc";
/// Codec name recorded in the `.pos` header.
pub const POS_CODEC: &str = "Lucene104PostingsWriterPos";
/// Codec name recorded in the `.pay` header.
pub const PAY_CODEC: &str = "Lucene104PostingsWriterPay";
/// Codec name recorded in the `.psm` header.
pub const META_CODEC: &str = "Lucene104PostingsWriterMeta";
/// Codec name recorded in the shared terms header.
pub const TERMS_CODEC: &str = "Lucene104PostingsWriterTerms";

/// Postings format version.
pub const POSTINGS_VERSION: i32 = 0;

/// Where one term's postings live, and their statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TermPostingsMetadata {
    /// File pointer to the docs enumeration in `.doc`.
    pub doc_start_fp: u64,
    /// File pointer to the positions enumeration in `.pos` (`0` without positions).
    pub pos_start_fp: u64,
    /// File pointer to the payloads enumeration in `.pay` (`0` without payloads).
    pub pay_start_fp: u64,
    /// The number of documents containing the term.
    pub doc_freq: i32,
    /// The total number of occurrences of the term.
    pub total_term_freq: i64,
    /// The document of a single-document term, or `-1`.
    pub singleton_doc_id: i32,
    /// Offset of the last positions block in `.pos`, or `-1`.
    pub last_pos_block_offset: i64,
}

/// The bodies a postings write produces, framing excluded.
#[derive(Clone, Debug, Default)]
pub struct PostingsFiles {
    /// The `.doc` body.
    pub doc: Vec<u8>,
    /// The `.pos` body.
    pub pos: Vec<u8>,
    /// The `.pay` body.
    pub pay: Vec<u8>,
    /// The `.psm` body.
    pub meta: Vec<u8>,
    /// Per-field, per-term postings metadata, keyed by field number then term.
    pub terms: BTreeMap<i32, BTreeMap<String, TermPostingsMetadata>>,
}

/// Encodes `fields` into the `.doc`/`.pos`/`.pay` bodies and the `.psm` body.
///
/// `header_lengths` are the `.doc`, `.pos` and `.pay` index-header lengths, so
/// the metadata can record each file's full length (Lucene records the pointers
/// after the footers are written). `norms` maps a field number to its per-document
/// norm bytes; a field with no entry is treated as having no norms (norm `1`).
pub fn write_all(
    fields: &[FieldPostings],
    header_lengths: [u64; 3],
    write_freqs: bool,
    norms: &BTreeMap<i32, Vec<u8>>,
) -> Result<PostingsFiles> {
    let mut writer = PostingsWriter::new(write_freqs);
    let mut terms = BTreeMap::new();
    for field in fields {
        if field.has_payloads {
            return Err(Error::Other(
                "Lucene104 postings payloads are not implemented yet".to_string(),
            ));
        }
        let field_terms = writer.write_field(field, norms)?;
        terms.insert(field.field_number, field_terms);
    }

    let footer = crate::codecs::codec_util::footer_length();
    let has_positions = fields.iter().any(|field| field.has_positions);
    let mut meta = ByteArrayDataOutput::new();
    meta.write_int(writer.stats.max_num_level0 as i32)?;
    meta.write_int(writer.stats.max_bytes_level0 as i32)?;
    meta.write_int(writer.stats.max_num_level1 as i32)?;
    meta.write_int(writer.stats.max_bytes_level1 as i32)?;
    meta.write_long((header_lengths[0] + writer.doc.len() as u64 + footer) as i64)?;
    if has_positions {
        meta.write_long((header_lengths[1] + writer.pos.len() as u64 + footer) as i64)?;
    }
    Ok(PostingsFiles {
        doc: writer.doc.into_bytes(),
        pos: writer.pos.into_bytes(),
        pay: writer.pay.into_bytes(),
        meta: meta.into_bytes(),
        terms,
    })
}

/// The largest impact blocks the writer produced, for the `.psm` trailer.
#[derive(Clone, Copy, Debug, Default)]
struct ImpactStats {
    max_num_level0: usize,
    max_bytes_level0: usize,
    max_num_level1: usize,
    max_bytes_level1: usize,
}

/// One competitive `(freq, norm)` impact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Impact {
    freq: i32,
    norm: i64,
}

/// Accumulates the competitive `(freq, norm)` pairs of a block.
///
/// Matches `org.apache.lucene.codecs.CompetitiveImpactAccumulator` for byte
/// norms, which is all ruscene stores: every norm indexes one of 256 slots.
#[derive(Clone)]
struct ImpactAccumulator {
    max_freqs: [i32; 256],
}

impl Default for ImpactAccumulator {
    fn default() -> Self {
        ImpactAccumulator {
            max_freqs: [0; 256],
        }
    }
}

impl ImpactAccumulator {
    fn clear(&mut self) {
        self.max_freqs = [0; 256];
    }

    /// Records a `(freq, norm)` pair, keeping the greatest frequency per norm.
    fn add(&mut self, freq: i32, norm: i64) {
        debug_assert!((-128..=127).contains(&norm));
        let index = (norm as i8) as u8 as usize;
        self.max_freqs[index] = self.max_freqs[index].max(freq);
    }

    /// Merges `other` into `self`.
    fn add_all(&mut self, other: &ImpactAccumulator) {
        for (slot, &freq) in self.max_freqs.iter_mut().zip(&other.max_freqs) {
            *slot = (*slot).max(freq);
        }
    }

    /// The competitive pairs, ordered by increasing frequency and unsigned norm.
    fn competitive(&self) -> Vec<Impact> {
        let mut impacts = Vec::new();
        let mut max_freq_for_lower_norms = 0;
        for (i, &freq) in self.max_freqs.iter().enumerate() {
            if freq > max_freq_for_lower_norms {
                impacts.push(Impact {
                    freq,
                    norm: (i as u8 as i8) as i64,
                });
                max_freq_for_lower_norms = freq;
            }
        }
        impacts
    }
}

/// The number of bits needed to store `value`.
fn bits_required(value: i32) -> i32 {
    if value == 0 {
        0
    } else {
        (32 - (value as u32).leading_zeros()) as i32
    }
}

/// Writes a vint that fits in two bytes whenever it needs at most 15 bits.
fn write_vint15(out: &mut ByteArrayDataOutput, value: i32) -> Result<()> {
    write_vlong15(out, value as i64)
}

/// Writes a vlong that fits in two bytes whenever it needs at most 15 bits.
fn write_vlong15(out: &mut ByteArrayDataOutput, value: i64) -> Result<()> {
    debug_assert!(value >= 0);
    if (value & !0x7FFF) == 0 {
        out.write_short(value as i16)
    } else {
        out.write_short((0x8000 | (value & 0x7FFF)) as i16)?;
        out.write_vlong(value >> 15)
    }
}

/// Writes the competitive impacts, delta-encoding frequency and norm.
fn write_impacts(impacts: &[Impact], out: &mut ByteArrayDataOutput) -> Result<()> {
    let mut previous_freq = 0i32;
    let mut previous_norm = 0i64;
    for impact in impacts {
        let freq_delta = impact.freq - previous_freq - 1;
        let norm_delta = impact.norm - previous_norm - 1;
        if norm_delta == 0 {
            out.write_vint(freq_delta << 1)?;
        } else {
            out.write_vint((freq_delta << 1) | 1)?;
            out.write_zlong(norm_delta)?;
        }
        previous_freq = impact.freq;
        previous_norm = impact.norm;
    }
    Ok(())
}

/// Writes a `< BLOCK_SIZE` document block: group-varint doc deltas folded with a
/// single-bit frequency, then the non-`1` frequencies as vints.
fn write_vint_block(
    num: usize,
    doc_deltas: &[i32; POSTINGS_BLOCK_SIZE],
    freqs: &[i32; POSTINGS_BLOCK_SIZE],
    write_freqs: bool,
    out: &mut ByteArrayDataOutput,
) -> Result<()> {
    let mut folded = [0i32; POSTINGS_BLOCK_SIZE];
    for i in 0..num {
        folded[i] = if write_freqs {
            (doc_deltas[i] << 1) | i32::from(freqs[i] == 1)
        } else {
            doc_deltas[i]
        };
    }
    write_group_vints(out, &folded[..num], num)?;
    if write_freqs {
        for &freq in &freqs[..num] {
            if freq != 1 {
                out.write_vint(freq)?;
            }
        }
    }
    Ok(())
}

/// Streams terms into the shared `.doc`/`.pos`/`.pay` bodies, block by block.
struct PostingsWriter {
    doc: ByteArrayDataOutput,
    pos: ByteArrayDataOutput,
    pay: ByteArrayDataOutput,
    stats: ImpactStats,
    write_freqs: bool,

    doc_deltas: [i32; POSTINGS_BLOCK_SIZE],
    freqs: [i32; POSTINGS_BLOCK_SIZE],
    doc_buffer_upto: usize,
    doc_count: usize,
    last_doc_id: i32,

    pos_deltas: [i32; POSTINGS_BLOCK_SIZE],
    pos_buffer_upto: usize,
    last_position: i32,

    level0_output: ByteArrayDataOutput,
    level1_output: ByteArrayDataOutput,
    scratch: ByteArrayDataOutput,
    level0_last_doc_id: i32,
    level1_last_doc_id: i32,
    level0_last_pos_fp: u64,
    level1_last_pos_fp: u64,

    level0_acc: ImpactAccumulator,
    level1_acc: ImpactAccumulator,
    for_util: ForUtil,
    pfor_util: PForUtil,
    has_positions: bool,
}

impl PostingsWriter {
    fn new(write_freqs: bool) -> Self {
        PostingsWriter {
            doc: ByteArrayDataOutput::new(),
            pos: ByteArrayDataOutput::new(),
            pay: ByteArrayDataOutput::new(),
            stats: ImpactStats::default(),
            write_freqs,
            doc_deltas: [0; POSTINGS_BLOCK_SIZE],
            freqs: [0; POSTINGS_BLOCK_SIZE],
            doc_buffer_upto: 0,
            doc_count: 0,
            last_doc_id: -1,
            pos_deltas: [0; POSTINGS_BLOCK_SIZE],
            pos_buffer_upto: 0,
            last_position: 0,
            level0_output: ByteArrayDataOutput::new(),
            level1_output: ByteArrayDataOutput::new(),
            scratch: ByteArrayDataOutput::new(),
            level0_last_doc_id: -1,
            level1_last_doc_id: -1,
            level0_last_pos_fp: 0,
            level1_last_pos_fp: 0,
            level0_acc: ImpactAccumulator::default(),
            level1_acc: ImpactAccumulator::default(),
            for_util: ForUtil::new(),
            pfor_util: PForUtil::new(),
            has_positions: false,
        }
    }

    /// Writes one field's terms, appending to the shared data files.
    fn write_field(
        &mut self,
        field: &FieldPostings,
        norms: &BTreeMap<i32, Vec<u8>>,
    ) -> Result<BTreeMap<String, TermPostingsMetadata>> {
        self.has_positions = field.has_positions;
        let field_norms = norms.get(&field.field_number).map(Vec::as_slice);
        let mut terms = BTreeMap::new();
        for (term, postings) in &field.terms {
            let metadata = self.write_term(term, postings, field_norms)?;
            terms.insert(term.clone(), metadata);
        }
        Ok(terms)
    }

    /// Writes one term's postings, returning its metadata.
    fn write_term(
        &mut self,
        term: &str,
        postings: &[Posting],
        field_norms: Option<&[u8]>,
    ) -> Result<TermPostingsMetadata> {
        let doc_start_fp = self.doc.len() as u64;
        let pos_start_fp = self.pos.len() as u64;
        let pay_start_fp = self.pay.len() as u64;

        let mut total_term_freq = 0i64;
        let mut previous_doc = -1i32;
        for posting in postings {
            if posting.doc <= previous_doc {
                return Err(Error::illegal_argument(format!(
                    "postings for {term:?} are not in ascending doc order: {} after {}",
                    posting.doc, previous_doc
                )));
            }
            previous_doc = posting.doc;
            if self.has_positions && posting.positions.len() != posting.freq as usize {
                return Err(Error::illegal_argument(format!(
                    "postings for {term:?} have {} positions but a frequency of {}",
                    posting.positions.len(),
                    posting.freq
                )));
            }
            if self.has_positions {
                total_term_freq += posting.positions.len() as i64;
            } else if self.write_freqs {
                total_term_freq += posting.freq as i64;
            }
        }

        // Reset the per-term state, matching `Lucene104PostingsWriter.startTerm`.
        self.doc_buffer_upto = 0;
        self.doc_count = 0;
        self.last_doc_id = -1;
        self.pos_buffer_upto = 0;
        self.last_position = 0;
        self.level0_last_doc_id = -1;
        self.level1_last_doc_id = -1;
        self.level0_last_pos_fp = pos_start_fp;
        self.level1_last_pos_fp = pos_start_fp;
        self.level0_output.reset();
        self.level1_output.reset();
        self.level0_acc.clear();
        self.level1_acc.clear();

        if postings.len() == 1 {
            // A single-document term stores its doc id in the dictionary, but
            // its positions still go to `.pos`.
            let posting = &postings[0];
            self.last_position = 0;
            if self.has_positions {
                self.write_positions(&posting.positions)?;
            }
            let mut last_pos_block_offset = -1i64;
            if self.has_positions {
                if total_term_freq > POSTINGS_BLOCK_SIZE as i64 {
                    last_pos_block_offset = (self.pos.len() as u64 - pos_start_fp) as i64;
                }
                for &delta in &self.pos_deltas[..self.pos_buffer_upto] {
                    self.pos.write_vint(delta)?;
                }
            }
            return Ok(TermPostingsMetadata {
                doc_start_fp,
                pos_start_fp,
                pay_start_fp,
                doc_freq: 1,
                total_term_freq,
                singleton_doc_id: posting.doc,
                last_pos_block_offset,
            });
        }

        for posting in postings {
            if self.doc_buffer_upto == POSTINGS_BLOCK_SIZE {
                self.flush_doc_block(false)?;
                self.doc_buffer_upto = 0;
            }

            let delta = posting.doc - self.last_doc_id;
            self.doc_deltas[self.doc_buffer_upto] = delta;
            if self.write_freqs {
                self.freqs[self.doc_buffer_upto] = posting.freq;
                let norm = match field_norms {
                    Some(norms) => norms
                        .get(posting.doc as usize)
                        .copied()
                        .map_or(1, |b| (b as i8) as i64),
                    None => 1,
                };
                self.level0_acc.add(posting.freq, norm);
            }

            self.last_position = 0;
            if self.has_positions {
                self.write_positions(&posting.positions)?;
            }

            self.doc_buffer_upto += 1;
            self.doc_count += 1;
            self.last_doc_id = posting.doc;
        }

        self.flush_doc_block(true)?;

        let mut last_pos_block_offset = -1i64;
        if self.has_positions {
            if total_term_freq > POSTINGS_BLOCK_SIZE as i64 {
                last_pos_block_offset = (self.pos.len() as u64 - pos_start_fp) as i64;
            }
            for &delta in &self.pos_deltas[..self.pos_buffer_upto] {
                self.pos.write_vint(delta)?;
            }
        }

        Ok(TermPostingsMetadata {
            doc_start_fp,
            pos_start_fp,
            pay_start_fp,
            doc_freq: postings.len() as i32,
            total_term_freq,
            singleton_doc_id: -1,
            last_pos_block_offset,
        })
    }

    /// Appends one document's position deltas, flushing full position blocks.
    fn write_positions(&mut self, positions: &[i32]) -> Result<()> {
        for &position in positions {
            self.pos_deltas[self.pos_buffer_upto] = position - self.last_position;
            self.last_position = position;
            self.pos_buffer_upto += 1;
            if self.pos_buffer_upto == POSTINGS_BLOCK_SIZE {
                let mut encoded = Vec::new();
                self.pfor_util.encode(&mut self.pos_deltas, &mut encoded);
                self.pos.write_bytes(&encoded)?;
                self.pos_buffer_upto = 0;
            }
        }
        Ok(())
    }

    /// Flushes the buffered doc block, matching `flushDocBlock`.
    fn flush_doc_block(&mut self, finish_term: bool) -> Result<()> {
        debug_assert!(self.doc_buffer_upto != 0);

        if self.doc_buffer_upto < POSTINGS_BLOCK_SIZE {
            debug_assert!(finish_term);
            write_vint_block(
                self.doc_buffer_upto,
                &self.doc_deltas,
                &self.freqs,
                self.write_freqs,
                &mut self.level0_output,
            )?;
        } else {
            if self.write_freqs {
                let impacts = self.level0_acc.competitive();
                self.stats.max_num_level0 = self.stats.max_num_level0.max(impacts.len());
                self.scratch.reset();
                write_impacts(&impacts, &mut self.scratch)?;
                self.stats.max_bytes_level0 = self.stats.max_bytes_level0.max(self.scratch.len());
                self.level0_output.write_vlong(self.scratch.len() as i64)?;
                self.level0_output.write_bytes(self.scratch.as_slice())?;
                if self.has_positions {
                    self.level0_output
                        .write_vlong((self.pos.len() as u64 - self.level0_last_pos_fp) as i64)?;
                    self.level0_output.write_byte(self.pos_buffer_upto as u8)?;
                    self.level0_last_pos_fp = self.pos.len() as u64;
                }
            }

            let mut num_skip_bytes = self.level0_output.len() as i64;
            let mut or = 0i32;
            for &delta in &self.doc_deltas {
                or |= delta;
            }
            let bits_per_value = bits_required(or);
            let doc_range = self.last_doc_id - self.level0_last_doc_id;
            if doc_range == POSTINGS_BLOCK_SIZE as i32 {
                self.level0_output.write_byte(0)?;
            } else if min(32, bits_per_value + 1) * POSTINGS_BLOCK_SIZE as i32 <= doc_range {
                self.level0_output.write_byte(bits_per_value as u8)?;
                let mut encoded = Vec::new();
                self.for_util
                    .encode(&mut self.doc_deltas, bits_per_value as u32, &mut encoded);
                self.level0_output.write_bytes(&encoded)?;
            } else {
                let num_bit_set_longs = (doc_range as usize).div_ceil(64);
                self.level0_output
                    .write_byte((-(num_bit_set_longs as i32)) as u8)?;
                let mut longs = vec![0i64; num_bit_set_longs];
                let mut doc = -1i32;
                for &delta in &self.doc_deltas {
                    doc += delta;
                    longs[doc as usize / 64] |= 1i64 << (doc % 64);
                }
                for &word in &longs {
                    self.level0_output.write_long(word)?;
                }
            }
            if self.write_freqs {
                let mut encoded = Vec::new();
                self.pfor_util.encode(&mut self.freqs, &mut encoded);
                self.level0_output.write_bytes(&encoded)?;
            }

            self.scratch.reset();
            write_vint15(
                &mut self.scratch,
                self.last_doc_id - self.level0_last_doc_id,
            )?;
            write_vlong15(&mut self.scratch, self.level0_output.len() as i64)?;
            num_skip_bytes += self.scratch.len() as i64;
            self.level1_output.write_vlong(num_skip_bytes)?;
            self.level1_output.write_bytes(self.scratch.as_slice())?;
        }

        self.level1_output
            .write_bytes(self.level0_output.as_slice())?;
        self.level0_output.reset();
        self.level0_last_doc_id = self.last_doc_id;
        if self.write_freqs {
            let acc = std::mem::take(&mut self.level0_acc);
            self.level1_acc.add_all(&acc);
        }

        if (self.doc_count & LEVEL1_MASK) == 0 {
            self.write_level1_skip_data()?;
            self.level1_last_doc_id = self.last_doc_id;
            self.level1_acc.clear();
        } else if finish_term {
            let bytes = std::mem::take(&mut self.level1_output).into_bytes();
            self.doc.write_bytes(&bytes)?;
            self.level1_acc.clear();
        }
        Ok(())
    }

    /// Writes the level-1 skip record that precedes a group of 32 blocks.
    fn write_level1_skip_data(&mut self) -> Result<()> {
        self.doc
            .write_vint(self.last_doc_id - self.level1_last_doc_id)?;
        if self.write_freqs {
            let impacts = self.level1_acc.competitive();
            self.stats.max_num_level1 = self.stats.max_num_level1.max(impacts.len());
            self.scratch.reset();
            write_impacts(&impacts, &mut self.scratch)?;
            let num_impact_bytes = self.scratch.len();
            self.stats.max_bytes_level1 = self.stats.max_bytes_level1.max(num_impact_bytes);
            if self.has_positions {
                self.scratch
                    .write_vlong((self.pos.len() as u64 - self.level1_last_pos_fp) as i64)?;
                self.scratch.write_byte(self.pos_buffer_upto as u8)?;
                self.level1_last_pos_fp = self.pos.len() as u64;
            }
            let level1_len = 2 * 2 + self.scratch.len() + self.level1_output.len();
            self.doc.write_vlong(level1_len as i64)?;
            self.doc.write_short((self.scratch.len() + 2) as i16)?;
            self.doc.write_short(num_impact_bytes as i16)?;
            self.doc.write_bytes(self.scratch.as_slice())?;
        } else {
            self.doc.write_vlong(self.level1_output.len() as i64)?;
        }
        let bytes = std::mem::take(&mut self.level1_output).into_bytes();
        self.doc.write_bytes(&bytes)?;
        Ok(())
    }
}

/// A cursor over a postings byte slice.
struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Cursor { data, pos }
    }

    fn byte(&mut self) -> Result<u8> {
        let byte = *self
            .data
            .get(self.pos)
            .ok_or_else(|| Error::corrupt("postings: unexpected end of input"))?;
        self.pos += 1;
        Ok(byte)
    }

    fn short(&mut self) -> Result<u16> {
        Ok(u16::from(self.byte()?) | (u16::from(self.byte()?) << 8))
    }

    fn long(&mut self) -> Result<u64> {
        let mut value = 0u64;
        for shift in 0..8 {
            value |= u64::from(self.byte()?) << (8 * shift);
        }
        Ok(value)
    }

    fn vlong(&mut self) -> Result<u64> {
        let mut value = 0u64;
        let mut shift = 0;
        loop {
            let byte = self.byte()?;
            value |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
            shift += 7;
        }
    }

    fn vint(&mut self) -> Result<i32> {
        Ok(self.vlong()? as i32)
    }

    fn vint15(&mut self) -> Result<i32> {
        let short = self.short()?;
        if short & 0x8000 == 0 {
            Ok(i32::from(short))
        } else {
            Ok(i32::from(short & 0x7FFF) | ((self.vlong()? as i32) << 15))
        }
    }

    fn vlong15(&mut self) -> Result<u64> {
        let short = self.short()?;
        if short & 0x8000 == 0 {
            Ok(u64::from(short))
        } else {
            Ok(u64::from(short & 0x7FFF) | (self.vlong()? << 15))
        }
    }
}

/// Decodes one term's postings from the `.doc` and `.pos` bodies.
///
/// This is the sequential counterpart of the writer: it walks the blocks and the
/// level-1 skip records in order, and replays the packed position stream. It does
/// not implement Lucene's skip-list accelerations.
pub fn read_term(
    metadata: &TermPostingsMetadata,
    has_positions: bool,
    write_freqs: bool,
    doc: &[u8],
    pos: &[u8],
) -> Result<Vec<Posting>> {
    if metadata.doc_freq <= 0 {
        return Ok(Vec::new());
    }

    let mut postings = Vec::with_capacity(metadata.doc_freq as usize);
    if metadata.doc_freq == 1 {
        postings.push(Posting {
            doc: metadata.singleton_doc_id,
            freq: metadata.total_term_freq as i32,
            positions: Vec::new(),
            payloads: Vec::new(),
        });
    } else {
        let mut decoder = TermDecoder {
            cur: Cursor::new(doc, metadata.doc_start_fp as usize),
            for_util: ForUtil::new(),
            pfor_util: PForUtil::new(),
            doc_buffer: [0i32; POSTINGS_BLOCK_SIZE],
            freq_buffer: [0i32; POSTINGS_BLOCK_SIZE],
            previous_doc: -1,
            write_freqs,
            has_positions,
            postings: Vec::with_capacity(metadata.doc_freq as usize),
        };
        let mut remaining = metadata.doc_freq as usize;
        while remaining > 0 {
            if remaining >= LEVEL1_NUM_DOCS {
                decoder.level1_skip()?;
                for _ in 0..LEVEL1_FACTOR {
                    decoder.full_block()?;
                    remaining -= POSTINGS_BLOCK_SIZE;
                }
            } else {
                while remaining >= POSTINGS_BLOCK_SIZE {
                    decoder.full_block()?;
                    remaining -= POSTINGS_BLOCK_SIZE;
                }
                if remaining > 0 {
                    decoder.vint_block(remaining)?;
                    remaining = 0;
                }
            }
        }
        postings = decoder.postings;
    }

    if has_positions {
        decode_positions(metadata, pos, &mut postings)?;
    }
    Ok(postings)
}

/// Streams one term's doc/freq pairs out of `.doc`.
struct TermDecoder<'a> {
    cur: Cursor<'a>,
    for_util: ForUtil,
    pfor_util: PForUtil,
    doc_buffer: [i32; POSTINGS_BLOCK_SIZE],
    freq_buffer: [i32; POSTINGS_BLOCK_SIZE],
    previous_doc: i32,
    write_freqs: bool,
    has_positions: bool,
    postings: Vec<Posting>,
}

impl TermDecoder<'_> {
    /// Consumes a level-1 skip record that precedes a group of 32 blocks.
    fn level1_skip(&mut self) -> Result<()> {
        let _doc_delta = self.cur.vint()?;
        let _group_len = self.cur.vlong()?;
        if self.write_freqs {
            let _skip1_end = i64::from(self.cur.short()?) + self.cur.pos as i64;
            let num_impact_bytes = self.cur.short()? as usize;
            self.cur.pos += num_impact_bytes;
            if self.has_positions {
                let _pos_delta = self.cur.vlong()?;
                let _pos_upto = self.cur.byte()?;
            }
        }
        Ok(())
    }

    /// Decodes one 256-document block.
    fn full_block(&mut self) -> Result<()> {
        let _num_skip_bytes = self.cur.vlong()?;
        let doc_delta = self.cur.vint15()?;
        let block_last = self.previous_doc + doc_delta;
        let _block_len = self.cur.vlong15()?;
        if self.write_freqs {
            let num_impact_bytes = self.cur.vint()? as usize;
            self.cur.pos += num_impact_bytes;
            if self.has_positions {
                let _pos_delta = self.cur.vlong()?;
                let _pos_upto = self.cur.byte()?;
            }
        }
        self.decode_doc_encoding()?;
        if self.write_freqs {
            let data = self.cur.data;
            self.pfor_util
                .decode(data, &mut self.cur.pos, &mut self.freq_buffer);
        }
        for i in 0..POSTINGS_BLOCK_SIZE {
            let freq = if self.write_freqs {
                self.freq_buffer[i]
            } else {
                1
            };
            self.postings.push(Posting {
                doc: self.doc_buffer[i],
                freq,
                positions: Vec::new(),
                payloads: Vec::new(),
            });
        }
        debug_assert_eq!(self.doc_buffer[POSTINGS_BLOCK_SIZE - 1], block_last);
        self.previous_doc = block_last;
        Ok(())
    }

    /// Decodes a `< 256` document group-varint block.
    fn vint_block(&mut self, num: usize) -> Result<()> {
        read_group_vints(self.cur.data, &mut self.cur.pos, &mut self.doc_buffer, num);
        for i in 0..num {
            if self.write_freqs {
                let folded = self.doc_buffer[i];
                let mut freq = folded & 1;
                self.doc_buffer[i] = folded >> 1;
                if freq == 0 {
                    freq = self.cur.vint()?;
                }
                self.freq_buffer[i] = freq;
            }
        }
        let mut doc = self.previous_doc;
        for slot in self.doc_buffer.iter_mut().take(num) {
            doc += *slot;
            *slot = doc;
        }
        self.previous_doc = self.doc_buffer[num - 1];
        for i in 0..num {
            let freq = if self.write_freqs {
                self.freq_buffer[i]
            } else {
                1
            };
            self.postings.push(Posting {
                doc: self.doc_buffer[i],
                freq,
                positions: Vec::new(),
                payloads: Vec::new(),
            });
        }
        Ok(())
    }

    /// Decodes the 256 doc ids of a full block from their packed form.
    fn decode_doc_encoding(&mut self) -> Result<()> {
        let selector = self.cur.byte()? as i8;
        let data = self.cur.data;
        if selector == 0 {
            for (i, slot) in self.doc_buffer.iter_mut().enumerate() {
                *slot = self.previous_doc + 1 + i as i32;
            }
        } else if selector > 0 {
            self.for_util.decode(
                selector as u32,
                data,
                &mut self.cur.pos,
                &mut self.doc_buffer,
            );
            let mut doc = self.previous_doc;
            for slot in self.doc_buffer.iter_mut() {
                doc += *slot;
                *slot = doc;
            }
        } else {
            let num_longs = (-i32::from(selector)) as usize;
            let base = self.previous_doc + 1;
            let mut index = 0usize;
            for word in 0..num_longs {
                let bits = self.cur.long()?;
                for bit in 0..64 {
                    if (bits >> bit) & 1 == 1 {
                        self.doc_buffer[index] = base + (word * 64 + bit) as i32;
                        index += 1;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Reads `limit` group-varints from a slice, advancing `pos`.
fn read_group_vints(data: &[u8], pos: &mut usize, dst: &mut [i32], limit: usize) {
    let mut read = 0;
    while limit - read >= 4 {
        let flag = data[*pos];
        *pos += 1;
        let sizes = [
            flag >> 6,
            (flag >> 4) & 0x03,
            (flag >> 2) & 0x03,
            flag & 0x03,
        ];
        for (k, &size) in sizes.iter().enumerate() {
            let value = match size {
                0 => i32::from(data[*pos]),
                1 => i32::from(u16::from_le_bytes([data[*pos], data[*pos + 1]])),
                2 => {
                    i32::from(data[*pos])
                        | (i32::from(data[*pos + 1]) << 8)
                        | (i32::from(data[*pos + 2]) << 16)
                }
                _ => {
                    i32::from_le_bytes([data[*pos], data[*pos + 1], data[*pos + 2], data[*pos + 3]])
                }
            };
            *pos += usize::from(size) + 1;
            dst[read + k] = value;
        }
        read += 4;
    }
    while read < limit {
        let mut value = 0i32;
        let mut shift = 0;
        loop {
            let byte = data[*pos];
            *pos += 1;
            value |= i32::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                break;
            }
            shift += 7;
        }
        dst[read] = value;
        read += 1;
    }
}

/// Replays the packed position stream and attaches positions to `postings`.
fn decode_positions(
    metadata: &TermPostingsMetadata,
    pos: &[u8],
    postings: &mut [Posting],
) -> Result<()> {
    let total = metadata.total_term_freq as usize;
    if total == 0 {
        return Ok(());
    }
    let full_blocks = total / POSTINGS_BLOCK_SIZE;
    let tail = total % POSTINGS_BLOCK_SIZE;
    let mut cur = Cursor::new(pos, metadata.pos_start_fp as usize);
    let mut pfor_util = PForUtil::new();
    let mut flat = Vec::with_capacity(total);
    let mut block = [0i32; POSTINGS_BLOCK_SIZE];
    for _ in 0..full_blocks {
        pfor_util.decode(cur.data, &mut cur.pos, &mut block);
        flat.extend_from_slice(&block);
    }
    for _ in 0..tail {
        flat.push(cur.vint()?);
    }

    let mut index = 0usize;
    for posting in postings.iter_mut() {
        let mut last = 0;
        for _ in 0..posting.freq {
            last += flat[index];
            index += 1;
            posting.positions.push(last);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codecs::postings::Posting;

    fn decode(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    fn assert_bytes(got: &[u8], expected_hex: &str, label: &str) {
        let want = decode(expected_hex);
        if got != want {
            let n = got.len().min(want.len());
            let i = (0..n).find(|&i| got[i] != want[i]).unwrap_or(n);
            panic!(
                "{label}: len {} vs {}, first diff at {i}: got {:?} want {:?}",
                got.len(),
                want.len(),
                &got[i.saturating_sub(6)..(i + 10).min(got.len())],
                &want[i.saturating_sub(6)..(i + 10).min(want.len())],
            );
        }
    }

    /// The 10-document corpus `PostingsOracle` indexes: three terms across every
    /// document, ten singleton terms, and one term with varying frequency.
    fn corpus(with_positions: bool) -> FieldPostings {
        let mut terms: BTreeMap<String, Vec<Posting>> = BTreeMap::new();
        for (term, position) in [("a", 0), ("b", 3), ("c", 4)] {
            let postings = (0..10)
                .map(|doc| Posting {
                    doc,
                    freq: 1,
                    positions: if with_positions {
                        vec![position]
                    } else {
                        Vec::new()
                    },
                    payloads: Vec::new(),
                })
                .collect();
            terms.insert(term.to_string(), postings);
        }
        for doc in 0..10 {
            terms.insert(
                format!("n{doc}"),
                vec![Posting {
                    doc,
                    freq: 1,
                    positions: if with_positions { vec![6] } else { Vec::new() },
                    payloads: Vec::new(),
                }],
            );
        }
        let x = (0..10)
            .map(|doc| {
                let repeats = doc % 3 + 1;
                Posting {
                    doc,
                    freq: repeats,
                    positions: if with_positions {
                        (0..repeats).map(|k| 7 + k).collect()
                    } else {
                        Vec::new()
                    },
                    payloads: Vec::new(),
                }
            })
            .collect();
        terms.insert("x".to_string(), x);
        FieldPostings {
            field_number: 0,
            has_positions: with_positions,
            has_payloads: false,
            terms,
        }
    }

    /// The `.doc`/`.psm` bodies Lucene 10.6.0 wrote for the corpus; only the
    /// header, footer and random segment id differ.
    const DOC_BODY: &str = "000303030300030303030303000303030300030303030303000303030300030303030303000302020300020203020203020302030203";
    const META_NO_POS: &str = "000000000000000000000000000000008500000000000000";
    const POS_BODY: &str = "0000000000000000000003030303030303030303040404040404040404040606060606060606060607070107010107070107010107070107010107";
    const META_POS: &str = "0000000000000000000000000000000085000000000000008a00000000000000";

    #[test]
    fn docs_and_freqs_match_lucene() {
        let files = write_all(&[corpus(false)], [63, 63, 63], true, &BTreeMap::new()).unwrap();
        assert_eq!(files.doc, decode(DOC_BODY), "doc");
        assert_eq!(files.meta, decode(META_NO_POS), "psm");
        let a = &files.terms[&0]["a"];
        assert_eq!(a.doc_freq, 10);
        assert_eq!(a.singleton_doc_id, -1);
        let n0 = &files.terms[&0]["n0"];
        assert_eq!(n0.singleton_doc_id, 0);
    }

    #[test]
    fn docs_freqs_and_positions_match_lucene() {
        let files = write_all(&[corpus(true)], [63, 63, 63], true, &BTreeMap::new()).unwrap();
        assert_eq!(files.doc, decode(DOC_BODY), "doc");
        assert_eq!(files.pos, decode(POS_BODY), "pos");
        assert_eq!(files.meta, decode(META_POS), "psm");
        let a = &files.terms[&0]["a"];
        assert_eq!(a.total_term_freq, 10);
        let x = &files.terms[&0]["x"];
        assert_eq!(x.total_term_freq, 19);
        assert_eq!(x.last_pos_block_offset, -1);
    }

    /// Builds a single-field corpus whose document `d` produces `tokens(d)`, plus
    /// the per-document norms Lucene's BM25 computes for those token counts.
    fn build_corpus(
        n: usize,
        has_positions: bool,
        tokens: &dyn Fn(usize) -> Vec<String>,
    ) -> (FieldPostings, BTreeMap<i32, Vec<u8>>) {
        let mut terms: BTreeMap<String, Vec<Posting>> = BTreeMap::new();
        let mut norms = vec![0u8; n];
        for (d, norm) in norms.iter_mut().enumerate() {
            let toks = tokens(d);
            *norm = toks.len() as u8;
            for (i, token) in toks.iter().enumerate() {
                let entry = terms.entry(token.clone()).or_default();
                if let Some(last) = entry.last_mut()
                    && last.doc == d as i32
                {
                    last.freq += 1;
                    if has_positions {
                        last.positions.push(i as i32);
                    }
                    continue;
                }
                entry.push(Posting {
                    doc: d as i32,
                    freq: 1,
                    positions: if has_positions {
                        vec![i as i32]
                    } else {
                        Vec::new()
                    },
                    payloads: Vec::new(),
                });
            }
        }
        let field = FieldPostings {
            field_number: 0,
            has_positions,
            has_payloads: false,
            terms,
        };
        let mut norms_map = BTreeMap::new();
        norms_map.insert(0, norms);
        (field, norms_map)
    }

    /// The `.doc`/`.psm` bodies Lucene 10.6.0 wrote for a 300-document corpus
    /// where every document holds the single term `a` (a consecutive full block
    /// followed by a vint tail).
    const DENSE_DOC: &str = "0600010500010000000100030303030003030303000303030300030303030003030303000303030300030303030003030303000303030300030303030003030303";
    const DENSE_PSM: &str = "010000000100000000000000000000009000000000000000";

    #[test]
    fn full_block_consecutive_matches_lucene() {
        let (field, norms) = build_corpus(300, false, &|_| vec!["a".to_string()]);
        let files = write_all(&[field], [63, 63, 63], true, &norms).unwrap();
        assert_eq!(files.doc, decode(DENSE_DOC), "doc");
        assert_eq!(files.meta, decode(DENSE_PSM), "psm");
        assert_eq!(files.terms[&0]["a"].doc_freq, 300);
    }

    /// A term in every other document picks the bit-set doc encoding.
    const STRIDE2_DOC: &str = "06ff0145000100f8555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555555550001000505050506000245000100f8aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa00010005050505";
    const STRIDE2_PSM: &str = "01000000010000000000000000000000ed00000000000000";

    #[test]
    fn full_block_bitset_matches_lucene() {
        let (field, norms) = build_corpus(520, false, &|d| {
            vec![if d % 2 == 0 { "a" } else { "b" }.to_string()]
        });
        let files = write_all(&[field], [63, 63, 63], true, &norms).unwrap();
        assert_eq!(files.doc, decode(STRIDE2_DOC), "doc");
        assert_eq!(files.meta, decode(STRIDE2_PSM), "psm");
    }

    /// A term in every third document picks the frame-of-reference encoding.
    const STRIDE3_DOC: &str = "06fe0265000100f449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922449922400010706ff0265000100f49224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224499224490001070600034500010002ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff000107";
    const STRIDE3_PSM: &str = "010000000100000000000000000000007001000000000000";

    #[test]
    fn full_block_for_matches_lucene() {
        let (field, norms) = build_corpus(771, false, &|d| {
            vec![
                match d % 3 {
                    0 => "a",
                    1 => "b",
                    _ => "c",
                }
                .to_string(),
            ]
        });
        let files = write_all(&[field], [63, 63, 63], true, &norms).unwrap();
        assert_bytes(&files.doc, STRIDE3_DOC, "doc");
        assert_eq!(files.meta, decode(STRIDE3_PSM), "psm");
    }

    /// Varying frequencies with a constant 3-token norm exercise the impacts.
    const FREQ_DOC: &str = "0002030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040300040304030004030403000403040302020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202020202070001450002050400026ddbb66db66ddbb6dbb66ddb6ddbb66db66ddbb6dbb66ddb6ddbb66db66ddbb6dbb66ddb6ddbb66db66ddbb6dbb66ddb6ddbb66db66ddbb6dbb66ddb6ddbb66d00020203020002030202000302020300020203020002030202000302020300020203020002030202000302020300020203020002030202020302030203020302030203020302030203020302030203020302030203";
    const FREQ_PSM: &str = "010000000200000000000000000000004c02000000000000";

    #[test]
    fn full_block_impacts_match_lucene() {
        let (field, norms) = build_corpus(300, false, &|d| {
            let k = d % 3 + 1;
            let mut toks = vec!["x".to_string(); k];
            toks.extend(std::iter::repeat_n("pad".to_string(), 3 - k));
            toks
        });
        let files = write_all(&[field], [63, 63, 63], true, &norms).unwrap();
        assert_eq!(files.doc, decode(FREQ_DOC), "doc");
        assert_eq!(files.meta, decode(FREQ_PSM), "psm");
    }

    /// Positions are packed in 256-value blocks with a vint tail.
    const POS_DOC: &str = "08000107000100020000000100030303030003030303000303030300030303030003030303000303030300030303030003030303000303030300030303030003030303";
    const POS_POS: &str = "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";
    const POS_PSM: &str = "0100000001000000000000000000000092000000000000007d00000000000000";

    #[test]
    fn full_block_positions_match_lucene() {
        let (field, norms) = build_corpus(300, true, &|_| vec!["a".to_string()]);
        let files = write_all(&[field], [63, 63, 63], true, &norms).unwrap();
        assert_eq!(files.doc, decode(POS_DOC), "doc");
        assert_eq!(files.pos, decode(POS_POS), "pos");
        assert_eq!(files.meta, decode(POS_PSM), "psm");
    }

    /// A term spanning 32 full blocks writes a level-1 skip record.
    const LEVEL1_DOC: &str = "8040c50203000100000600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001060001050001000000010600010500010000000106000105000100000001";
    const LEVEL1_PSM: &str = "010000000100000001000000010000009801000000000000";

    #[test]
    fn level1_skip_matches_lucene() {
        let (field, norms) = build_corpus(8192, false, &|_| vec!["a".to_string()]);
        let files = write_all(&[field], [63, 63, 63], true, &norms).unwrap();
        assert_bytes(&files.doc, LEVEL1_DOC, "doc");
        assert_eq!(files.meta, decode(LEVEL1_PSM), "psm");
        assert_eq!(files.terms[&0]["a"].doc_freq, 8192);
        assert_eq!(files.meta[0..4], [1, 0, 0, 0], "level1 impact count");
    }

    /// Writes `field`, reads every term back, and checks the round trip.
    fn assert_round_trip(field: &FieldPostings, norms: &BTreeMap<i32, Vec<u8>>, write_freqs: bool) {
        let files = write_all(
            std::slice::from_ref(field),
            [63, 63, 63],
            write_freqs,
            norms,
        )
        .unwrap();
        for (term, postings) in &field.terms {
            let metadata = &files.terms[&field.field_number][term];
            let got = read_term(
                metadata,
                field.has_positions,
                write_freqs,
                &files.doc,
                &files.pos,
            )
            .unwrap();
            assert_eq!(got.len(), postings.len(), "term {term} doc count");
            for (got, expected) in got.iter().zip(postings) {
                assert_eq!(got.doc, expected.doc, "term {term} doc");
                if write_freqs {
                    assert_eq!(got.freq, expected.freq, "term {term} freq");
                }
                if field.has_positions {
                    assert_eq!(got.positions, expected.positions, "term {term} positions");
                }
            }
        }
    }

    #[test]
    fn writer_reader_round_trip() {
        let (field, norms) = build_corpus(300, false, &|_| vec!["a".to_string()]);
        assert_round_trip(&field, &norms, true);

        let (field, norms) = build_corpus(520, false, &|d| {
            vec![if d % 2 == 0 { "a" } else { "b" }.to_string()]
        });
        assert_round_trip(&field, &norms, true);

        let (field, norms) = build_corpus(771, false, &|d| {
            vec![
                match d % 3 {
                    0 => "a",
                    1 => "b",
                    _ => "c",
                }
                .to_string(),
            ]
        });
        assert_round_trip(&field, &norms, true);

        let (field, norms) = build_corpus(300, false, &|d| {
            let k = d % 3 + 1;
            let mut toks = vec!["x".to_string(); k];
            toks.extend(std::iter::repeat_n("pad".to_string(), 3 - k));
            toks
        });
        assert_round_trip(&field, &norms, true);

        let (field, norms) = build_corpus(300, true, &|_| vec!["a".to_string()]);
        assert_round_trip(&field, &norms, true);

        let (field, norms) = build_corpus(8192, false, &|_| vec!["a".to_string()]);
        assert_round_trip(&field, &norms, true);
    }

    #[test]
    fn writer_reader_round_trip_small_corpus() {
        assert_round_trip(&corpus(true), &BTreeMap::new(), true);
        assert_round_trip(&corpus(false), &BTreeMap::new(), true);
    }
}
