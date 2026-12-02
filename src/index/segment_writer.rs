//! The in-memory document buffer for one segment.
//!
//! Roughly Lucene's `DocumentsWriterPerThread` for the parts that matter here:
//! it ingests [`Document`]s, tokenizes their indexed fields, and accumulates an
//! inverted index (terms to postings), stored fields and norms until
//! [`IndexWriter::commit`](super::IndexWriter::commit) flushes them to disk.

use std::collections::BTreeMap;

use crate::analysis::{Analyzer, StandardAnalyzer};
use crate::codecs::{
    DocValuesColumn, FieldPoints, FieldPostings, FieldVectors, Posting, TermVector, TermVectorTerm,
    sorted_column, sorted_set_column,
};
use crate::document::{Document, Field, FieldType};
use crate::error::{Error, Result};
use crate::util::BytesRef;
use crate::util::bkd::BKDConfig;
use crate::util::numeric::{
    double_to_sortable_bytes, float_to_sortable_bytes, int_to_sortable_bytes,
    long_to_sortable_bytes,
};

use super::{
    DocValuesType, FieldInfo, FieldInfos, FieldNumbers, IndexOptions, VectorEncoding,
    VectorSimilarityFunction,
};

/// Per-document term frequencies and positions, keyed by term text.
type TermFrequencies = BTreeMap<String, (i32, Vec<i32>)>;

/// Packed points buffered for one field, with their configuration and docs.
type PointsBuffer = BTreeMap<i32, (BKDConfig, Vec<(Vec<u8>, i32)>)>;

/// Dense vectors buffered for one field, with their dimensions and similarity.
struct VectorBuffer {
    dims: usize,
    encoding: VectorEncoding,
    similarity: VectorSimilarityFunction,
    vectors: Vec<(Vec<f32>, i32)>,
}

/// In-memory doc values for one field while a segment is being built.
enum DocValuesBuffer {
    Numeric(Vec<Option<i64>>),
    Binary(Vec<Vec<u8>>),
    Sorted(Vec<Option<String>>),
    SortedNumeric(Vec<Vec<i64>>),
    SortedSet(Vec<Vec<String>>),
}

/// The immutable bundle of data extracted from a buffer, ready to be written.
#[derive(Clone, Debug)]
pub struct SegmentData {
    /// Field metadata for the segment.
    pub field_infos: FieldInfos,
    /// Inverted index, one entry per field that has postings.
    pub postings: Vec<FieldPostings>,
    /// Stored fields, indexed by document id.
    pub stored: Vec<Vec<(String, String)>>,
    /// Norm bytes per field number, one per document.
    pub norms: BTreeMap<i32, Vec<u8>>,
    /// Term vectors per field number, one entry per document.
    pub term_vectors: BTreeMap<i32, Vec<TermVector>>,
    /// Doc values per field number.
    pub doc_values: BTreeMap<i32, DocValuesColumn>,
    /// Points per field, ready for the BKD-backed points format.
    pub points: Vec<FieldPoints>,
    /// Dense vectors per field, ready for the flat vector values format.
    pub vectors: Vec<FieldVectors>,
    /// The number of documents buffered.
    pub max_doc: i32,
}

/// Buffers documents and builds their inverted index in memory.
pub struct SegmentWriter {
    analyzer: Box<dyn Analyzer>,
    numbers: FieldNumbers,
    infos: Vec<FieldInfo>,
    postings: BTreeMap<i32, BTreeMap<String, Vec<Posting>>>,
    stored: Vec<Vec<(String, String)>>,
    norms: BTreeMap<i32, Vec<u8>>,
    term_vectors: BTreeMap<i32, Vec<TermFrequencies>>,
    doc_values: BTreeMap<i32, DocValuesBuffer>,
    points: PointsBuffer,
    vectors: BTreeMap<i32, VectorBuffer>,
    doc_count: i32,
}

impl Default for SegmentWriter {
    fn default() -> Self {
        SegmentWriter::new()
    }
}

