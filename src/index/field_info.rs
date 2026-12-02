//! Per-field indexing metadata, Lucene's `FieldInfo`.
//!
//! A [`FieldInfo`] records how a single field is indexed: whether its terms are
//! stored as vectors, whether norms are omitted, how positions/offsets are
//! stored, whether it has doc values, and any codec attributes attached to it.
//! Every segment has its own set of field infos, collected in
//! [`FieldInfos`](crate::index::FieldInfos).
//!
//! The serialized form is Lucene's `Lucene94FieldInfosFormat` per-field layout.
//! Points and vector descriptions live in the attribute map as the
//! `points_*`/`vector_*` keys but are written as Lucene's structured
//! `pointDataDimensionCount` and `vectorDimension` fields; the per-field codec
//! attributes Lucene's `PerField*Format` wrappers record are derived by the
//! writer and dropped by the reader.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

use super::{VectorEncoding, VectorSimilarityFunction};

/// Bit flags packed into the `bits` byte of a serialized [`FieldInfo`],
/// Lucene's `Lucene94FieldInfosFormat` constants.
const BIT_STORE_TERM_VECTOR: u8 = 0x01;
const BIT_OMIT_NORMS: u8 = 0x02;
const BIT_STORE_PAYLOADS: u8 = 0x04;

/// The `docValuesSkipIndex` byte: ruscene records no skip index, so the field
/// is always `NONE` (`0`).
const DOC_VALUE_SKIP_INDEX_NONE: u8 = 0x00;

/// Attributes that describe a points field. Lucene writes these as structured
/// fields in the `.fnm` entry rather than as codec attributes; ruscene keeps
/// them in the attribute map (see [`FieldInfo::points_dimensions`]).
const POINTS_DIMS: &str = "points_dims";
const POINTS_BYTES: &str = "points_bytes";

/// Attributes that describe a dense vector field, held in the attribute map for
/// the same reason as the points attributes above.
const VECTOR_DIMS: &str = "vector_dims";
const VECTOR_ENCODING: &str = "vector_encoding";
const VECTOR_SIMILARITY: &str = "vector_similarity";

/// The per-field codec attributes Lucene's `PerFieldPostingsFormat`,
/// `PerFieldDocValuesFormat` and `PerFieldKnnVectorsFormat` record on every
/// field they own. They name the concrete format and the shared-file suffix; the
/// writer derives them from the field's shape and the reader drops them, since
/// ruscene picks the format structurally.
const PER_FIELD_CODEC_ATTRIBUTES: [&str; 6] = [
    "PerFieldPostingsFormat.format",
    "PerFieldPostingsFormat.suffix",
    "PerFieldDocValuesFormat.format",
    "PerFieldDocValuesFormat.suffix",
    "PerFieldKnnVectorsFormat.format",
    "PerFieldKnnVectorsFormat.suffix",
];

/// The postings format name Lucene's `Lucene104Codec` records, matching
/// `Lucene104PostingsFormat.NAME`.
const POSTINGS_FORMAT_NAME: &str = "Lucene104";

/// The doc values format name Lucene's `Lucene104Codec` records, matching
/// `Lucene90DocValuesFormat.NAME`.
const DOC_VALUES_FORMAT_NAME: &str = "Lucene90";

/// The vector format name Lucene's `Lucene104Codec` records.
const KNN_VECTORS_FORMAT_NAME: &str = "Lucene99HnswVectorsFormat";

/// The single group suffix the per-field wrappers start at.
const PER_FIELD_SUFFIX: &str = "0";

/// How much term-level information is indexed for a field.
///
/// The variants are ordered by how much they include, so
/// [`IndexOptions::subsumes`] is simply an ordinal comparison. The numeric ids
/// match Lucene's enum ordinals so the wire format stays recognizable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IndexOptions {
    /// The field is not indexed; only stored values (if any) exist.
    None,
    /// Only the set of documents containing each term is indexed.
    Docs,
    /// Documents and term frequencies are indexed.
    DocsAndFreqs,
    /// Documents, frequencies and positions are indexed.
    DocsAndFreqsAndPositions,
    /// Documents, frequencies, positions and offsets are indexed.
    DocsAndFreqsAndPositionsAndOffsets,
}

