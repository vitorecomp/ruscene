//! How a field is indexed and stored, Lucene's `org.apache.lucene.document.FieldType`.
//!
//! A [`FieldType`] is the set of flags that decide what happens to a field's
//! value: whether it is tokenized and indexed, stored verbatim, whether norms
//! are omitted, and so on. The typed field helpers
//! ([`Field::text`](super::Field::text), [`Field::string`](super::Field::string),
//! [`Field::stored`](super::Field::stored)) are thin presets over this type.

use crate::index::{DocValuesType, IndexOptions, VectorEncoding, VectorSimilarityFunction};

/// The indexing/storing options attached to a [`Field`](super::Field).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldType {
    indexed: bool,
    tokenized: bool,
    stored: bool,
    omit_norms: bool,
    store_term_vectors: bool,
    store_payloads: bool,
    index_options: IndexOptions,
    doc_values_type: DocValuesType,
    binary_doc_values: bool,
    point_num_dims: usize,
    point_bytes_per_dim: usize,
    point_float: bool,
    point_binary: bool,
    vector_dims: usize,
    vector_encoding: VectorEncoding,
    vector_similarity: VectorSimilarityFunction,
}

impl Default for FieldType {
    fn default() -> Self {
        FieldType::new()
    }
}

impl FieldType {
    /// Creates a type that is neither indexed nor stored.
    pub const fn new() -> Self {
        FieldType {
            indexed: false,
            tokenized: false,
            stored: false,
            omit_norms: false,
            store_term_vectors: false,
            store_payloads: false,
            index_options: IndexOptions::None,
            doc_values_type: DocValuesType::None,
            binary_doc_values: false,
            point_num_dims: 0,
            point_bytes_per_dim: 0,
            point_float: false,
            point_binary: false,
            vector_dims: 0,
            vector_encoding: VectorEncoding::Float32,
            vector_similarity: VectorSimilarityFunction::Euclidean,
        }
    }

    /// The default for a free-text field: tokenized, indexed with positions,
    /// and not stored.
    pub const fn text() -> Self {
        FieldType::new()
            .set_indexed(true)
            .set_tokenized(true)
            .set_index_options(IndexOptions::DocsAndFreqsAndPositions)
    }

    /// The default for an exact-value field: indexed as a single term, no norms.
    pub const fn string() -> Self {
        FieldType::new()
            .set_indexed(true)
            .set_omit_norms(true)
            .set_index_options(IndexOptions::Docs)
    }

    /// The default for a field that is only stored, never indexed.
    pub const fn stored() -> Self {
        FieldType::new().set_stored(true)
    }

    /// The default for a 32-bit integer points field.
    pub const fn int_point() -> Self {
        FieldType::new().set_point_dimensions(1, 4)
    }

    /// The default for a 64-bit integer points field.
    pub const fn long_point() -> Self {
        FieldType::new().set_point_dimensions(1, 8)
    }

    /// The default for a 32-bit floating-point points field.
    pub const fn float_point() -> Self {
        FieldType::new()
            .set_point_dimensions(1, 4)
            .set_point_float(true)
    }

    /// The default for a 64-bit floating-point points field.
    pub const fn double_point() -> Self {
        FieldType::new()
            .set_point_dimensions(1, 8)
            .set_point_float(true)
    }

    /// The default for an indexed latitude/longitude point, Lucene's
    /// `LatLonPoint`.
    ///
    /// The two dimensions are the quantized latitude and longitude, each four
    /// bytes (see [`crate::document::Field::lat_lon_point`]).
    pub const fn lat_lon_point() -> Self {
        FieldType::new().set_point_dimensions(2, 4)
    }

    /// The default for an indexed cartesian point, Lucene's `XYPointField`.
    ///
    /// The two dimensions are the quantized x and y, each four bytes (see
    /// [`crate::document::Field::xy_point`]).
    pub const fn xy_point() -> Self {
        FieldType::new().set_point_dimensions(2, 4)
    }

    /// The default for an indexed internet address, Lucene's
    /// `InetAddressPoint`.
    ///
    /// One 16-byte dimension holding the address's 128-bit encoding (see
    /// [`crate::document::Field::inet_address_point`]).
    pub const fn inet_address_point() -> Self {
        FieldType::new().set_point_dimensions(1, 16)
    }