impl SegmentWriter {
    /// Creates an empty buffer using the default analyzer.
    pub fn new() -> Self {
        SegmentWriter::with_analyzer(Box::new(StandardAnalyzer::new()))
    }

    /// Creates an empty buffer using `analyzer`.
    pub fn with_analyzer(analyzer: Box<dyn Analyzer>) -> Self {
        SegmentWriter {
            analyzer,
            numbers: FieldNumbers::new(),
            infos: Vec::new(),
            postings: BTreeMap::new(),
            stored: Vec::new(),
            norms: BTreeMap::new(),
            term_vectors: BTreeMap::new(),
            doc_values: BTreeMap::new(),
            points: BTreeMap::new(),
            vectors: BTreeMap::new(),
            doc_count: 0,
        }
    }

    /// The number of documents buffered so far.
    pub fn doc_count(&self) -> i32 {
        self.doc_count
    }

    /// Whether nothing has been buffered.
    pub fn is_empty(&self) -> bool {
        self.doc_count == 0
    }

    /// Analyzes and buffers `document`.
    pub fn add_document(&mut self, document: &Document) -> Result<()> {
        self.stored.push(Vec::new());
        for field in document.fields() {
            self.add_field(field)?;
        }
        self.doc_count += 1;
        Ok(())
    }

    fn add_field(&mut self, field: &Field) -> Result<()> {
        let field_type = field.field_type();
        let number = self.field_number(field.name(), field_type)?;

        if field_type.is_indexed() {
            self.index_field(number, field, field_type)?;
        }
        if field_type.doc_values_type() != DocValuesType::None {
            self.add_doc_values(number, field, field_type.doc_values_type())?;
        }
        if field_type.has_points() {
            self.add_point(number, field, field_type)?;
        }
        if field_type.has_vector() {
            self.add_vector(number, field, field_type)?;
        }
        if field_type.is_stored() {
            self.stored[self.doc_count as usize]
                .push((field.name().to_string(), field.value().to_string()));
        }
        Ok(())
    }

    /// Returns (creating if needed) the number for `name`, recording its schema.
    ///
    /// A field name can appear in several fields of one document with different
    /// aspects — Lucene's `LatLonPoint` and `LatLonDocValuesField`, for
    /// instance, share a name and one [`FieldInfo`]. Each later field therefore
    /// merges its schema into the record rather than being ignored, and a
    /// conflicting doc values type is rejected.
    fn field_number(&mut self, name: &str, field_type: FieldType) -> Result<i32> {
        let number = self.numbers.add_or_get(name);
        if self.infos.iter().all(|info| info.name() != name) {
            self.infos
                .push(FieldInfo::new(name, number, field_type.index_options()));
        }
        let info = self
            .infos
            .iter_mut()
            .find(|info| info.name() == name)
            .expect("field info was just pushed");
        // Only a field that declares doc values updates the record: passing
        // `None` would clear a type an earlier field with the same name set.
        if field_type.doc_values_type() != DocValuesType::None {
            info.set_doc_values_type(field_type.doc_values_type())?;
        }
        if field_type.is_indexed() {
            if field_type.omits_norms() {
                info.set_omits_norms()?;
            }
            if field_type.stores_term_vectors() {
                info.set_store_term_vectors()?;
            }
            if field_type.stores_payloads() {
                info.set_store_payloads()?;
            }
        }
        if field_type.has_points() {
            info.put_attribute("points_dims", field_type.point_num_dims().to_string());
            info.put_attribute("points_bytes", field_type.point_bytes_per_dim().to_string());
        }
        if field_type.has_vector() {
            info.put_attribute("vector_dims", field_type.vector_dimensions().to_string());
            info.put_attribute(
                "vector_encoding",
                field_type.vector_encoding().code().to_string(),
            );
            info.put_attribute(
                "vector_similarity",
                field_type.vector_similarity().code().to_string(),
            );
        }
        Ok(number)
    }

