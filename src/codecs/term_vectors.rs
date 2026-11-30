//! The term vectors file format.
//!
//! Term vectors are a per-document, per-field summary of the terms a document
//! contains, with their frequencies and positions — essentially the document's
//! own inverted index. Lucene's `TermVectorsFormat`; this ruscene-native layout
//! stores, for every field that has term vectors, one vector per document.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

/// Codec name written into a term vectors file header.
pub const TERM_VECTORS_CODEC: &str = "RusceneTermVectors";

/// On-disk version of the term vectors layout.
pub const TERM_VECTORS_VERSION: i32 = 1;

/// One term in a document's term vector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermVectorTerm {
    /// The term text.
    pub term: String,
    /// How many times the term occurs in the document.
    pub freq: i32,
    /// The term's positions, ascending.
    pub positions: Vec<i32>,
}

/// A document's term vector for one field: its terms, sorted by term text.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TermVector {
    /// The document's terms, sorted by term text.
    pub terms: Vec<TermVectorTerm>,
}

impl TermVector {
    /// Whether the document has no terms in this field.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// The number of distinct terms in the vector.
    pub fn len(&self) -> usize {
        self.terms.len()
    }
}

/// Writes the term vectors payload (framing excluded).
///
/// `vectors` maps a field number to one [`TermVector`] per document.
pub fn write(out: &mut dyn DataOutput, vectors: &BTreeMap<i32, Vec<TermVector>>) -> Result<()> {
    out.write_vint(vectors.len() as i32)?;
    for (field_number, docs) in vectors {
        out.write_vint(*field_number)?;
        out.write_vint(docs.len() as i32)?;
        for vector in docs {
            out.write_vint(vector.terms.len() as i32)?;
            for term in &vector.terms {
                out.write_string(&term.term)?;
                out.write_vint(term.freq)?;
                out.write_vint(term.positions.len() as i32)?;
                for position in &term.positions {
                    out.write_vint(*position)?;
                }
            }
        }
    }
    Ok(())
}

/// Reads a term vectors payload written by [`write()`].
pub fn read(input: &mut dyn DataInput) -> Result<BTreeMap<i32, Vec<TermVector>>> {
    let field_count = input.read_vint()?;
    if field_count < 0 {
        return Err(Error::corrupt(format!(
            "negative term vectors field count: {field_count}"
        )));
    }

    let mut vectors = BTreeMap::new();
    for _ in 0..field_count {
        let field_number = input.read_vint()?;
        let doc_count = input.read_vint()?;
        if doc_count < 0 {
            return Err(Error::corrupt(format!(
                "negative term vectors doc count: {doc_count}"
            )));
        }
        let mut docs = Vec::with_capacity(doc_count as usize);
        for _ in 0..doc_count {
            let term_count = input.read_vint()?;
            if term_count < 0 {
                return Err(Error::corrupt(format!(
                    "negative term count in term vector: {term_count}"
                )));
            }
            let mut terms = Vec::with_capacity(term_count as usize);
            for _ in 0..term_count {
                let term = input.read_string()?;
                let freq = input.read_vint()?;
                let position_count = input.read_vint()?;
                if position_count < 0 {
                    return Err(Error::corrupt(format!(
                        "negative position count in term vector: {position_count}"
                    )));
                }
                let mut positions = Vec::with_capacity(position_count as usize);
                for _ in 0..position_count {
                    positions.push(input.read_vint()?);
                }
                terms.push(TermVectorTerm {
                    term,
                    freq,
                    positions,
                });
            }
            docs.push(TermVector { terms });
        }
        vectors.insert(field_number, docs);
    }
    Ok(vectors)
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    #[test]
    fn roundtrip_preserves_vectors() {
        let mut vectors = BTreeMap::new();
        vectors.insert(
            0,
            vec![
                TermVector {
                    terms: vec![
                        TermVectorTerm {
                            term: "fox".to_string(),
                            freq: 2,
                            positions: vec![0, 2],
                        },
                        TermVectorTerm {
                            term: "quick".to_string(),
                            freq: 1,
                            positions: vec![1],
                        },
                    ],
                },
                TermVector::default(),
            ],
        );
        vectors.insert(3, vec![TermVector::default()]);

        let mut out = ByteArrayDataOutput::new();
        write(&mut out, &vectors).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(read(&mut input).unwrap(), vectors);
    }
}