    /// The default for an indexed tessellated shape triangle, Lucene's
    /// `ShapeField.Triangle`.
    /// Seven four-byte dimensions: the triangle's bounding box (min y, min x,
    /// max y, max x), one extra vertex, and a bit field describing how to
    /// reconstruct the triangle (see [`crate::document::shape_field`]).
    pub const fn shape() -> Self {
        FieldType::new().set_point_dimensions(7, 4)
    }

    /// The default for an indexed binary point, Lucene's `BinaryPoint`.
    ///
    /// Each of the `num_dims` dimensions is `bytes_per_dim` raw bytes (see
    /// [`crate::document::binary_point`]).
    pub const fn binary_point(num_dims: usize, bytes_per_dim: usize) -> Self {
        FieldType::new()
            .set_point_dimensions(num_dims, bytes_per_dim)
            .set_point_binary(true)
    }

    /// Whether the field is indexed as points.
    pub const fn has_points(&self) -> bool {
        self.point_num_dims > 0
    }

    /// The number of point dimensions (0 when the field has no points).
    pub const fn point_num_dims(&self) -> usize {
        self.point_num_dims
    }

    /// The bytes stored per point dimension.
    pub const fn point_bytes_per_dim(&self) -> usize {
        self.point_bytes_per_dim
    }

    /// Whether the field's point values are floating point.
    ///
    /// A 4-byte floating-point field packs `f32` values and an 8-byte one packs
    /// `f64` values, each through [`crate::util::numeric::float_to_sortable_bytes`]
    /// / [`crate::util::numeric::double_to_sortable_bytes`]. Integer point
    /// fields leave this `false`.
    pub const fn points_are_floats(&self) -> bool {
        self.point_float
    }

    /// Sets the point dimensions, Lucene's `setDimensions`.
    pub const fn set_point_dimensions(mut self, num_dims: usize, bytes_per_dim: usize) -> Self {
        self.point_num_dims = num_dims;
        self.point_bytes_per_dim = bytes_per_dim;
        self
    }

    /// Sets whether the point values are floating point.
    pub const fn set_point_float(mut self, point_float: bool) -> Self {
        self.point_float = point_float;
        self
    }

    /// Whether the field's point values are raw binary bytes rather than a
    /// number, Lucene's `BinaryPoint`.
    ///
    /// A binary points field packs each dimension as the bytes it was given;
    /// the field value carries them as lowercase hex, one comma-separated run
    /// per dimension. Numeric and address point fields leave this `false`.
    pub const fn points_are_binary(&self) -> bool {
        self.point_binary
    }

    /// Sets whether the point values are raw binary bytes.
    pub const fn set_point_binary(mut self, point_binary: bool) -> Self {
        self.point_binary = point_binary;
        self
    }

    /// Whether the field carries dense vector values.
    pub const fn has_vector(&self) -> bool {
        self.vector_dims > 0
    }

    /// The number of vector dimensions (0 when the field has no vector).
    pub const fn vector_dimensions(&self) -> usize {
        self.vector_dims
    }

    /// How the field's vectors are compared.
    pub const fn vector_similarity(&self) -> VectorSimilarityFunction {
        self.vector_similarity
    }

    /// The element type the field's vectors are stored as. Meaningful only when
    /// [`has_vector`](Self::has_vector) holds.
    pub const fn vector_encoding(&self) -> VectorEncoding {
        self.vector_encoding
    }

    /// Sets the vector dimensions and similarity with the default `Float32`
    /// encoding.
    pub const fn set_vector_dimensions(
        mut self,
        dims: usize,
        similarity: VectorSimilarityFunction,
    ) -> Self {
        self.vector_dims = dims;
        self.vector_similarity = similarity;
        self
    }

    /// Sets the vector dimensions, element encoding and similarity, Lucene's
    /// `setVectorAttributes(dimension, encoding, similarityFunction)`.
    pub const fn set_vector_attributes(
        mut self,
        dims: usize,
        encoding: VectorEncoding,
        similarity: VectorSimilarityFunction,
    ) -> Self {
        self.vector_dims = dims;
        self.vector_encoding = encoding;
        self.vector_similarity = similarity;
        self
    }