    fn index_field(&mut self, number: i32, field: &Field, field_type: FieldType) -> Result<()> {
        let has_positions = field_type
            .index_options()
            .subsumes(IndexOptions::DocsAndFreqsAndPositions);

        let mut terms: Vec<(String, i32, Option<BytesRef>)> = Vec::new();
        if field_type.is_tokenized() {
            for token in self.analyzer.analyze(field.name(), field.value()) {
                terms.push((token.term, token.position, token.payload));
            }
        } else if !field.value().is_empty() {
            terms.push((field.value().to_string(), 0, None));
        }

        let store_payloads = has_positions && field_type.stores_payloads();
        let doc = self.doc_count;
        // A feature field packs its value into the term frequency, Lucene's
        // `TermFrequencyAttribute`; every other field counts its tokens.
        let initial_freq = field.term_frequency().unwrap_or(1);
        let postings = self.postings.entry(number).or_default();
        for (term, position, payload) in &terms {
            let list = postings.entry(term.clone()).or_default();
            match list.last_mut() {
                Some(posting) if posting.doc == doc => {
                    posting.freq += 1;
                    if has_positions {
                        posting.positions.push(*position);
                        if store_payloads {
                            posting.payloads.push(payload.clone());
                        }
                    }
                }
                _ => {
                    let positions = if has_positions {
                        vec![*position]
                    } else {
                        Vec::new()
                    };
                    let payloads = if store_payloads {
                        vec![payload.clone()]
                    } else {
                        Vec::new()
                    };
                    list.push(Posting {
                        doc,
                        freq: initial_freq,
                        positions,
                        payloads,
                    });
                }
            }
        }

        if !field_type.omits_norms() {
            let norms = self.norms.entry(number).or_default();
            norms.resize((doc + 1) as usize, 0);
            let length = norms[doc as usize] as i32 + terms.len() as i32;
            norms[doc as usize] = length.min(255) as u8;
        }

        if field_type.stores_term_vectors() {
            let per_field = self.term_vectors.entry(number).or_default();
            per_field.resize((doc + 1) as usize, BTreeMap::new());
            let entry = &mut per_field[doc as usize];
            for (term, position, _) in &terms {
                let vector = entry.entry(term.clone()).or_insert_with(|| (0, Vec::new()));
                vector.0 += 1;
                if has_positions {
                    vector.1.push(*position);
                }
            }
        }
        Ok(())
    }

    /// Records one document's doc value for a field, padding earlier documents.
    fn add_doc_values(
        &mut self,
        number: i32,
        field: &Field,
        doc_values_type: DocValuesType,
    ) -> Result<()> {
        let doc = self.doc_count as usize;
        let buffer = self
            .doc_values
            .entry(number)
            .or_insert_with(|| match doc_values_type {
                DocValuesType::Binary => DocValuesBuffer::Binary(Vec::new()),
                DocValuesType::Sorted => DocValuesBuffer::Sorted(Vec::new()),
                DocValuesType::SortedNumeric => DocValuesBuffer::SortedNumeric(Vec::new()),
                DocValuesType::SortedSet => DocValuesBuffer::SortedSet(Vec::new()),
                _ => DocValuesBuffer::Numeric(Vec::new()),
            });

        match (buffer, doc_values_type) {
            (DocValuesBuffer::Numeric(values), DocValuesType::Numeric) => {
                let parsed = field.value().parse::<i64>().map_err(|_| {
                    Error::illegal_argument(format!(
                        "numeric doc values field \"{}\" has non-numeric value \"{}\"",
                        field.name(),
                        field.value()
                    ))
                })?;
                values.resize(doc + 1, None);
                values[doc] = Some(parsed);
            }
            (DocValuesBuffer::Binary(values), DocValuesType::Binary) => {
                values.resize(doc + 1, Vec::new());
                values[doc] = if field.field_type().binary_doc_values() {
                    crate::document::binary_point::decode_hex(field.value())?
                } else {
                    field.value().as_bytes().to_vec()
                };
            }
            (DocValuesBuffer::Sorted(values), DocValuesType::Sorted) => {
                values.resize(doc + 1, None);
                values[doc] = Some(field.value().to_string());
            }
            (DocValuesBuffer::SortedNumeric(values), DocValuesType::SortedNumeric) => {
                let parsed = field.value().parse::<i64>().map_err(|_| {
                    Error::illegal_argument(format!(
                        "sorted numeric doc values field \"{}\" has non-numeric value \"{}\"",
                        field.name(),
                        field.value()
                    ))
                })?;
                values.resize(doc + 1, Vec::new());
                values[doc].push(parsed);
            }
            (DocValuesBuffer::SortedSet(values), DocValuesType::SortedSet) => {
                values.resize(doc + 1, Vec::new());
                values[doc].push(field.value().to_string());
            }
            _ => {
                return Err(Error::illegal_argument(format!(
                    "inconsistent doc values type for field \"{}\"",
                    field.name()
                )));
            }
        }
        Ok(())
    }

