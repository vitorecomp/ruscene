//! Merging several segments into one.
//!
//! This port merges at the posting level: it reads each field's term dictionary
//! and postings from an [`IndexReader`] and rebuilds a single [`SegmentData`].
//! Deleted documents are dropped, so the merged segment is compact: document ids
//! are remapped to a dense, live-only range.

use std::collections::BTreeMap;

use crate::codecs::{
    DocValuesColumn, FieldPoints, FieldPostings, FieldVectors, Posting, TermVector, sorted_column,
    sorted_set_column,
};
use crate::error::Result;

use super::{
    DocValuesType, FieldInfos, FieldNumbers, IndexOptions, IndexReader, SegmentData, VectorEncoding,
};

/// Reads every segment in `reader` and produces the data for one merged segment.
pub fn merge_segments(reader: &IndexReader) -> Result<SegmentData> {
    let max_doc = reader.max_doc();

    // Map every live document to a dense id, dropping deleted ones.
    let mut doc_map = vec![-1i32; max_doc as usize];
    let mut merged_max_doc = 0i32;
    for doc in 0..max_doc {
        if !reader.is_deleted(doc) {
            doc_map[doc as usize] = merged_max_doc;
            merged_max_doc += 1;
        }
    }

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
    let mut term_vectors = BTreeMap::new();
    let mut doc_values = BTreeMap::new();
    let mut points = Vec::new();
    let mut vectors = Vec::new();
    for name in &names {
        let info = reader
            .field_info(name)
            .expect("field name present in some segment");
        let Some(number) = numbers.number(name) else {
            continue;
        };

        if info.is_indexed() {
            let write_freqs = info.index_options().subsumes(IndexOptions::DocsAndFreqs);
            let has_positions = info
                .index_options()
                .subsumes(IndexOptions::DocsAndFreqsAndPositions);
            let mut terms = BTreeMap::new();
            for term in reader.terms(name) {
                let list = reader
                    .postings_with_payloads(name, &term)?
                    .into_iter()
                    .filter_map(|posting| {
                        let merged = doc_map[posting.doc as usize];
                        (merged >= 0).then_some(Posting {
                            doc: merged,
                            ..posting
                        })
                    })
                    .collect();
                terms.insert(term, list);
            }
            postings.push(FieldPostings {
                field_number: number,
                write_freqs,
                has_positions,
                has_payloads: info.has_payloads(),
                terms,
            });
        }

        if info.has_norms() {
            let mut bytes = vec![0u8; merged_max_doc as usize];
            for doc in 0..max_doc {
                let merged = doc_map[doc as usize];
                if merged >= 0
                    && let Some(norm) = reader.norms(doc, name)
                {
                    bytes[merged as usize] = norm;
                }
            }
            norms.insert(number, bytes);
        }

        if info.has_term_vectors() {
            let mut docs = vec![TermVector::default(); merged_max_doc as usize];
            for doc in 0..max_doc {
                let merged = doc_map[doc as usize];
                if merged >= 0
                    && let Some(vector) = reader.term_vector(doc, name)
                {
                    docs[merged as usize] = vector.clone();
                }
            }
            term_vectors.insert(number, docs);
        }

        match info.doc_values_type() {
            DocValuesType::None => {}
            DocValuesType::Numeric => {
                let mut values = vec![None; merged_max_doc as usize];
                for doc in 0..max_doc {
                    let merged = doc_map[doc as usize];
                    if merged >= 0
                        && let Some(value) = reader.numeric_doc_value(doc, name)
                    {
                        values[merged as usize] = Some(value);
                    }
                }
                doc_values.insert(number, DocValuesColumn::Numeric(values));
            }
            DocValuesType::Binary => {
                let mut values = vec![Vec::new(); merged_max_doc as usize];
                for doc in 0..max_doc {
                    let merged = doc_map[doc as usize];
                    if merged >= 0
                        && let Some(value) = reader.binary_doc_value(doc, name)
                    {
                        values[merged as usize] = value.to_vec();
                    }
                }
                doc_values.insert(number, DocValuesColumn::Binary(values));
            }
            DocValuesType::Sorted => {
                let mut values = vec![None; merged_max_doc as usize];
                for doc in 0..max_doc {
                    let merged = doc_map[doc as usize];
                    if merged >= 0
                        && let Some(value) = reader.sorted_doc_value(doc, name)
                    {
                        values[merged as usize] = Some(value.to_string());
                    }
                }
                doc_values.insert(number, sorted_column(values));
            }
            DocValuesType::SortedNumeric => {
                let mut values = vec![Vec::new(); merged_max_doc as usize];
                for doc in 0..max_doc {
                    let merged = doc_map[doc as usize];
                    if merged >= 0 {
                        values[merged as usize] = reader.sorted_numeric_doc_values(doc, name);
                    }
                }
                doc_values.insert(number, DocValuesColumn::SortedNumeric(values));
            }
            DocValuesType::SortedSet => {
                let mut values = vec![Vec::new(); merged_max_doc as usize];
                for doc in 0..max_doc {
                    let merged = doc_map[doc as usize];
                    if merged >= 0 {
                        values[merged as usize] = reader
                            .sorted_set_doc_values(doc, name)
                            .into_iter()
                            .map(str::to_string)
                            .collect();
                    }
                }
                doc_values.insert(number, sorted_set_column(values));
            }
        }

        if let Some(config) = reader.points_config(name) {
            // `reader.points` is sorted by global doc, so the remapped points
            // stay in ascending order for the merged BKD writer.
            let field_points = reader
                .points(name)
                .into_iter()
                .filter_map(|(doc, value)| {
                    let merged = doc_map[doc as usize];
                    (merged >= 0).then_some((value, merged))
                })
                .collect();
            points.push(FieldPoints {
                field_number: number,
                config,
                points: field_points,
            });
        }

        if let Some(dims) = info.vector_dimensions() {
            let encoding = info.vector_encoding().unwrap_or(VectorEncoding::Float32);
            let similarity = info
                .vector_similarity()
                .expect("a vector field records its similarity");
            let mut field_vectors = Vec::new();
            if let Some(source) = reader.vector_values(name) {
                for (doc, vector) in source.into_iter().enumerate() {
                    let Some(vector) = vector else {
                        continue;
                    };
                    let merged = doc_map[doc];
                    if merged >= 0 {
                        field_vectors.push((vector, merged));
                    }
                }
            }
            vectors.push(FieldVectors {
                field_number: number,
                dims,
                encoding,
                similarity,
                vectors: field_vectors,
            });
        }
    }

    let stored = (0..max_doc)
        .filter(|&doc| doc_map[doc as usize] >= 0)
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
        term_vectors,
        doc_values,
        points,
        vectors,
        max_doc: merged_max_doc,
    })
}