impl IndexOptions {
    /// The on-disk id of this variant.
    pub const fn id(self) -> u8 {
        match self {
            IndexOptions::None => 0,
            IndexOptions::Docs => 1,
            IndexOptions::DocsAndFreqs => 2,
            IndexOptions::DocsAndFreqsAndPositions => 3,
            IndexOptions::DocsAndFreqsAndPositionsAndOffsets => 4,
        }
    }

    /// Decodes an id written by [`IndexOptions::id`].
    pub fn from_id(id: u8) -> Result<Self> {
        match id {
            0 => Ok(IndexOptions::None),
            1 => Ok(IndexOptions::Docs),
            2 => Ok(IndexOptions::DocsAndFreqs),
            3 => Ok(IndexOptions::DocsAndFreqsAndPositions),
            4 => Ok(IndexOptions::DocsAndFreqsAndPositionsAndOffsets),
            other => Err(Error::corrupt(format!("invalid IndexOptions id: {other}"))),
        }
    }

    /// Returns `true` if this option includes at least everything `other` does.
    pub const fn subsumes(self, other: IndexOptions) -> bool {
        self.id() >= other.id()
    }

    /// Returns `true` unless the field is not indexed at all.
    pub const fn is_indexed(self) -> bool {
        !matches!(self, IndexOptions::None)
    }
}

/// How doc values are encoded for a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocValuesType {
    /// The field has no doc values.
    None,
    /// A single numeric value per document.
    Numeric,
    /// A single binary value per document.
    Binary,
    /// A single `BytesRef` value per document, sorted.
    Sorted,
    /// One or more numeric values per document.
    SortedNumeric,
    /// One or more `BytesRef` values per document.
    SortedSet,
}

impl DocValuesType {
    /// The on-disk id of this variant.
    pub const fn id(self) -> u8 {
        match self {
            DocValuesType::None => 0,
            DocValuesType::Numeric => 1,
            DocValuesType::Binary => 2,
            DocValuesType::Sorted => 3,
            DocValuesType::SortedNumeric => 4,
            DocValuesType::SortedSet => 5,
        }
    }

    /// Decodes an id written by [`DocValuesType::id`].
    pub fn from_id(id: u8) -> Result<Self> {
        match id {
            0 => Ok(DocValuesType::None),
            1 => Ok(DocValuesType::Numeric),
            2 => Ok(DocValuesType::Binary),
            3 => Ok(DocValuesType::Sorted),
            4 => Ok(DocValuesType::SortedNumeric),
            5 => Ok(DocValuesType::SortedSet),
            other => Err(Error::corrupt(format!("invalid DocValuesType id: {other}"))),
        }
    }
}

/// Everything the index needs to know about one field of a segment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldInfo {
    name: String,
    number: i32,
    store_term_vector: bool,
    omit_norms: bool,
    store_payloads: bool,
    index_options: IndexOptions,
    doc_values_type: DocValuesType,
    doc_values_gen: i64,
    attributes: BTreeMap<String, String>,
}

impl FieldInfo {
    /// Creates info for a field with the given name, number and index options.
    ///
    /// Optional aspects default to "off": no term vectors, norms present, no
    /// payloads, no doc values, and a doc-values generation of `-1`.
    pub fn new(name: impl Into<String>, number: i32, index_options: IndexOptions) -> Self {
        FieldInfo {
            name: name.into(),
            number,
            store_term_vector: false,
            omit_norms: false,
            store_payloads: false,
            index_options,
            doc_values_type: DocValuesType::None,
            doc_values_gen: -1,
            attributes: BTreeMap::new(),
        }
    }

    /// The field's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The field's internal number, unique within a segment.
    pub fn number(&self) -> i32 {
        self.number
    }

    /// Returns a copy of this info carrying a different field number.
    ///
    /// Used when merging segments, where the same field may have been numbered
    /// differently in each input segment.
    pub fn with_number(self, number: i32) -> FieldInfo {
        FieldInfo { number, ..self }
    }

    /// The indexing level of detail.
    pub fn index_options(&self) -> IndexOptions {
        self.index_options
    }

    /// Whether the field is indexed at all.
    pub fn is_indexed(&self) -> bool {
        self.index_options.is_indexed()
    }

    /// The doc values encoding, or [`DocValuesType::None`].
    pub fn doc_values_type(&self) -> DocValuesType {
        self.doc_values_type
    }

    /// The doc-values update generation, or `-1` if there are none.
    pub fn doc_values_gen(&self) -> i64 {
        self.doc_values_gen
    }

