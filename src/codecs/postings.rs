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
//! A term's postings are `DocFreq` followed by one record per document —
//! `DocDelta, Freq` and, when the field has positions, `Freq` delta-encoded
//! positions — so [`PostingsEnum`] can stream a single document at a time.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::store::{ByteArrayDataOutput, DataOutput, IndexInput};

use super::terms_dict::{FieldTerms, TermsFiles, TermsWriter};

/// Codec name written into a postings file header.
pub const POSTINGS_CODEC: &str = "RuscenePostings";

/// On-disk version of the postings layout.
pub const POSTINGS_VERSION: i32 = 3;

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
            validate_postings(term, postings, field.has_positions)?;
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

/// Validates a term's postings before encoding, so a hand-built `Posting`
/// cannot silently desync the decoder (which trusts `freq`, doc order and the
/// delta-encoded positions).
fn validate_postings(term: &str, postings: &[Posting], has_positions: bool) -> Result<()> {
    let mut previous_doc = -1i32;
    for posting in postings {
        if posting.doc <= previous_doc {
            return Err(Error::illegal_argument(format!(
                "postings for {term:?} are not in ascending doc order: {} after {}",
                posting.doc, previous_doc
            )));
        }
        previous_doc = posting.doc;
        if posting.freq < 0 {
            return Err(Error::illegal_argument(format!(
                "postings for {term:?} have a negative frequency: {}",
                posting.freq
            )));
        }
        if has_positions && posting.positions.len() != posting.freq as usize {
            return Err(Error::illegal_argument(format!(
                "postings for {term:?} have {} positions but a frequency of {}",
                posting.positions.len(),
                posting.freq
            )));
        }
    }
    Ok(())
}

