//! The Lucene 10.4 postings format, `Lucene104PostingsFormat`.
//!
//! This is the modern packed-block postings format: each term's postings live in
//! a `.doc` **data** file, with per-position data in `.pos` and payload data in
//! `.pay`. A `.psm` **metadata** file records the global file lengths.
//!
//! Only the small block layout is ported here: a term with fewer than
//! [`POSTINGS_BLOCK_SIZE`] documents is stored as one group-varint block (with
//! its non-`1` frequencies trailing as vints), and a term with fewer than
//! [`POSTINGS_BLOCK_SIZE`] positions stores its position deltas as vints. That
//! is byte-for-byte Lucene for the vast majority of terms; the packed-block and
//! impacts paths for very frequent terms are not ported yet and are rejected.

use std::collections::BTreeMap;

use crate::codecs::postings::{FieldPostings, Posting};
use crate::error::{Error, Result};
use crate::store::{ByteArrayDataOutput, DataOutput};
use crate::util::for_util::PForUtil;
use crate::util::group_vint::write_group_vints;

/// The number of documents (and positions) in one packed block.
///
/// Matches `Lucene104PostingsFormat.BLOCK_SIZE`.
pub const POSTINGS_BLOCK_SIZE: usize = 256;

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
/// after the footers are written).
pub fn write_all(
    fields: &[FieldPostings],
    header_lengths: [u64; 3],
    write_freqs: bool,
) -> Result<PostingsFiles> {
    let mut doc = ByteArrayDataOutput::new();
    let mut pos = ByteArrayDataOutput::new();
    let mut pay = ByteArrayDataOutput::new();
    let mut terms = BTreeMap::new();
    for field in fields {
        if field.has_payloads {
            return Err(Error::Other(
                "Lucene104 postings payloads are not implemented yet".to_string(),
            ));
        }
        let field_terms = write_field(field, write_freqs, &mut doc, &mut pos, &mut pay)?;
        terms.insert(field.field_number, field_terms);
    }
    let footer = crate::codecs::codec_util::footer_length();
    let has_positions = fields.iter().any(|field| field.has_positions);
    let mut meta = ByteArrayDataOutput::new();
    // No impacts are recorded until the packed-block path is ported.
    for _ in 0..4 {
        meta.write_int(0)?;
    }
    meta.write_long((header_lengths[0] + doc.len() as u64 + footer) as i64)?;
    if has_positions {
        meta.write_long((header_lengths[1] + pos.len() as u64 + footer) as i64)?;
    }
    Ok(PostingsFiles {
        doc: doc.into_bytes(),
        pos: pos.into_bytes(),
        pay: pay.into_bytes(),
        meta: meta.into_bytes(),
        terms,
    })
}

/// Writes one field's terms, appending to the shared data files.
fn write_field(
    field: &FieldPostings,
    write_freqs: bool,
    doc: &mut ByteArrayDataOutput,
    pos: &mut ByteArrayDataOutput,
    pay: &mut ByteArrayDataOutput,
) -> Result<BTreeMap<String, TermPostingsMetadata>> {
    let write_positions = field.has_positions;
    let mut terms = BTreeMap::new();
    for (term, postings) in &field.terms {
        if postings.len() >= POSTINGS_BLOCK_SIZE {
            return Err(Error::Other(format!(
                "term {term:?} has {} documents; the packed-block path is not implemented yet",
                postings.len()
            )));
        }
        let metadata = write_term(term, postings, write_positions, write_freqs, doc, pos, pay)?;
        terms.insert(term.clone(), metadata);
    }
    Ok(terms)
}

