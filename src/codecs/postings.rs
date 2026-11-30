//! The postings file format.
//!
//! This is a ruscene-native format (not yet byte-compatible with Lucene). It
//! stores each indexed field's postings in one section preceded by a small
//! per-field header; the term dictionary that indexes into that section lives in
//! the separate [`terms_dict`](super::terms_dict) files (`.tim`/`.tmd`/`.tip`):
//!
//! ```text
//! payload     --> FieldCount, FieldHeader*, PostingsSection
//! FieldHeader --> FieldNumber, HasPositions
//! ```
//!
//! The offsets recorded in a term's [`TermInfo`] are relative to the start of
//! `PostingsSection`, so a reader can seek straight to one term's postings.
//! Within a term, document ids are delta-encoded, followed by per-document
//! frequencies and (when the field has positions) delta-encoded positions.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::store::{ByteArrayDataOutput, DataOutput, IndexInput};

use super::terms_dict::{FieldTerms, TermsFiles, TermsWriter};

/// Codec name written into a postings file header.
pub const POSTINGS_CODEC: &str = "RuscenePostings";

/// On-disk version of the postings layout.
pub const POSTINGS_VERSION: i32 = 2;

/// One document's entry for a term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posting {
    /// The document id within the segment.
    pub doc: i32,
    /// How many times the term occurs in the document.
    pub freq: i32,
    /// Term positions within the document, ascending (empty without positions).
    pub positions: Vec<i32>,
}

/// All postings for one field, ready to be written.
#[derive(Clone, Debug)]
pub struct FieldPostings {
    /// The field's number.
    pub field_number: i32,
    /// Whether positions are encoded for this field.
    pub has_positions: bool,
    /// Terms mapped to their per-document postings, in ascending doc order.
    pub terms: BTreeMap<String, Vec<Posting>>,
}

/// Where a term's postings live in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermInfo {
    /// The number of documents containing the term.
    pub doc_freq: i32,
    /// Byte offset of the postings, relative to the postings section.
    pub offset: u64,
    /// Encoded length in bytes.
    pub length: i32,
}

/// The two payloads a postings write produces.
#[derive(Clone, Debug)]
pub struct PostingsFiles {
    /// The `.pst` payload (framing excluded).
    pub pst: Vec<u8>,
    /// The `.tim`/`.tmd`/`.tip` payloads.
    pub terms: TermsFiles,
}

/// Encodes `fields` into a postings payload and its term dictionary.
pub fn write_all(fields: &[FieldPostings]) -> Result<PostingsFiles> {
    // Encode each term's postings first so the offsets are known before the
    // dictionary that points at them is built.
    let mut headers = ByteArrayDataOutput::new();
    let mut section = ByteArrayDataOutput::new();
    let mut dictionaries: Vec<FieldTerms> = Vec::with_capacity(fields.len());

    headers.write_vint(fields.len() as i32)?;
    for field in fields {
        headers.write_vint(field.field_number)?;
        headers.write_byte(field.has_positions as u8)?;

        let mut terms = BTreeMap::new();
        for (term, postings) in &field.terms {
            let offset = section.len() as u64;
            let encoded = encode_term(postings, field.has_positions);
            section.write_bytes(&encoded)?;
            terms.insert(
                term.clone(),
                TermInfo {
                    doc_freq: postings.len() as i32,
                    offset,
                    length: encoded.len() as i32,
                },
            );
        }
        dictionaries.push(FieldTerms {
            field_number: field.field_number,
            terms,
        });
    }

    let mut pst = ByteArrayDataOutput::new();
    pst.write_bytes(&headers.into_bytes())?;
    pst.write_bytes(&section.into_bytes())?;

    let mut writer = TermsWriter::new();
    for field in dictionaries {
        writer.add_field(field);
    }
    let terms = writer.write()?;

    Ok(PostingsFiles {
        pst: pst.into_bytes(),
        terms,
    })
}

/// Encodes one term's postings.
fn encode_term(postings: &[Posting], has_positions: bool) -> Vec<u8> {
    let mut out = ByteArrayDataOutput::new();
    // The caller supplies a `Vec`, but the encoding must never fail; unwrap is
    // safe because writing to a `Vec` cannot produce IO errors.
    out.write_vint(postings.len() as i32).unwrap();

    let mut previous_doc = 0i32;
    for posting in postings {
        out.write_vint(posting.doc - previous_doc).unwrap();
        previous_doc = posting.doc;
    }
    for posting in postings {
        out.write_vint(posting.freq).unwrap();
    }
    if has_positions {
        for posting in postings {
            let mut previous_position = 0i32;
            for &position in &posting.positions {
                out.write_vint(position - previous_position).unwrap();
                previous_position = position;
            }
        }
    }
    out.into_bytes()
}

