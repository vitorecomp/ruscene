//! Merging several segments into one.
//!
//! This port merges at the posting level: it reads each field's term dictionary
//! and postings from an [`IndexReader`] and rebuilds a single [`SegmentData`].
//! Document ids are preserved (the merged segment contains every input document
//! in the same global order), so no remapping is needed.

use std::collections::BTreeMap;

use crate::codecs::{FieldPostings, Posting};
use crate::error::Result;

use super::{FieldInfos, FieldNumbers, IndexOptions, IndexReader, SegmentData};

/// Reads every segment in `reader` and produces the data for one merged segment.
pub fn merge_segments(reader: &IndexReader) -> Result<SegmentData> {
    let max_doc = reader.max_doc();
    let names = reader.field_names();

    // Re-number the union of fields under one fresh, stable numbering.
    let mut numbers = FieldNumbers::new();
    let mut infos = Vec::with_capacity(names.len());
    for name in &names {
        let source = reader
            .field_info(name)
            .expect("field name present in some segment");
        let number = numbers.add_or_get(name);
        infos.push(source.clone().with_number(number));
    }
    let field_infos = FieldInfos::new(infos)?;

    let mut postings = Vec::new();
    let mut norms = BTreeMap::new();
    for name in &names {
        let info = reader
            .field_info(name)
            .expect("field name present in some segment");
        let Some(number) = numbers.number(name) else {
            continue;
        };

        if info.is_indexed() {
            let has_positions = info
                .index_options()
                .subsumes(IndexOptions::DocsAndFreqsAndPositions);
            let mut terms = BTreeMap::new();
            for term in reader.terms(name) {
                let list = reader
                    .postings_detailed(name, &term)?
                    .into_iter()
                    .map(|(doc, freq, positions)| Posting {
                        doc,
                        freq,
                        positions,
                    })
                    .collect();
                terms.insert(term, list);
            }
            postings.push(FieldPostings {
                field_number: number,
                has_positions,
                terms,
            });
        }

        if info.has_norms() {
            let mut bytes = vec![0u8; max_doc as usize];
            for (doc, byte) in bytes.iter_mut().enumerate() {
                if let Some(norm) = reader.norms(doc as i32, name) {
                    *byte = norm;
                }
            }
            norms.insert(number, bytes);
        }
    }

    let stored = (0..max_doc)
        .map(|doc| {
            reader
                .document(doc)
                .map(<[(String, String)]>::to_vec)
                .unwrap_or_default()
        })
        .collect();

    Ok(SegmentData {
        field_infos,
        postings,
        stored,
        norms,
        max_doc,
    })
}