    /// Records one document's point value for a field.
    fn add_point(&mut self, number: i32, field: &Field, field_type: FieldType) -> Result<()> {
        let dims = field_type.point_num_dims();
        let bytes_per_dim = field_type.point_bytes_per_dim();
        let value = pack_point(
            field,
            dims,
            bytes_per_dim,
            field_type.points_are_floats(),
            field_type.points_are_binary(),
        )?;
        let doc = self.doc_count;
        let entry = self
            .points
            .entry(number)
            .or_insert_with(|| (BKDConfig::new(dims, bytes_per_dim), Vec::new()));
        if entry.0.num_dims != dims || entry.0.bytes_per_dim != bytes_per_dim {
            return Err(Error::illegal_argument(format!(
                "inconsistent point dimensions for field \"{}\"",
                field.name()
            )));
        }
        entry.1.push((value, doc));
        Ok(())
    }

    /// Records one document's vector value for a field.
    fn add_vector(&mut self, number: i32, field: &Field, field_type: FieldType) -> Result<()> {
        let dims = field_type.vector_dimensions();
        let encoding = field_type.vector_encoding();
        let similarity = field_type.vector_similarity();
        // Byte vectors are held internally as their exact integer value in an
        // `f32`, so both encodings share one buffer.
        let vector = match encoding {
            VectorEncoding::Float32 => {
                Field::decode_vector_f32(field.value(), dims).map_err(|reason| {
                    Error::illegal_argument(format!("vector field \"{}\": {reason}", field.name()))
                })?
            }
            VectorEncoding::Float16 => {
                Field::decode_vector_half(field.value(), dims).map_err(|reason| {
                    Error::illegal_argument(format!("vector field \"{}\": {reason}", field.name()))
                })?
            }
            VectorEncoding::Byte => Field::decode_vector_bytes(field.value(), dims)
                .map_err(|reason| {
                    Error::illegal_argument(format!("vector field \"{}\": {reason}", field.name()))
                })?
                .into_iter()
                .map(f32::from)
                .collect(),
        };
        let doc = self.doc_count;
        let entry = self.vectors.entry(number).or_insert_with(|| VectorBuffer {
            dims,
            encoding,
            similarity,
            vectors: Vec::new(),
        });
        if entry.dims != dims || entry.encoding != encoding || entry.similarity != similarity {
            return Err(Error::illegal_argument(format!(
                "inconsistent vector dimensions, encoding or similarity for field \"{}\"",
                field.name()
            )));
        }
        entry.vectors.push((vector, doc));
        Ok(())
    }

