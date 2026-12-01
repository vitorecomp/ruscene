//! A named, valued field, the Rust counterpart of Lucene's `Field`.
//!
//! Lucene splits fields into typed subclasses (`TextField`, `StringField`,
//! `StoredField`, ...), all of which are a `Field` plus a [`FieldType`]. This
//! port keeps a single [`Field`] and offers the same presets as constructors:
//! [`Field::text`], [`Field::string`] and [`Field::stored`].

use super::field_type::FieldType;
use crate::error::Error;
use crate::geo::xy_encoding_utils::encode as xy_encode;
use crate::geo::{encode_latitude, encode_longitude};
use crate::index::{DocValuesType, VectorEncoding, VectorSimilarityFunction};
use crate::util::float16::{f16_bits_to_f32, f32_to_f16_bits};

/// A single name/value pair belonging to a [`Document`](super::Document).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    name: String,
    value: String,
    field_type: FieldType,
    /// A term frequency to index the field's single term with instead of the
    /// counted one, Lucene's `TermFrequencyAttribute`.
    ///
    /// Only [`FeatureField`](super::feature_field) uses this: a feature's value
    /// is carried in the term frequency.
    term_frequency: Option<i32>,
}

impl Field {
    /// Creates a tokenized, indexed text field.
    ///
    /// Equivalent to [`Field::text`]; the value is split into terms and indexed
    /// with positions, but not stored for retrieval.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::text(name, value)
    }

    /// Creates a tokenized, indexed text field.
    pub fn text(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::text())
    }

    /// Creates a tokenized, indexed text field that also stores term vectors.
    pub fn text_with_vectors(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::text().set_store_term_vectors(true))
    }

    /// Creates a tokenized, indexed text field that also stores per-position
    /// payloads, Lucene's `TextField` with `setStorePayloads(true)`.
    ///
    /// Payloads come from a token filter such as
    /// [`DelimitedPayloadTokenFilter`](crate::analysis::token_filter::DelimitedPayloadTokenFilter)
    /// and are read back through
    /// [`IndexReader::postings_with_payloads`](crate::index::IndexReader::postings_with_payloads).
    pub fn text_with_payloads(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::text().set_store_payloads(true))
    }

    /// Creates an exact-value field indexed as a single term.
    pub fn string(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::string())
    }

    /// Creates a field that is only stored, never indexed.
    pub fn stored(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(name, value, FieldType::stored())
    }

    /// Creates a numeric doc values field.
    ///
    /// The value is not indexed or stored; it is available column-wise for
    /// sorting and aggregation via
    /// [`IndexReader::numeric_doc_value`](crate::index::IndexReader::numeric_doc_value).
    pub fn numeric(name: impl Into<String>, value: i64) -> Self {
        Field::with_type(
            name,
            value.to_string(),
            FieldType::new().set_doc_values_type(DocValuesType::Numeric),
        )
    }

    /// Creates a 32-bit integer points field.
    ///
    /// The value is indexed into a BKD tree so range queries can run off the
    /// points index (see
    /// [`IndexReader::points_intersect`](crate::index::IndexReader::points_intersect)).
    pub fn int_point(name: impl Into<String>, value: i32) -> Self {
        Field::with_type(name, value.to_string(), FieldType::int_point())
    }

    /// Creates a 64-bit integer points field.
    pub fn long_point(name: impl Into<String>, value: i64) -> Self {
        Field::with_type(name, value.to_string(), FieldType::long_point())
    }

    /// Creates a 32-bit floating-point points field.
    ///
    /// Lucene's `FloatPoint`: the value is indexed into a BKD tree through the
    /// order-preserving [`float_to_sortable_bytes`](crate::util::numeric::float_to_sortable_bytes)
    /// encoding, so [`FloatPointRangeQuery`](crate::search::FloatPointRangeQuery)
    /// can answer ranges off the points index.
    pub fn float_point(name: impl Into<String>, value: f32) -> Self {
        Field::with_type(name, value.to_string(), FieldType::float_point())
    }

    /// Creates a 64-bit floating-point points field.
    ///
    /// Lucene's `DoublePoint`; see [`Field::float_point`].
    pub fn double_point(name: impl Into<String>, value: f64) -> Self {
        Field::with_type(name, value.to_string(), FieldType::double_point())
    }

    /// Creates a sorted doc values field.
    pub fn sorted(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(
            name,
            value,
            FieldType::new().set_doc_values_type(DocValuesType::Sorted),
        )
    }

    /// Creates a binary doc values field.
    pub fn binary(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(
            name,
            value,
            FieldType::new().set_doc_values_type(DocValuesType::Binary),
        )
    }

    /// Creates a binary doc values field from packed bytes.
    ///
    /// The bytes travel as lowercase hex, which a
    /// [`String`] value cannot do directly; see
    /// [`FieldType::set_binary_doc_values`]. This is how
    /// [`range_doc_values`](super::range_doc_values) stores an encoded range.
    pub fn binary_doc_values(name: impl Into<String>, value: &[u8]) -> Self {
        Field::with_type(
            name,
            super::binary_point::to_hex(value),
            FieldType::new()
                .set_doc_values_type(DocValuesType::Binary)
                .set_binary_doc_values(true),
        )
    }

    /// Creates a sorted numeric doc values field.
    ///
    /// Add several fields with the same name to give a document multiple values.
    pub fn sorted_numeric(name: impl Into<String>, value: i64) -> Self {
        Field::with_type(
            name,
            value.to_string(),
            FieldType::new().set_doc_values_type(DocValuesType::SortedNumeric),
        )
    }

    /// Creates a sorted set doc values field.
    ///
    /// Add several fields with the same name to give a document multiple values.
    pub fn sorted_set(name: impl Into<String>, value: impl Into<String>) -> Self {
        Field::with_type(
            name,
            value,
            FieldType::new().set_doc_values_type(DocValuesType::SortedSet),
        )
    }

    /// Creates a dense vector field.
    ///
    /// `values` are encoded as lowercase hex of their little-endian IEEE-754
    /// `f32` bytes, so a `d`-dimensional vector becomes `d * 8` hex characters
    /// (see [`Field::encode_vector_f32`]). The field type records the number of
    /// dimensions and the similarity function used to compare vectors.
    ///
    /// # Panics
    ///
    /// Panics if `values` is empty.
    pub fn vector(
        name: impl Into<String>,
        values: &[f32],
        similarity: VectorSimilarityFunction,
    ) -> Self {
        assert!(
            !values.is_empty(),
            "vector must have at least one dimension"
        );
        Field::with_type(
            name,
            Field::encode_vector_f32(values),
            FieldType::new().set_vector_dimensions(values.len(), similarity),
        )
    }

    /// Encodes a slice of `f32` values as lowercase hex of their little-endian
    /// IEEE-754 bytes, Lucene's on-disk vector encoding.
    pub fn encode_vector_f32(values: &[f32]) -> String {
        let mut hex = String::with_capacity(values.len() * 8);
        for value in values {
            for byte in value.to_le_bytes() {
                hex.push_str(&format!("{byte:02x}"));
            }
        }
        hex
    }

    /// Decodes a hex string produced by [`Field::encode_vector_f32`] back into
    /// `dims` `f32` values.
    ///
    /// Returns an error when the string is not exactly `dims * 8` lowercase or
    /// uppercase hex characters long, has an odd length, or contains a
    /// non-hex character.
    pub fn decode_vector_f32(hex: &str, dims: usize) -> Result<Vec<f32>, String> {
        if !hex.len().is_multiple_of(2) {
            return Err(format!("hex string has odd length {}", hex.len()));
        }
        let expected = dims
            .checked_mul(8)
            .ok_or_else(|| format!("vector dimension count {dims} is too large"))?;
        if hex.len() != expected {
            return Err(format!(
                "expected {expected} hex characters for {dims} dimensions, found {}",
                hex.len()
            ));
        }
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("hex string contains non-hex characters".to_string());
        }
        let bytes = hex.as_bytes();
        let mut values = Vec::with_capacity(dims);
        for start in (0..bytes.len()).step_by(8) {
            let mut word = [0u8; 4];
            for (offset, slot) in word.iter_mut().enumerate() {
                let pair_start = start + offset * 2;
                *slot = u8::from_str_radix(&hex[pair_start..pair_start + 2], 16)
                    .map_err(|err| format!("invalid hex byte at {pair_start}: {err}"))?;
            }
            values.push(f32::from_le_bytes(word));
        }
        Ok(values)
    }

    /// Creates a dense vector field of signed 8-bit samples, Lucene's
    /// `KnnByteVectorField`.
    ///
    /// `values` are encoded as lowercase hex of their raw bytes, so a
    /// `d`-dimensional vector becomes `d * 2` hex characters (see
    /// [`Field::encode_vector_bytes`]). The field type records the number of
    /// dimensions, the `Byte` encoding and the similarity function.
    ///
    /// # Panics
    ///
    /// Panics if `values` is empty.
    pub fn byte_vector(
        name: impl Into<String>,
        values: &[i8],
        similarity: VectorSimilarityFunction,
    ) -> Self {
        assert!(
            !values.is_empty(),
            "vector must have at least one dimension"
        );
        Field::with_type(
            name,
            Field::encode_vector_bytes(values),
            FieldType::new().set_vector_attributes(values.len(), VectorEncoding::Byte, similarity),
        )
    }

    /// Encodes a slice of `i8` values as lowercase hex of their raw bytes, one
    /// byte per dimension.
    pub fn encode_vector_bytes(values: &[i8]) -> String {
        let mut hex = String::with_capacity(values.len() * 2);
        for value in values {
            hex.push_str(&format!("{:02x}", *value as u8));
        }
        hex
    }

    /// Decodes a hex string produced by [`Field::encode_vector_bytes`] back into
    /// `dims` `i8` values.
    ///
    /// Returns an error when the string is not exactly `dims * 2` hex characters
    /// long or contains a non-hex character.
    pub fn decode_vector_bytes(hex: &str, dims: usize) -> Result<Vec<i8>, String> {
        if !hex.len().is_multiple_of(2) {
            return Err(format!("hex string has odd length {}", hex.len()));
        }
        let expected = dims
            .checked_mul(2)
            .ok_or_else(|| format!("vector dimension count {dims} is too large"))?;
        if hex.len() != expected {
            return Err(format!(
                "expected {expected} hex characters for {dims} dimensions, found {}",
                hex.len()
            ));
        }
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("hex string contains non-hex characters".to_string());
        }
        let mut values = Vec::with_capacity(dims);
        for start in (0..hex.len()).step_by(2) {
            let byte = u8::from_str_radix(&hex[start..start + 2], 16)
                .map_err(|err| format!("invalid hex byte at {start}: {err}"))?;
            values.push(byte as i8);
        }
        Ok(values)
    }

    /// Creates a dense vector field of half-precision samples, Lucene's
    /// `KnnFloat16VectorField`.
    ///
    /// `values` are widened `f32`s; each is narrowed to an IEEE-754 half on
    /// write, so the stored precision is the half one. They are encoded as
    /// lowercase hex of the little-endian half bytes, a `d`-dimensional vector
    /// becoming `d * 4` hex characters (see [`Field::encode_vector_half`]). The
    /// field type records the number of dimensions, the `Float16` encoding and
    /// the similarity function.
    ///
    /// # Panics
    ///
    /// Panics if `values` is empty.
    pub fn float16_vector(
        name: impl Into<String>,
        values: &[f32],
        similarity: VectorSimilarityFunction,
    ) -> Self {
        assert!(
            !values.is_empty(),
            "vector must have at least one dimension"
        );
        Field::with_type(
            name,
            Field::encode_vector_half(values),
            FieldType::new().set_vector_attributes(
                values.len(),
                VectorEncoding::Float16,
                similarity,
            ),
        )
    }

    /// Encodes a slice of `f32` values as lowercase hex of their little-endian
    /// half-precision bytes, two bytes per dimension.
    pub fn encode_vector_half(values: &[f32]) -> String {
        let mut hex = String::with_capacity(values.len() * 4);
        for value in values {
            for byte in f32_to_f16_bits(*value).to_le_bytes() {
                hex.push_str(&format!("{byte:02x}"));
            }
        }
        hex
    }

    /// Decodes a hex string produced by [`Field::encode_vector_half`] back into
    /// `dims` `f32` values.
    ///
    /// Returns an error when the string is not exactly `dims * 4` hex characters
    /// long or contains a non-hex character.
    pub fn decode_vector_half(hex: &str, dims: usize) -> Result<Vec<f32>, String> {
        if !hex.len().is_multiple_of(2) {
            return Err(format!("hex string has odd length {}", hex.len()));
        }
        let expected = dims
            .checked_mul(4)
            .ok_or_else(|| format!("vector dimension count {dims} is too large"))?;
        if hex.len() != expected {
            return Err(format!(
                "expected {expected} hex characters for {dims} dimensions, found {}",
                hex.len()
            ));
        }
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("hex string contains non-hex characters".to_string());
        }
        let mut values = Vec::with_capacity(dims);
        for start in (0..hex.len()).step_by(4) {
            let mut half = [0u8; 2];
            for (offset, slot) in half.iter_mut().enumerate() {
                let pair_start = start + offset * 2;
                *slot = u8::from_str_radix(&hex[pair_start..pair_start + 2], 16)
                    .map_err(|err| format!("invalid hex byte at {pair_start}: {err}"))?;
            }
            values.push(f16_bits_to_f32(u16::from_le_bytes(half)));
        }
        Ok(values)
    }

    /// Creates an indexed latitude/longitude point, Lucene's `LatLonPoint`.
    ///
    /// The latitude and longitude are quantized to 32-bit integers and packed
    /// into a two-dimensional points field, so a box, distance, polygon or
    /// geometry query can answer off the points index. The precision lost is
    /// the same as Lucene's (~4.2e-8 degrees for the latitude, ~8.4e-8 for the
    /// longitude), because the quantization is the same.
    ///
    /// Returns an error when the latitude is outside `+/-90` or the longitude
    /// outside `+/-180`.
    pub fn lat_lon_point(
        name: impl Into<String>,
        latitude: f64,
        longitude: f64,
    ) -> Result<Self, Error> {
        let encoded_lat = encode_latitude(latitude)?;
        let encoded_lon = encode_longitude(longitude)?;
        Ok(Field::with_type(
            name,
            format!("{encoded_lat},{encoded_lon}"),
            FieldType::lat_lon_point(),
        ))
    }

    /// Creates an indexed cartesian point, Lucene's `XYPointField`.
    ///
    /// The x and y are quantized to 32-bit integers through
    /// [`xy_encoding_utils::encode`](crate::geo::xy_encoding_utils::encode) and
    /// packed into a two-dimensional points field.
    ///
    /// Returns an error when either coordinate is `NaN` or outside the
    /// encodable range.
    pub fn xy_point(name: impl Into<String>, x: f32, y: f32) -> Result<Self, Error> {
        let encoded_x = xy_encode(x)?;
        let encoded_y = xy_encode(y)?;
        Ok(Field::with_type(
            name,
            format!("{encoded_x},{encoded_y}"),
            FieldType::xy_point(),
        ))
    }

    /// Creates an indexed internet address field, Lucene's
    /// `InetAddressPoint`.
    ///
    /// The address is stored as its 16-byte RFC 4291 encoding, produced by
    /// [`inet_address_point::encode`](super::inet_address_point::encode) when
    /// the field is indexed.
    pub fn inet_address_point(name: impl Into<String>, value: std::net::IpAddr) -> Self {
        Field::with_type(name, value.to_string(), FieldType::inet_address_point())
    }

    /// Creates an indexed binary point, Lucene's `BinaryPoint`.
    ///
    /// Each dimension is a run of raw bytes, and every dimension of one point
    /// must be the same length. The bytes travel as lowercase hex in the field
    /// value and are decoded into the BKD tree when the field is indexed, so an
    /// exact, range or set query over [`crate::document::binary_point`] is
    /// answered off the points index.
    ///
    /// # Errors
    ///
    /// Returns an error when the point has no dimensions, a dimension is
    /// empty, or the dimensions disagree on their length.
    pub fn binary_point(name: impl Into<String>, point: &[&[u8]]) -> Result<Self, Error> {
        Ok(super::binary_point::point_indexable_fields(name, point)?.remove(0))
    }

    /// Creates a field with an explicit [`FieldType`].
    pub fn with_type(
        name: impl Into<String>,
        value: impl Into<String>,
        field_type: FieldType,
    ) -> Self {
        Field {
            name: name.into(),
            value: value.into(),
            field_type,
            term_frequency: None,
        }
    }

    /// Sets a term frequency to index the field's single term with, Lucene's
    /// `TermFrequencyAttribute`.
    ///
    /// The writer otherwise counts the field's tokens; a feature field packs
    /// its value into this frequency instead.
    pub fn with_term_frequency(mut self, term_frequency: i32) -> Self {
        self.term_frequency = Some(term_frequency);
        self
    }

    /// The term frequency to index the field's term with, if one was set.
    pub fn term_frequency(&self) -> Option<i32> {
        self.term_frequency
    }

    /// The field name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The field value.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// How the field is indexed and stored.
    pub fn field_type(&self) -> FieldType {
        self.field_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_name_and_value() {
        let field = Field::new("title", "Ruscene");
        assert_eq!(field.name(), "title");
        assert_eq!(field.value(), "Ruscene");
    }

    #[test]
    fn presets_carry_the_right_type() {
        assert!(Field::text("a", "x").field_type().is_tokenized());
        assert!(!Field::string("a", "x").field_type().is_tokenized());
        assert!(Field::stored("a", "x").field_type().is_stored());
    }

    #[test]
    fn vector_hex_is_lowercase_little_endian() {
        assert_eq!(Field::encode_vector_f32(&[1.0]), "0000803f");
    }

    #[test]
    fn byte_vector_hex_is_lowercase_of_the_raw_bytes() {
        assert_eq!(Field::encode_vector_bytes(&[1, -1, 127, -128]), "01ff7f80");
        let values = [1i8, -1, 127, -128, 0, 42, -42];
        let encoded = Field::encode_vector_bytes(&values);
        assert_eq!(encoded.len(), values.len() * 2);
        assert_eq!(
            Field::decode_vector_bytes(&encoded, values.len()).unwrap(),
            values
        );
        assert_eq!(
            Field::byte_vector("v", &[0, 1], VectorSimilarityFunction::Euclidean)
                .field_type()
                .vector_encoding(),
            VectorEncoding::Byte
        );
        assert!(Field::decode_vector_bytes("01ff", 3).is_err());
        assert!(Field::decode_vector_bytes("zz", 1).is_err());
    }

    #[test]
    fn half_vector_hex_is_lowercase_and_round_trips() {
        // 1.0 is 0x3c00 and -2.0 is 0xc000 in half precision, little-endian.
        assert_eq!(Field::encode_vector_half(&[1.0]), "003c");
        assert_eq!(Field::encode_vector_half(&[1.0, -2.0]), "003c00c0");
        let values = [1.0f32, -2.5, 0.125, 2048.0, -0.0];
        let encoded = Field::encode_vector_half(&values);
        assert_eq!(encoded.len(), values.len() * 4);
        let decoded = Field::decode_vector_half(&encoded, values.len()).unwrap();
        assert_eq!(decoded, values);
        assert_eq!(
            Field::float16_vector("v", &[0.0, 1.0], VectorSimilarityFunction::Euclidean)
                .field_type()
                .vector_encoding(),
            VectorEncoding::Float16
        );
        assert!(Field::decode_vector_half("003c", 2).is_err());
        assert!(Field::decode_vector_half("zzzz", 1).is_err());
    }

    #[test]
    fn vector_hex_round_trips_losslessly() {
        let values = [
            -1.5f32,
            f32::NAN,
            0.0,
            -0.0,
            f32::from_bits(1),
            f32::MAX,
            f32::MIN_POSITIVE,
        ];
        let encoded = Field::encode_vector_f32(&values);
        assert_eq!(encoded.len(), values.len() * 8);
        assert!(
            encoded
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        );

        let decoded = Field::decode_vector_f32(&encoded, values.len()).unwrap();
        assert_eq!(decoded.len(), values.len());
        for (original, round_tripped) in values.iter().zip(&decoded) {
            assert_eq!(original.to_bits(), round_tripped.to_bits());
        }
    }

    #[test]
    fn decode_rejects_wrong_length() {
        assert!(Field::decode_vector_f32("0000", 1).is_err());
    }

    #[test]
    fn decode_rejects_odd_length() {
        assert!(Field::decode_vector_f32("000", 1).is_err());
    }

    #[test]
    fn decode_rejects_non_hex() {
        assert!(Field::decode_vector_f32("0000803g", 1).is_err());
    }

    #[test]
    fn vector_constructor_sets_type() {
        let field = Field::vector(
            "embedding",
            &[1.0, 2.0, 3.0],
            VectorSimilarityFunction::Cosine,
        );
        assert!(field.field_type().has_vector());
        assert_eq!(field.field_type().vector_dimensions(), 3);
        assert_eq!(
            field.field_type().vector_similarity(),
            VectorSimilarityFunction::Cosine
        );
        assert_eq!(field.value(), Field::encode_vector_f32(&[1.0, 2.0, 3.0]));
    }
}