/// Encodes one term's postings.
fn encode_term(postings: &[Posting], has_positions: bool) -> Vec<u8> {
    let mut out = ByteArrayDataOutput::new();
    // The caller supplies a `Vec`, but the encoding must never fail; unwrap is
    // safe because writing to a `Vec` cannot produce IO errors.
    out.write_vint(postings.len() as i32).unwrap();

    // One record per document: doc delta, frequency, then the positions.
    let mut previous_doc = 0i32;
    for posting in postings {
        out.write_vint(posting.doc - previous_doc).unwrap();
        previous_doc = posting.doc;
        out.write_vint(posting.freq).unwrap();
        if has_positions {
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

    /// Opens a streaming cursor over the postings that `info` points at.
    pub fn postings_enum(&self, field_number: i32, info: TermInfo) -> Result<PostingsEnum> {
        if info.length < 0 {
            return Err(Error::corrupt(format!(
                "negative postings length: {}",
                info.length
            )));
        }
        let start = self
            .postings_start
            .checked_add(info.offset)
            .ok_or_else(|| Error::corrupt("postings offset overflows the file position"))?;
        // Bound every read to the term's recorded bytes, as Lucene does with
        // the `TermState` slice.
        let mut input = self.input.slice("postings", start, info.length as u64)?;

        let doc_freq = input.read_vint()?;
        if doc_freq < 0 || doc_freq != info.doc_freq {
            return Err(Error::corrupt(format!(
                "postings doc freq mismatch: dictionary={} encoded={doc_freq}",
                info.doc_freq
            )));
        }

        Ok(PostingsEnum {
            input,
            has_positions: self.position_fields.contains(&field_number),
            remaining: doc_freq,
            doc: None,
            freq: 0,
            positions_remaining: 0,
            previous_doc: 0,
            previous_position: 0,
        })
    }

    /// Decodes every posting that `info` points at.
    pub fn postings(&self, field_number: i32, info: TermInfo) -> Result<Vec<Posting>> {
        let mut cursor = self.postings_enum(field_number, info)?;
        let mut postings = Vec::new();
        while let Some(doc) = cursor.next_doc()? {
            let freq = cursor.freq();
            let mut positions = Vec::new();
            while let Some(position) = cursor.next_position()? {
                positions.push(position);
            }
            postings.push(Posting {
                doc,
                freq,
                positions,
            });
        }
        Ok(postings)
    }
}

/// A streaming cursor over one term's postings, Lucene's `PostingsEnum`.
pub struct PostingsEnum {
    input: Box<dyn IndexInput>,
    has_positions: bool,
    /// How many documents are still unread.
    remaining: i32,
    doc: Option<i32>,
    freq: i32,
    /// How many positions of the current document are still unread.
    positions_remaining: i32,
    previous_doc: i32,
    previous_position: i32,
}

impl PostingsEnum {
    /// The current document id, or `None` before the first [`next_doc`].
    ///
    /// [`next_doc`]: PostingsEnum::next_doc
    pub fn doc_id(&self) -> Option<i32> {
        self.doc
    }

    /// The current document's term frequency.
    pub fn freq(&self) -> i32 {
        self.freq
    }

    /// Advances to the next document, or `None` at the end.
    ///
    /// Any positions of the current document that were not read are skipped
    /// first, matching Lucene's `PostingsEnum.nextDoc`.
    pub fn next_doc(&mut self) -> Result<Option<i32>> {
        while self.positions_remaining > 0 {
            self.positions_remaining -= 1;
            let _ = self.input.read_vint()?;
        }
        if self.remaining == 0 {
            self.doc = None;
            return Ok(None);
        }
        self.remaining -= 1;
        let delta = self.input.read_vint()?;
        let freq = self.input.read_vint()?;
        if delta < 0 || freq < 0 {
            return Err(Error::corrupt(format!(
                "invalid postings record: delta={delta} freq={freq}"
            )));
        }
        self.previous_doc += delta;
        self.doc = Some(self.previous_doc);
        self.freq = freq;
        self.positions_remaining = if self.has_positions { freq } else { 0 };
        self.previous_position = 0;
        Ok(self.doc)
    }

    /// The next position of the current document, or `None` when its positions
    /// are exhausted (or the field has none).
    pub fn next_position(&mut self) -> Result<Option<i32>> {
        if self.positions_remaining == 0 {
            return Ok(None);
        }
        self.positions_remaining -= 1;
        self.previous_position += self.input.read_vint()?;
        Ok(Some(self.previous_position))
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

    #[test]
    fn postings_enum_streams_documents_and_positions() {
        let written = write_all(&sample()).unwrap();
        let reader = PostingsReader::open(Box::new(ByteArrayDataInput::new(written.pst))).unwrap();
        let terms =
            TermsDictReader::open(written.terms.tim, &written.terms.tmd, &written.terms.tip)
                .unwrap();

        let mut cursor = reader
            .postings_enum(0, terms.term_info(0, "fox").unwrap())
            .unwrap();
        assert_eq!(cursor.doc_id(), None);
        assert_eq!(cursor.next_doc().unwrap(), Some(0));
        assert_eq!(cursor.freq(), 1);
        assert_eq!(cursor.next_position().unwrap(), Some(3));
        assert_eq!(cursor.next_position().unwrap(), None);
        assert_eq!(cursor.next_doc().unwrap(), Some(2));
        assert_eq!(cursor.freq(), 2);
        assert_eq!(cursor.next_position().unwrap(), Some(1));
        assert_eq!(cursor.next_position().unwrap(), Some(4));
        assert_eq!(cursor.next_position().unwrap(), None);
        assert_eq!(cursor.next_doc().unwrap(), None);

        // A field without positions yields documents only.
        let mut cursor = reader
            .postings_enum(1, terms.term_info(1, "rust").unwrap())
            .unwrap();
        assert_eq!(cursor.next_doc().unwrap(), Some(1));
        assert_eq!(cursor.freq(), 1);
        assert_eq!(cursor.next_position().unwrap(), None);
        assert_eq!(cursor.next_doc().unwrap(), None);

        // `next_doc` skips any unread positions of the current document.
        let mut cursor = reader
            .postings_enum(0, terms.term_info(0, "fox").unwrap())
            .unwrap();
        assert_eq!(cursor.next_doc().unwrap(), Some(0));
        assert_eq!(cursor.next_doc().unwrap(), Some(2));
        assert_eq!(cursor.freq(), 2);
        assert_eq!(cursor.next_position().unwrap(), Some(1));
        assert_eq!(cursor.next_position().unwrap(), Some(4));
    }

    #[test]
    fn a_wrong_length_bounds_the_read() {
        let written = write_all(&sample()).unwrap();
        let reader = PostingsReader::open(Box::new(ByteArrayDataInput::new(written.pst))).unwrap();
        let terms =
            TermsDictReader::open(written.terms.tim, &written.terms.tmd, &written.terms.tip)
                .unwrap();

        // A too-short length cuts the record off, so decoding fails cleanly.
        let mut info = terms.term_info(0, "fox").unwrap();
        info.length = 1;
        assert!(reader.postings(0, info).is_err());
        info.length = 0;
        assert!(reader.postings(0, info).is_err());

        // A negative length is rejected outright.
        info.length = -1;
        assert!(reader.postings_enum(0, info).is_err());
    }

    #[test]
    fn malformed_postings_are_rejected_before_encoding() {
        // Positions must line up with the frequency.
        let mut field = FieldPostings {
            field_number: 0,
            has_positions: true,
            terms: BTreeMap::new(),
        };
        field.terms.insert(
            "t".to_string(),
            vec![Posting {
                doc: 0,
                freq: 2,
                positions: vec![1],
            }],
        );
        assert!(write_all(&[field]).is_err());

        // Documents must be in ascending order.
        let mut field = FieldPostings {
            field_number: 0,
            has_positions: false,
            terms: BTreeMap::new(),
        };
        field.terms.insert(
            "t".to_string(),
            vec![
                Posting {
                    doc: 2,
                    freq: 1,
                    positions: Vec::new(),
                },
                Posting {
                    doc: 1,
                    freq: 1,
                    positions: Vec::new(),
                },
            ],
        );
        assert!(write_all(&[field]).is_err());
    }
}