    /// Consumes the buffer, returning its data and resetting the writer.
    pub fn take(&mut self) -> Result<SegmentData> {
        let max_doc = self.doc_count;
        let has_positions_for = |number: i32| {
            self.infos
                .iter()
                .find(|info| info.number() == number)
                .is_some_and(|info| {
                    info.index_options()
                        .subsumes(IndexOptions::DocsAndFreqsAndPositions)
                })
        };
        let has_payloads_for = |number: i32| {
            self.infos
                .iter()
                .find(|info| info.number() == number)
                .is_some_and(|info| info.has_payloads())
        };
        let write_freqs_for = |number: i32| {
            self.infos
                .iter()
                .find(|info| info.number() == number)
                .is_some_and(|info| info.index_options().subsumes(IndexOptions::DocsAndFreqs))
        };

        let mut norms = std::mem::take(&mut self.norms);
        for bytes in norms.values_mut() {
            bytes.resize(max_doc as usize, 0);
        }

        let postings = std::mem::take(&mut self.postings)
            .into_iter()
            .map(|(field_number, terms)| FieldPostings {
                field_number,
                write_freqs: write_freqs_for(field_number),
                has_positions: has_positions_for(field_number),
                has_payloads: has_payloads_for(field_number),
                terms,
            })
            .collect();

        let field_infos = FieldInfos::new(std::mem::take(&mut self.infos))?;
        let stored = std::mem::take(&mut self.stored);

        let term_vectors: BTreeMap<i32, Vec<TermVector>> = std::mem::take(&mut self.term_vectors)
            .into_iter()
            .map(|(field_number, mut docs)| {
                docs.resize(max_doc as usize, BTreeMap::new());
                let vectors = docs
                    .into_iter()
                    .map(|doc| TermVector {
                        terms: doc
                            .into_iter()
                            .map(|(term, (freq, positions))| TermVectorTerm {
                                term,
                                freq,
                                positions,
                            })
                            .collect(),
                    })
                    .collect();
                (field_number, vectors)
            })
            .collect();

        let doc_values: BTreeMap<i32, DocValuesColumn> = std::mem::take(&mut self.doc_values)
            .into_iter()
            .map(|(field_number, buffer)| {
                let column = match buffer {
                    DocValuesBuffer::Numeric(mut values) => {
                        values.resize(max_doc as usize, None);
                        DocValuesColumn::Numeric(values)
                    }
                    DocValuesBuffer::Binary(mut values) => {
                        values.resize(max_doc as usize, Vec::new());
                        DocValuesColumn::Binary(values)
                    }
                    DocValuesBuffer::Sorted(mut values) => {
                        values.resize(max_doc as usize, None);
                        sorted_column(values)
                    }
                    DocValuesBuffer::SortedNumeric(mut values) => {
                        values.resize(max_doc as usize, Vec::new());
                        for doc in &mut values {
                            doc.sort_unstable();
                        }
                        DocValuesColumn::SortedNumeric(values)
                    }
                    DocValuesBuffer::SortedSet(mut values) => {
                        values.resize(max_doc as usize, Vec::new());
                        sorted_set_column(values)
                    }
                };
                (field_number, column)
            })
            .collect();

        let points = std::mem::take(&mut self.points)
            .into_iter()
            .map(|(field_number, (config, points))| FieldPoints {
                field_number,
                config,
                points,
            })
            .collect();

        let vectors = std::mem::take(&mut self.vectors)
            .into_iter()
            .map(|(field_number, buffer)| FieldVectors {
                field_number,
                dims: buffer.dims,
                encoding: buffer.encoding,
                similarity: buffer.similarity,
                vectors: buffer.vectors,
            })
            .collect();

        self.numbers = FieldNumbers::new();
        self.doc_count = 0;

        Ok(SegmentData {
            field_infos,
            postings,
            stored,
            norms,
            term_vectors,
            doc_values,
            points,
            vectors,
            max_doc,
        })
    }
}