    /// Whether the field is indexed.
    pub const fn is_indexed(&self) -> bool {
        self.indexed
    }

    /// Whether the field's value is split into tokens before indexing.
    pub const fn is_tokenized(&self) -> bool {
        self.tokenized
    }

    /// Whether the field's value is stored for retrieval.
    pub const fn is_stored(&self) -> bool {
        self.stored
    }

    /// Whether norms are explicitly omitted.
    pub const fn omits_norms(&self) -> bool {
        self.omit_norms
    }

    /// Whether term vectors are stored.
    pub const fn stores_term_vectors(&self) -> bool {
        self.store_term_vectors
    }

    /// Whether per-position payloads are stored, Lucene's `storePayloads`.
    pub const fn stores_payloads(&self) -> bool {
        self.store_payloads
    }

    /// How much term-level information is indexed.
    pub const fn index_options(&self) -> IndexOptions {
        self.index_options
    }

    /// How doc values are encoded.
    pub const fn doc_values_type(&self) -> DocValuesType {
        self.doc_values_type
    }

    /// Sets whether the field is indexed.
    pub const fn set_indexed(mut self, indexed: bool) -> Self {
        self.indexed = indexed;
        self
    }

    /// Sets whether the field's value is tokenized.
    pub const fn set_tokenized(mut self, tokenized: bool) -> Self {
        self.tokenized = tokenized;
        self
    }

    /// Sets whether the field's value is stored.
    pub const fn set_stored(mut self, stored: bool) -> Self {
        self.stored = stored;
        self
    }

    /// Sets whether norms are omitted.
    pub const fn set_omit_norms(mut self, omit_norms: bool) -> Self {
        self.omit_norms = omit_norms;
        self
    }

    /// Sets whether term vectors are stored.
    pub const fn set_store_term_vectors(mut self, store_term_vectors: bool) -> Self {
        self.store_term_vectors = store_term_vectors;
        self
    }

    /// Sets whether per-position payloads are stored, Lucene's `setStorePayloads`.
    ///
    /// Payloads require positions, so the field must use at least
    /// [`IndexOptions::DocsAndFreqsAndPositions`].
    pub const fn set_store_payloads(mut self, store_payloads: bool) -> Self {
        self.store_payloads = store_payloads;
        self
    }

    /// Sets the indexing level of detail.
    pub const fn set_index_options(mut self, index_options: IndexOptions) -> Self {
        self.index_options = index_options;
        self
    }

    /// Sets the doc values encoding.
    pub const fn set_doc_values_type(mut self, doc_values_type: DocValuesType) -> Self {
        self.doc_values_type = doc_values_type;
        self
    }

    /// Whether a binary doc value travels as the hex of its bytes.
    ///
    /// A [`Field`](super::Field) carries its value as a [`String`], so packed
    /// bytes that need not be valid UTF-8 (a range's encoded bounds, say) are
    /// written as lowercase hex and decoded when the column is built.
    pub const fn binary_doc_values(&self) -> bool {
        self.binary_doc_values
    }

    /// Sets whether a binary doc value travels as the hex of its bytes.
    pub const fn set_binary_doc_values(mut self, binary_doc_values: bool) -> Self {
        self.binary_doc_values = binary_doc_values;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_expected_flags() {
        let text = FieldType::text();
        assert!(text.is_indexed() && text.is_tokenized() && !text.is_stored());
        assert_eq!(text.index_options(), IndexOptions::DocsAndFreqsAndPositions);

        let string = FieldType::string();
        assert!(string.is_indexed() && !string.is_tokenized() && string.omits_norms());

        let stored = FieldType::stored();
        assert!(!stored.is_indexed() && stored.is_stored());
    }

    #[test]
    fn builder_is_chainable() {
        let ty = FieldType::new()
            .set_indexed(true)
            .set_tokenized(true)
            .set_stored(true)
            .set_index_options(IndexOptions::DocsAndFreqs);
        assert!(ty.is_indexed() && ty.is_tokenized() && ty.is_stored());
    }
}