    /// Whether term vectors are stored for this field.
    pub fn has_term_vectors(&self) -> bool {
        self.store_term_vector
    }

    /// Whether norms are explicitly omitted for this field.
    pub fn omits_norms(&self) -> bool {
        self.omit_norms
    }

    /// Whether this field actually has norms.
    pub fn has_norms(&self) -> bool {
        self.is_indexed() && !self.omit_norms
    }

    /// Whether payloads are stored for this field.
    pub fn has_payloads(&self) -> bool {
        self.store_payloads
    }

    /// The number of vector dimensions recorded for this field, if any.
    pub fn vector_dimensions(&self) -> Option<usize> {
        self.attribute("vector_dims")
            .and_then(|value| value.parse().ok())
    }

    /// The recorded vector similarity function, if any.
    pub fn vector_similarity(&self) -> Option<VectorSimilarityFunction> {
        let code = self.attribute("vector_similarity")?.parse().ok()?;
        VectorSimilarityFunction::from_code(code).ok()
    }

    /// The recorded vector element encoding, if any.
    ///
    /// Absent for a field indexed before the encoding was recorded, in which
    /// case [`Float32`](VectorEncoding::Float32) is the implied default.
    pub fn vector_encoding(&self) -> Option<VectorEncoding> {
        let code = self.attribute("vector_encoding")?.parse().ok()?;
        VectorEncoding::from_code(code).ok()
    }

    /// Whether this field carries dense vector values.
    pub fn has_vector(&self) -> bool {
        self.vector_dimensions().is_some_and(|dims| dims > 0)
    }

    /// The codec attributes attached to this field.
    pub fn attributes(&self) -> &BTreeMap<String, String> {
        &self.attributes
    }