/// Writes one term's postings, returning its metadata.
fn write_term(
    term: &str,
    postings: &[Posting],
    write_positions: bool,
    write_freqs: bool,
    doc: &mut ByteArrayDataOutput,
    pos: &mut ByteArrayDataOutput,
    pay: &mut ByteArrayDataOutput,
) -> Result<TermPostingsMetadata> {
    let doc_start_fp = doc.len() as u64;
    let pos_start_fp = pos.len() as u64;
    let pay_start_fp = pay.len() as u64;

    let mut last_doc = -1i32;
    let mut doc_deltas = Vec::with_capacity(postings.len());
    let mut freqs = Vec::with_capacity(postings.len());
    let mut total_term_freq = 0i64;
    for posting in postings {
        let delta = posting.doc - last_doc;
        if delta <= 0 {
            return Err(Error::illegal_argument(format!(
                "postings for {term:?} are not in ascending doc order: {} after {}",
                posting.doc, last_doc
            )));
        }
        doc_deltas.push(delta);
        freqs.push(posting.freq);
        last_doc = posting.doc;
        if write_positions {
            if posting.positions.len() != posting.freq as usize {
                return Err(Error::illegal_argument(format!(
                    "postings for {term:?} have {} positions but a frequency of {}",
                    posting.positions.len(),
                    posting.freq
                )));
            }
            total_term_freq += posting.positions.len() as i64;
        }
    }

    let singleton_doc_id = if postings.len() == 1 {
        doc_deltas[0] - 1
    } else {
        write_doc_block(doc, &doc_deltas, &freqs, write_freqs)?;
        -1
    };

    let mut last_pos_block_offset = -1i64;
    if write_positions {
        write_positions_tail(pos, postings, &mut last_pos_block_offset, total_term_freq)?;
    }
    let _ = pay_start_fp;

    Ok(TermPostingsMetadata {
        doc_start_fp,
        pos_start_fp,
        pay_start_fp,
        doc_freq: postings.len() as i32,
        total_term_freq,
        singleton_doc_id,
        last_pos_block_offset,
    })
}

/// Writes one `< BLOCK_SIZE` document block: group-varint doc deltas folded with
/// a single-bit frequency, then the non-`1` frequencies as vints.
fn write_doc_block(
    out: &mut ByteArrayDataOutput,
    doc_deltas: &[i32],
    freqs: &[i32],
    write_freqs: bool,
) -> Result<()> {
    let mut folded = doc_deltas.to_vec();
    if write_freqs {
        for (delta, freq) in folded.iter_mut().zip(freqs) {
            *delta = (*delta << 1) | i32::from(*freq == 1);
        }
    }
    write_group_vints(out, &folded, folded.len())?;
    if write_freqs {
        for freq in freqs {
            if *freq != 1 {
                out.write_vint(*freq)?;
            }
        }
    }
    Ok(())
}

/// Writes a term's positions: full packed blocks as they fill, then the tail as
/// vints. Also records the last packed block's offset when the term is long.
fn write_positions_tail(
    out: &mut ByteArrayDataOutput,
    postings: &[Posting],
    last_pos_block_offset: &mut i64,
    total_term_freq: i64,
) -> Result<()> {
    let pos_start_fp = out.len() as u64;
    let mut pfor = PForUtil::new();
    let mut buffer: Vec<i32> = Vec::with_capacity(POSTINGS_BLOCK_SIZE);
    for posting in postings {
        let mut last_pos = 0i32;
        for &position in &posting.positions {
            buffer.push(position - last_pos);
            last_pos = position;
            if buffer.len() == POSTINGS_BLOCK_SIZE {
                let mut block = [0i32; POSTINGS_BLOCK_SIZE];
                block.copy_from_slice(&buffer);
                let mut encoded = Vec::new();
                pfor.encode(&mut block, &mut encoded);
                out.write_bytes(&encoded)?;
                buffer.clear();
            }
        }
    }
    if total_term_freq > POSTINGS_BLOCK_SIZE as i64 {
        *last_pos_block_offset = (out.len() as u64 - pos_start_fp) as i64;
    }
    for delta in &buffer {
        out.write_vint(*delta)?;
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
        let files = write_all(&[corpus(false)], [63, 63, 63], true).unwrap();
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
        let files = write_all(&[corpus(true)], [63, 63, 63], true).unwrap();
        assert_eq!(files.doc, decode(DOC_BODY), "doc");
        assert_eq!(files.pos, decode(POS_BODY), "pos");
        assert_eq!(files.meta, decode(META_POS), "psm");
        let a = &files.terms[&0]["a"];
        assert_eq!(a.total_term_freq, 10);
        let x = &files.terms[&0]["x"];
        assert_eq!(x.total_term_freq, 19);
        assert_eq!(x.last_pos_block_offset, -1);
    }
}