/// Packs a points field's value into the sortable bytes the BKD tree stores.
///
/// A single-dimension field carries one number; a multi-dimensional field
/// carries its dimensions joined by `,`. Each dimension is stored through the
/// order-preserving encoding for its width, so the packed point sorts the same
/// way as the value it came from. Quantized dimensions — a latitude/longitude
/// pair or a tessellated triangle — arrive as the integers their encoder
/// produced instead of the original doubles, which is what Lucene writes too.
fn pack_point(
    field: &Field,
    num_dims: usize,
    bytes_per_dim: usize,
    point_float: bool,
    point_binary: bool,
) -> Result<Vec<u8>> {
    if num_dims == 0 {
        return Err(Error::illegal_argument(format!(
            "points field \"{}\" declares no dimensions",
            field.name()
        )));
    }
    let text = field.value();
    let mut dims = text.split(',');
    let mut packed = Vec::with_capacity(num_dims * bytes_per_dim);
    for _ in 0..num_dims {
        let Some(dim) = dims.next() else {
            return Err(Error::illegal_argument(format!(
                "points field \"{}\" declares {num_dims} dimensions but its value \"{text}\" \
                 has fewer",
                field.name()
            )));
        };
        let dim = dim.trim();
        // A binary point's dimension is the raw bytes it was given, carried as
        // hex; Lucene's `BinaryPoint` takes them verbatim.
        if point_binary {
            let bytes = crate::document::binary_point::decode_hex(dim).map_err(|_| {
                Error::illegal_argument(format!(
                    "binary points field \"{}\" has a non-hex value \"{}\"",
                    field.name(),
                    field.value()
                ))
            })?;
            if bytes.len() != bytes_per_dim {
                return Err(Error::illegal_argument(format!(
                    "binary points field \"{}\" declares {bytes_per_dim} bytes per dimension \
                     but its value \"{text}\" holds {}",
                    field.name(),
                    bytes.len()
                )));
            }
            packed.extend_from_slice(&bytes);
            continue;
        }
        match bytes_per_dim {
            4 => {
                if point_float {
                    let value = dim.parse::<f32>().map_err(|_| {
                        Error::illegal_argument(format!(
                            "float points field \"{}\" has a non-float value \"{}\"",
                            field.name(),
                            field.value()
                        ))
                    })?;
                    packed.extend_from_slice(&float_to_sortable_bytes(value));
                } else {
                    let value = dim.parse::<i32>().map_err(|_| {
                        Error::illegal_argument(format!(
                            "int points field \"{}\" has a non-integer value \"{}\"",
                            field.name(),
                            field.value()
                        ))
                    })?;
                    packed.extend_from_slice(&int_to_sortable_bytes(value));
                }
            }
            8 => {
                if point_float {
                    let value = dim.parse::<f64>().map_err(|_| {
                        Error::illegal_argument(format!(
                            "double points field \"{}\" has a non-float value \"{}\"",
                            field.name(),
                            field.value()
                        ))
                    })?;
                    packed.extend_from_slice(&double_to_sortable_bytes(value));
                } else {
                    let value = dim.parse::<i64>().map_err(|_| {
                        Error::illegal_argument(format!(
                            "long points field \"{}\" has a non-integer value \"{}\"",
                            field.name(),
                            field.value()
                        ))
                    })?;
                    packed.extend_from_slice(&long_to_sortable_bytes(value));
                }
            }
            // A 128-bit internet address, Lucene's `InetAddressPoint`: the
            // value is an IP literal, widened to its IPv6-mapped 16 bytes.
            16 => {
                let value = dim.parse::<std::net::IpAddr>().map_err(|_| {
                    Error::illegal_argument(format!(
                        "address points field \"{}\" has a non-address value \"{}\"",
                        field.name(),
                        field.value()
                    ))
                })?;
                packed.extend_from_slice(&crate::document::inet_address_point::encode(value));
            }
            other => {
                return Err(Error::illegal_argument(format!(
                    "unsupported point width {other} for field \"{}\"",
                    field.name()
                )));
            }
        }
    }
    if dims.next().is_some() {
        return Err(Error::illegal_argument(format!(
            "points field \"{}\" declares {num_dims} dimensions but its value \"{text}\" has more",
            field.name()
        )));
    }
    Ok(packed)
}

#[cfg(test)]
mod tests {
    use crate::codecs::vector_values;
    use crate::document::Document;
    use crate::document::Field;

    use super::*;