/// Reads a postings file payload that [`write_all()`] produced.
pub struct PostingsReader {
    /// Positioned at the start of the postings section and used as a template:
    /// each lookup clones it so repeated lookups can seek forward independently.
    input: Box<dyn IndexInput>,
    postings_start: u64,
    position_fields: BTreeSet<i32>,
}

impl PostingsReader {
    /// Loads the per-field headers from `input`, which must be positioned at the
    /// start of the postings payload.
    pub fn open(mut input: Box<dyn IndexInput>) -> Result<PostingsReader> {
        let field_count = input.read_vint()?;
        if field_count < 0 {
            return Err(Error::corrupt(format!(
                "negative field count: {field_count}"
            )));
        }

        let mut position_fields = BTreeSet::new();
        for _ in 0..field_count {
            let field_number = input.read_vint()?;
            if input.read_byte()? != 0 {
                position_fields.insert(field_number);
            }
        }

        let postings_start = input.file_pointer();
        Ok(PostingsReader {
            input,
            postings_start,
            position_fields,
        })
    }

    /// Whether positions are stored for `field_number`.
    pub fn has_positions(&self, field_number: i32) -> bool {
        self.position_fields.contains(&field_number)
    }

    /// Decodes the postings that `info` points at.
    pub fn postings(&self, field_number: i32, info: TermInfo) -> Result<Vec<Posting>> {
        let mut input = self.input.clone_box();
        input.seek(self.postings_start + info.offset)?;

        let doc_freq = input.read_vint()?;
        if doc_freq != info.doc_freq {
            return Err(Error::corrupt(format!(
                "postings doc freq mismatch: dictionary={} encoded={doc_freq}",
                info.doc_freq
            )));
        }

        let mut docs = Vec::with_capacity(doc_freq as usize);
        let mut previous_doc = 0i32;
        for _ in 0..doc_freq {
            previous_doc += input.read_vint()?;
            docs.push(previous_doc);
        }

        let mut freqs = Vec::with_capacity(doc_freq as usize);
        for _ in 0..doc_freq {
            freqs.push(input.read_vint()?);
        }

        let has_positions = self.position_fields.contains(&field_number);
        let mut postings = Vec::with_capacity(doc_freq as usize);
        for index in 0..doc_freq as usize {
            let mut positions = Vec::new();
            if has_positions {
                let mut previous_position = 0i32;
                for _ in 0..freqs[index] {
                    previous_position += input.read_vint()?;
                    positions.push(previous_position);
                }
            }
            postings.push(Posting {
                doc: docs[index],
                freq: freqs[index],
                positions,
            });
        }

        Ok(postings)
    }
}

#[cfg(test)]
mod tests {
    use crate::codecs::terms_dict::TermsDictReader;
    use crate::store::ByteArrayDataInput;

    use super::*;

    fn sample() -> Vec<FieldPostings> {
        let mut body = BTreeMap::new();
        body.insert(
            "fox".to_string(),
            vec![
                Posting {
                    doc: 0,
                    freq: 1,
                    positions: vec![3],
                },
                Posting {
                    doc: 2,
                    freq: 2,
                    positions: vec![1, 4],
                },
            ],
        );
        body.insert(
            "quick".to_string(),
            vec![Posting {
                doc: 0,
                freq: 1,
                positions: vec![1],
            }],
        );

        let mut tag = BTreeMap::new();
        tag.insert(
            "rust".to_string(),
            vec![Posting {
                doc: 1,
                freq: 1,
                positions: vec![],
            }],
        );

        vec![
            FieldPostings {
                field_number: 0,
                has_positions: true,
                terms: body,
            },
            FieldPostings {
                field_number: 1,
                has_positions: false,
                terms: tag,
            },
        ]
    }

    #[test]
    fn roundtrip_preserves_postings() {
        let fields = sample();
        let written = write_all(&fields).unwrap();

        let reader = PostingsReader::open(Box::new(ByteArrayDataInput::new(written.pst))).unwrap();
        let terms =
            TermsDictReader::open(written.terms.tim, &written.terms.tmd, &written.terms.tip)
                .unwrap();

        let fox = reader
            .postings(0, terms.term_info(0, "fox").unwrap())
            .unwrap();
        assert_eq!(fox.len(), 2);
        assert_eq!(fox[0].doc, 0);
        assert_eq!(fox[1].positions, vec![1, 4]);
        assert!(reader.has_positions(0));

        let quick = reader
            .postings(0, terms.term_info(0, "quick").unwrap())
            .unwrap();
        assert_eq!(quick[0].freq, 1);

        let rust = reader
            .postings(1, terms.term_info(1, "rust").unwrap())
            .unwrap();
        assert_eq!(rust[0].doc, 1);
        assert!(rust[0].positions.is_empty());
        assert!(!reader.has_positions(1));

        assert!(terms.term_info(0, "missing").is_none());
    }
}