    /// Looks up a codec attribute, or `None`.
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }

    /// Adds or replaces a codec attribute.
    pub fn put_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(key.into(), value.into());
    }

    /// Records that term vectors are stored for this field.
    pub fn set_store_term_vectors(&mut self) -> Result<()> {
        self.store_term_vector = true;
        self.check_consistency()
    }

    /// Records that payloads are stored for this field.
    pub fn set_store_payloads(&mut self) -> Result<()> {
        self.store_payloads = true;
        self.check_consistency()
    }

    /// Records that norms are omitted for this field.
    pub fn set_omits_norms(&mut self) -> Result<()> {
        self.omit_norms = true;
        self.check_consistency()
    }

    /// Sets the doc values encoding.
    pub fn set_doc_values_type(&mut self, doc_values_type: DocValuesType) -> Result<()> {
        if self.doc_values_type != DocValuesType::None
            && doc_values_type != DocValuesType::None
            && self.doc_values_type != doc_values_type
        {
            return Err(Error::illegal_argument(format!(
                "cannot change DocValues type from {} to {} for field \"{}\"",
                self.doc_values_type.id(),
                doc_values_type.id(),
                self.name
            )));
        }
        self.doc_values_type = doc_values_type;
        self.check_consistency()
    }

    /// Sets the doc-values update generation.
    pub fn set_doc_values_gen(&mut self, generation: i64) -> Result<()> {
        self.doc_values_gen = generation;
        self.check_consistency()
    }

    /// Validates that the combination of options is coherent.
    pub fn check_consistency(&self) -> Result<()> {
        if self.is_indexed() {
            if !self
                .index_options
                .subsumes(IndexOptions::DocsAndFreqsAndPositions)
                && self.store_payloads
            {
                return Err(Error::illegal_argument(format!(
                    "indexed field \"{}\" cannot have payloads without positions",
                    self.name
                )));
            }
        } else {
            if self.store_term_vector {
                return Err(Error::illegal_argument(format!(
                    "non-indexed field \"{}\" cannot store term vectors",
                    self.name
                )));
            }
            if self.store_payloads {
                return Err(Error::illegal_argument(format!(
                    "non-indexed field \"{}\" cannot store payloads",
                    self.name
                )));
            }
            if self.omit_norms {
                return Err(Error::illegal_argument(format!(
                    "non-indexed field \"{}\" cannot omit norms",
                    self.name
                )));
            }
        }
        if self.doc_values_gen != -1 && self.doc_values_type == DocValuesType::None {
            return Err(Error::illegal_argument(format!(
                "field \"{}\" cannot have a docvalues update generation without having docvalues",
                self.name
            )));
        }
        Ok(())
    }

    /// The number of point dimensions, or `0` when the field is not a points
    /// field.
    pub fn points_dimensions(&self) -> usize {
        self.attribute(POINTS_DIMS)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    /// The number of bytes per point dimension, or `0` when the field is not a
    /// points field.
    pub fn points_bytes_per_dimension(&self) -> usize {
        self.attribute(POINTS_BYTES)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    /// Whether this field indexes points.
    pub fn has_points(&self) -> bool {
        self.points_dimensions() > 0
    }

    /// Writes this field's metadata, framing excluded, in Lucene's
    /// `Lucene94FieldInfosFormat` layout.
    pub fn write(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_string(&self.name)?;
        out.write_vint(self.number)?;

        let mut bits = 0u8;
        if self.store_term_vector {
            bits |= BIT_STORE_TERM_VECTOR;
        }
        if self.omit_norms {
            bits |= BIT_OMIT_NORMS;
        }
        if self.store_payloads {
            bits |= BIT_STORE_PAYLOADS;
        }
        out.write_byte(bits)?;
        out.write_byte(self.index_options.id())?;
        out.write_byte(self.doc_values_type.id())?;
        out.write_byte(DOC_VALUE_SKIP_INDEX_NONE)?;
        out.write_long(self.doc_values_gen)?;
        out.write_map_of_strings(&self.codec_attributes())?;

        let points_dimensions = self.points_dimensions();
        out.write_vint(points_dimensions as i32)?;
        if points_dimensions != 0 {
            // Lucene's `pointIndexDimensionCount` equals the data dimension
            // count for every points field ruscene builds.
            out.write_vint(points_dimensions as i32)?;
            out.write_vint(self.points_bytes_per_dimension() as i32)?;
        }

        let vector_dimensions = self.vector_dimensions().unwrap_or(0);
        out.write_vint(vector_dimensions as i32)?;
        out.write_byte(self.vector_encoding_ord())?;
        out.write_byte(self.vector_similarity_ord())?;
        Ok(())
    }

    /// Reads metadata written by [`FieldInfo::write`].
    pub fn read(input: &mut dyn DataInput) -> Result<FieldInfo> {
        let name = input.read_string()?;
        let number = input.read_vint()?;
        if number < 0 {
            return Err(Error::corrupt(format!(
                "invalid field number for field {name}: {number}"
            )));
        }
        let bits = input.read_byte()?;
        let index_options = IndexOptions::from_id(input.read_byte()?)?;
        let doc_values_type = DocValuesType::from_id(input.read_byte()?)?;
        let doc_values_skip_index = input.read_byte()?;
        if doc_values_skip_index != DOC_VALUE_SKIP_INDEX_NONE {
            return Err(Error::corrupt(format!(
                "unsupported doc values skip index byte: {doc_values_skip_index}"
            )));
        }
        let doc_values_gen = input.read_long()?;
        let mut attributes = input.read_map_of_strings()?;
        // The per-field codec attributes only say which concrete format the
        // per-field wrappers chose; ruscene selects formats structurally, so
        // they are not retained.
        for key in PER_FIELD_CODEC_ATTRIBUTES {
            attributes.remove(key);
        }

        let points_dimensions = input.read_vint()?;
        if points_dimensions < 0 {
            return Err(Error::corrupt(format!(
                "invalid point dimension count: {points_dimensions}"
            )));
        }
        if points_dimensions != 0 {
            let _point_index_dimensions = input.read_vint()?;
            let point_bytes = input.read_vint()?;
            attributes.insert(POINTS_DIMS.to_string(), points_dimensions.to_string());
            attributes.insert(POINTS_BYTES.to_string(), point_bytes.to_string());
        }

        let vector_dimensions = input.read_vint()?;
        let vector_encoding = input.read_byte()?;
        let vector_similarity = input.read_byte()?;
        if vector_dimensions < 0 {
            return Err(Error::corrupt(format!(
                "invalid vector dimension count: {vector_dimensions}"
            )));
        }
        if vector_dimensions != 0 {
            let encoding = VectorEncoding::from_code(i32::from(vector_encoding))?;
            let similarity = similarity_from_ord(vector_similarity)?;
            attributes.insert(VECTOR_DIMS.to_string(), vector_dimensions.to_string());
            attributes.insert(VECTOR_ENCODING.to_string(), encoding.code().to_string());
            attributes.insert(VECTOR_SIMILARITY.to_string(), similarity.code().to_string());
        }

        let info = FieldInfo {
            name,
            number,
            store_term_vector: bits & BIT_STORE_TERM_VECTOR != 0,
            omit_norms: bits & BIT_OMIT_NORMS != 0,
            store_payloads: bits & BIT_STORE_PAYLOADS != 0,
            index_options,
            doc_values_type,
            doc_values_gen,
            attributes,
        };
        info.check_consistency()?;
        Ok(info)
    }

    /// The attribute map as Lucene writes it: the user attributes minus the
    /// points/vector keys, plus the per-field codec attributes the field's shape
    /// implies.
    fn codec_attributes(&self) -> BTreeMap<String, String> {
        let mut attributes = self.attributes.clone();
        attributes.remove(POINTS_DIMS);
        attributes.remove(POINTS_BYTES);
        attributes.remove(VECTOR_DIMS);
        attributes.remove(VECTOR_ENCODING);
        attributes.remove(VECTOR_SIMILARITY);

        if self.is_indexed() {
            attributes.insert(
                PER_FIELD_CODEC_ATTRIBUTES[0].to_string(),
                POSTINGS_FORMAT_NAME.to_string(),
            );
            attributes.insert(
                PER_FIELD_CODEC_ATTRIBUTES[1].to_string(),
                PER_FIELD_SUFFIX.to_string(),
            );
        }
        if self.doc_values_type != DocValuesType::None {
            attributes.insert(
                PER_FIELD_CODEC_ATTRIBUTES[2].to_string(),
                DOC_VALUES_FORMAT_NAME.to_string(),
            );
            attributes.insert(
                PER_FIELD_CODEC_ATTRIBUTES[3].to_string(),
                PER_FIELD_SUFFIX.to_string(),
            );
        }
        if self.has_vector() {
            attributes.insert(
                PER_FIELD_CODEC_ATTRIBUTES[4].to_string(),
                KNN_VECTORS_FORMAT_NAME.to_string(),
            );
            attributes.insert(
                PER_FIELD_CODEC_ATTRIBUTES[5].to_string(),
                PER_FIELD_SUFFIX.to_string(),
            );
        }
        attributes
    }

    /// The `VectorEncoding` ordinal Lucene records, defaulting to `FLOAT32` when
    /// the field has no vectors.
    fn vector_encoding_ord(&self) -> u8 {
        self.vector_encoding()
            .unwrap_or(VectorEncoding::Float32)
            .code() as u8
    }

    /// The `VectorSimilarityFunction` ordinal Lucene records, defaulting to
    /// `EUCLIDEAN` when the field has no vectors.
    fn vector_similarity_ord(&self) -> u8 {
        similarity_to_ord(
            self.vector_similarity()
                .unwrap_or(VectorSimilarityFunction::Euclidean),
        )
    }
}

/// Maps a similarity function to the ordinal Lucene's
/// `Lucene94FieldInfosFormat.distFuncToOrd` uses.
///
/// This ordering (`EUCLIDEAN`, `DOT_PRODUCT`, `COSINE`, `MAXIMUM_INNER_PRODUCT`)
/// differs from [`VectorSimilarityFunction::code`], which is why it is a separate
/// mapping.
fn similarity_to_ord(function: VectorSimilarityFunction) -> u8 {
    match function {
        VectorSimilarityFunction::Euclidean => 0,
        VectorSimilarityFunction::DotProduct => 1,
        VectorSimilarityFunction::Cosine => 2,
        VectorSimilarityFunction::MaximumInnerProduct => 3,
    }
}

/// Decodes an ordinal written by [`similarity_to_ord`].
fn similarity_from_ord(ord: u8) -> Result<VectorSimilarityFunction> {
    match ord {
        0 => Ok(VectorSimilarityFunction::Euclidean),
        1 => Ok(VectorSimilarityFunction::DotProduct),
        2 => Ok(VectorSimilarityFunction::Cosine),
        3 => Ok(VectorSimilarityFunction::MaximumInnerProduct),
        other => Err(Error::corrupt(format!(
            "invalid vector similarity ordinal: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    #[test]
    fn index_options_ids_roundtrip() {
        for id in 0..=4u8 {
            let options = IndexOptions::from_id(id).unwrap();
            assert_eq!(options.id(), id);
        }
        assert!(IndexOptions::from_id(5).is_err());
    }

    #[test]
    fn doc_values_type_ids_roundtrip() {
        for id in 0..=5u8 {
            let dv = DocValuesType::from_id(id).unwrap();
            assert_eq!(dv.id(), id);
        }
        assert!(DocValuesType::from_id(6).is_err());
    }

    #[test]
    fn subsumes_orders_by_detail() {
        assert!(IndexOptions::DocsAndFreqsAndPositions.subsumes(IndexOptions::DocsAndFreqs));
        assert!(!IndexOptions::Docs.subsumes(IndexOptions::DocsAndFreqs));
        assert!(
            IndexOptions::DocsAndFreqsAndPositions.subsumes(IndexOptions::DocsAndFreqsAndPositions)
        );
    }

    #[test]
    fn payloads_require_positions() {
        let mut info = FieldInfo::new("f", 0, IndexOptions::Docs);
        assert!(info.set_store_payloads().is_err());

        let mut info = FieldInfo::new("f", 0, IndexOptions::DocsAndFreqsAndPositions);
        info.set_store_payloads().unwrap();
        assert!(info.has_payloads());
    }

    #[test]
    fn non_indexed_fields_reject_indexing_options() {
        let mut info = FieldInfo::new("f", 0, IndexOptions::None);
        assert!(info.set_store_term_vectors().is_err());
        assert!(info.set_omits_norms().is_err());
        assert!(info.set_store_payloads().is_err());
    }

    #[test]
    fn doc_values_gen_requires_doc_values() {
        let mut info = FieldInfo::new("f", 0, IndexOptions::Docs);
        assert!(info.set_doc_values_gen(1).is_err());
        info.set_doc_values_type(DocValuesType::Numeric).unwrap();
        info.set_doc_values_gen(1).unwrap();
    }

    #[test]
    fn roundtrip_preserves_everything() {
        let mut info = FieldInfo::new("body", 3, IndexOptions::DocsAndFreqsAndPositionsAndOffsets);
        info.set_store_term_vectors().unwrap();
        info.set_store_payloads().unwrap();
        info.set_doc_values_type(DocValuesType::SortedSet).unwrap();
        info.set_doc_values_gen(2).unwrap();
        info.put_attribute("codec", "test");

        let mut out = ByteArrayDataOutput::new();
        info.write(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let read = FieldInfo::read(&mut input).unwrap();
        assert_eq!(read, info);
    }

    #[test]
    fn lucene_similarity_ordinals_differ_from_ruscene_codes() {
        // Lucene's `.fnm` orders DOT_PRODUCT before COSINE; ruscene's own code
        // orders COSINE before DOT_PRODUCT, so the mapping must not reuse it.
        assert_eq!(similarity_to_ord(VectorSimilarityFunction::Euclidean), 0);
        assert_eq!(similarity_to_ord(VectorSimilarityFunction::DotProduct), 1);
        assert_eq!(similarity_to_ord(VectorSimilarityFunction::Cosine), 2);
        assert_eq!(
            similarity_to_ord(VectorSimilarityFunction::MaximumInnerProduct),
            3
        );
        for function in [
            VectorSimilarityFunction::Euclidean,
            VectorSimilarityFunction::DotProduct,
            VectorSimilarityFunction::Cosine,
            VectorSimilarityFunction::MaximumInnerProduct,
        ] {
            assert_eq!(
                similarity_from_ord(similarity_to_ord(function)).unwrap(),
                function
            );
        }
        assert!(similarity_from_ord(4).is_err());
    }

    #[test]
    fn points_and_vectors_roundtrip_as_attributes() {
        let mut info = FieldInfo::new("shape", 0, IndexOptions::None);
        info.put_attribute(POINTS_DIMS, "2");
        info.put_attribute(POINTS_BYTES, "8");
        info.put_attribute(VECTOR_DIMS, "4");
        info.put_attribute(VECTOR_ENCODING, "1");
        info.put_attribute(VECTOR_SIMILARITY, "1");

        let mut out = ByteArrayDataOutput::new();
        info.write(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let read = FieldInfo::read(&mut input).unwrap();
        assert_eq!(read, info);
        assert_eq!(read.points_dimensions(), 2);
        assert_eq!(read.points_bytes_per_dimension(), 8);
        assert_eq!(read.vector_dimensions(), Some(4));
        assert_eq!(
            read.vector_similarity(),
            Some(VectorSimilarityFunction::Cosine)
        );
    }
}