    #[test]
    fn accumulates_postings_and_stored_fields() {
        let mut writer = SegmentWriter::new();
        let mut doc = Document::new();
        doc.add(Field::text("body", "the quick brown fox"));
        doc.add(Field::string("tag", "rust"));
        doc.add(Field::stored("title", "First"));
        writer.add_document(&doc).unwrap();

        let data = writer.take().unwrap();
        assert_eq!(data.max_doc, 1);

        let body = data
            .postings
            .iter()
            .find(|field| field.field_number == 0)
            .unwrap();
        assert!(body.has_positions);
        assert_eq!(body.terms["fox"][0].positions, vec![3]);
        assert_eq!(body.terms.len(), 4);

        let tag = data
            .postings
            .iter()
            .find(|field| field.field_number == 1)
            .unwrap();
        assert!(!tag.has_positions);
        assert_eq!(tag.terms["rust"][0].freq, 1);

        assert_eq!(
            data.stored[0],
            vec![("title".to_string(), "First".to_string())]
        );
    }

    #[test]
    fn repeated_terms_accumulate_frequencies() {
        let mut writer = SegmentWriter::new();
        let mut doc = Document::new();
        doc.add(Field::text("body", "fox fox"));
        writer.add_document(&doc).unwrap();

        let data = writer.take().unwrap();
        let body = &data.postings[0];
        assert_eq!(body.terms["fox"][0].freq, 2);
        assert_eq!(body.terms["fox"][0].positions, vec![0, 1]);
    }

    #[test]
    fn take_resets_the_writer() {
        let mut writer = SegmentWriter::new();
        let mut doc = Document::new();
        doc.add(Field::text("body", "hello"));
        writer.add_document(&doc).unwrap();
        writer.take().unwrap();

        assert_eq!(writer.doc_count(), 0);
        assert!(writer.is_empty());
        let data = writer.take().unwrap();
        assert_eq!(data.max_doc, 0);
    }

    #[test]
    fn collects_dense_vectors_per_document() {
        let mut writer = SegmentWriter::new();
        let mut first = Document::new();
        first.add(Field::vector(
            "v",
            &[1.0, -2.0, 3.5],
            VectorSimilarityFunction::Cosine,
        ));
        writer.add_document(&first).unwrap();
        let mut second = Document::new();
        second.add(Field::vector(
            "v",
            &[0.0, 0.5, f32::NAN],
            VectorSimilarityFunction::Cosine,
        ));
        writer.add_document(&second).unwrap();

        let data = writer.take().unwrap();
        assert_eq!(data.vectors.len(), 1);
        let field = &data.vectors[0];
        assert_eq!(field.dims, 3);
        assert_eq!(field.similarity, VectorSimilarityFunction::Cosine);
        assert_eq!(field.vectors.len(), 2);
        assert_eq!(field.vectors[0], (vec![1.0f32, -2.0, 3.5], 0));
        assert_eq!(field.vectors[1].1, 1);
        assert!(field.vectors[1].0[2].is_nan());

        // The codec round-trips the segment's vectors.
        let files = vector_values::write_all(&data.vectors).unwrap();
        let reader = vector_values::VectorValuesReader::open(&files.vem, &files.vec).unwrap();
        assert_eq!(reader.dims(field.field_number), Some(3));
        assert_eq!(
            reader.vector(field.field_number, 0),
            Some(vec![1.0f32, -2.0, 3.5])
        );
        assert_eq!(reader.vector(field.field_number, 1).unwrap()[0], 0.0);
    }

    #[test]
    fn rejects_inconsistent_vector_dimensions() {
        let mut writer = SegmentWriter::new();
        let mut first = Document::new();
        first.add(Field::vector(
            "v",
            &[1.0, 2.0],
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(&first).unwrap();

        let mut second = Document::new();
        second.add(Field::vector(
            "v",
            &[1.0, 2.0, 3.0],
            VectorSimilarityFunction::Euclidean,
        ));
        assert!(writer.add_document(&second).is_err());
    }
}
