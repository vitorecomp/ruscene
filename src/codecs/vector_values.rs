//! Flat vector values, a dense-vector analog of Lucene's `Lucene90VectorFormat`.
//!
//! A vector field stores one fixed-width vector per document so that
//! nearest-neighbour queries can be answered from an index instead of a field
//! linear scan. The pairing mirrors Lucene: a `.vem` **metadata** file lists
//! each field's shape and where its vectors live, and a `.vec` **data** file
//! holds the raw payloads.
//!
//! A field's samples are little-endian `f32` values (`Float32`, four bytes
//! each), little-endian half-precision values (`Float16`, two bytes each), or
//! signed 8-bit integers (`Byte`, one byte each); the [`VectorEncoding`]
//! recorded in the metadata says which. Byte and half samples are exposed
//! internally as `f32`, so every encoding flows through the same `f32`-valued
//! API.
//!
//! The layout is this port's own-native serialization, not Lucene's byte
//! compatible framing. Vectors are addressed by their 0-based ordinal within a
//! field; the document numbers recorded when writing determine that order.
//!
//! Like the points codec's [`write_all`](super::points::write_all), the
//! functions here produce and consume bare payloads: the codec header and
//! footer framing is applied by the segment layer.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::index::{VectorEncoding, VectorSimilarityFunction};
use crate::store::{ByteArrayDataInput, ByteArrayDataOutput, DataInput, DataOutput};
use crate::util::float16::{f16_bits_to_f32, f32_to_f16_bits};

/// Codec name recorded in the `.vem` header.
pub const VECTOR_VALUES_CODEC: &str = "RusceneVectors";

/// Format version recorded in the `.vem` header.
pub const VECTOR_VALUES_VERSION: i32 = 2;

/// One field's dense vectors, ready to be written.
#[derive(Clone, Debug)]
pub struct FieldVectors {
    /// The field's number.
    pub field_number: i32,
    /// The number of dimensions each vector has.
    pub dims: usize,
    /// The element type the samples are stored as.
    pub encoding: VectorEncoding,
    /// How the field's vectors are compared for similarity.
    pub similarity: VectorSimilarityFunction,
    /// Each vector paired with its document number, in ascending doc order. A
    /// byte field's samples are the exact integer value each `i8` represents.
    pub vectors: Vec<(Vec<f32>, i32)>,
}

/// The two payloads a vector values write produces.
#[derive(Clone, Debug)]
pub struct VectorValuesFiles {
    /// The `.vec` data payload (framing excluded).
    pub vec: Vec<u8>,
    /// The `.vem` metadata payload (framing excluded).
    pub vem: Vec<u8>,
}

/// Encodes `fields` into a vector metadata and data payload.
///
/// The `.vec` payload holds, per field, `count * dims` samples in ascending
/// document order, four little-endian bytes each for `Float32` fields and one
/// byte each for `Byte` fields. The `.vem` payload records each field's number,
/// dimensions, encoding, similarity, vector count, the offset and length of its
/// slice of `.vec`, and the ascending document ids that own those vectors.
pub fn write_all(fields: &[FieldVectors]) -> Result<VectorValuesFiles> {
    let mut vec_data = Vec::new();
    let mut vem = ByteArrayDataOutput::new();
    vem.write_vint(fields.len() as i32)?;
    for field in fields {
        if field.dims == 0 {
            return Err(Error::corrupt(format!(
                "vector field {} has zero dimensions",
                field.field_number
            )));
        }
        // Write vectors in ascending document order so the reader can map a
        // document id back to its slot in the `.vec` payload.
        let mut ordered: Vec<(i32, &[f32])> = field
            .vectors
            .iter()
            .map(|(vector, doc)| (*doc, vector.as_slice()))
            .collect();
        ordered.sort_by_key(|(doc, _)| *doc);
        for (doc, _) in &ordered {
            if *doc < 0 {
                return Err(Error::corrupt(format!(
                    "negative document id {doc} in vector field {}",
                    field.field_number
                )));
            }
        }

        let offset = vec_data.len();
        for (_, vector) in &ordered {
            if vector.len() != field.dims {
                return Err(Error::corrupt(format!(
                    "vector in field {} has {} dimensions, expected {}",
                    field.field_number,
                    vector.len(),
                    field.dims
                )));
            }
            write_vector(&mut vec_data, field, vector)?;
        }
        let byte_len = vec_data.len() - offset;

        vem.write_vint(field.field_number)?;
        vem.write_vint(field.dims as i32)?;
        vem.write_vint(field.encoding.code())?;
        vem.write_vint(field.similarity.code())?;
        vem.write_vlong(ordered.len() as i64)?;
        vem.write_vlong(offset as i64)?;
        vem.write_vlong(byte_len as i64)?;
        for (doc, _) in &ordered {
            vem.write_vlong(*doc as i64)?;
        }
    }
    Ok(VectorValuesFiles {
        vec: vec_data,
        vem: vem.into_bytes(),
    })
}

/// Appends one vector's samples to the `.vec` payload under `field.encoding`.
fn write_vector(data: &mut Vec<u8>, field: &FieldVectors, vector: &[f32]) -> Result<()> {
    match field.encoding {
        VectorEncoding::Float32 => {
            for value in vector {
                data.extend_from_slice(&value.to_le_bytes());
            }
        }
        VectorEncoding::Float16 => {
            for value in vector {
                data.extend_from_slice(&f32_to_f16_bits(*value).to_le_bytes());
            }
        }
        VectorEncoding::Byte => {
            for value in vector {
                // Fail closed rather than let an out-of-range `f32` saturate
                // silently in the cast below.
                if value.trunc() != *value || !(-128.0..=127.0).contains(value) {
                    return Err(Error::corrupt(format!(
                        "byte vector sample {value} in field {} is not an integer in -128..=127",
                        field.field_number
                    )));
                }
                data.push(*value as i8 as u8);
            }
        }
    }
    Ok(())
}

/// Reads the vector metadata and data built by [`write_all`].
pub struct VectorValuesReader {
    fields: BTreeMap<i32, FieldMeta>,
    vec: Vec<u8>,
}

/// One field's validated location within the `.vec` payload.
#[derive(Clone, Debug)]
struct FieldMeta {
    dims: usize,
    encoding: VectorEncoding,
    similarity: VectorSimilarityFunction,
    /// The document ids that have a vector, in ascending order.
    docs: Vec<i32>,
    offset: usize,
}

impl VectorValuesReader {
    /// Opens a reader over a `.vem` metadata payload and `.vec` data payload.
    ///
    /// Errors when the metadata is truncated, when a field's dimensions are
    /// non-positive, when an encoding or similarity code is unknown, or when a
    /// field's recorded slice does not fit exactly within the `.vec` payload.
    pub fn open(vem: &[u8], vec: &[u8]) -> Result<VectorValuesReader> {
        let mut input = ByteArrayDataInput::new(vem.to_vec());
        let field_count = input.read_vint()?;
        if field_count < 0 {
            return Err(Error::corrupt(format!(
                "negative vector field count: {field_count}"
            )));
        }
        let mut fields = BTreeMap::new();
        for _ in 0..field_count {
            let field_number = input.read_vint()?;
            let dims = input.read_vint()?;
            let encoding_code = input.read_vint()?;
            let similarity_code = input.read_vint()?;
            let vector_count = input.read_vlong()?;
            let offset = input.read_vlong()?;
            let byte_len = input.read_vlong()?;

            if dims <= 0 {
                return Err(Error::corrupt(format!(
                    "invalid vector dims for field {field_number}: {dims}"
                )));
            }
            let encoding = VectorEncoding::from_code(encoding_code)?;
            let similarity = VectorSimilarityFunction::from_code(similarity_code)?;
            if vector_count < 0 || offset < 0 || byte_len < 0 {
                return Err(Error::corrupt(format!(
                    "negative vector metadata for field {field_number}"
                )));
            }
            let dims = dims as usize;
            let vector_count = vector_count as usize;
            let offset = offset as usize;
            let byte_len = byte_len as usize;

            let expected = vector_count
                .checked_mul(dims)
                .and_then(|count| count.checked_mul(encoding.byte_size()))
                .ok_or_else(|| Error::corrupt("vector data length overflows"))?;
            if byte_len != expected {
                return Err(Error::corrupt(format!(
                    "vector data length mismatch for field {field_number}: \
                     {byte_len} bytes for {vector_count} docs x {dims} dims"
                )));
            }
            let end = offset
                .checked_add(byte_len)
                .ok_or_else(|| Error::corrupt("vector data offset overflows"))?;
            if end > vec.len() {
                return Err(Error::corrupt(format!(
                    "vector data for field {field_number} extends past the .vec payload"
                )));
            }

            let mut docs = Vec::with_capacity(vector_count);
            for _ in 0..vector_count {
                let doc = input.read_vlong()?;
                if doc < 0 {
                    return Err(Error::corrupt(format!(
                        "negative document id {doc} in vector field {field_number}"
                    )));
                }
                docs.push(doc as i32);
            }

            fields.insert(
                field_number,
                FieldMeta {
                    dims,
                    encoding,
                    similarity,
                    docs,
                    offset,
                },
            );
        }
        Ok(VectorValuesReader {
            fields,
            vec: vec.to_vec(),
        })
    }

    /// The field numbers that have vectors, in ascending order.
    pub fn field_numbers(&self) -> Vec<i32> {
        self.fields.keys().copied().collect()
    }

    /// The number of dimensions of `field_number`, if the field exists.
    pub fn dims(&self, field_number: i32) -> Option<usize> {
        self.fields.get(&field_number).map(|meta| meta.dims)
    }

    /// The similarity function of `field_number`, if the field exists.
    pub fn similarity(&self, field_number: i32) -> Option<VectorSimilarityFunction> {
        self.fields.get(&field_number).map(|meta| meta.similarity)
    }

    /// The element encoding of `field_number`, if the field exists.
    pub fn encoding(&self, field_number: i32) -> Option<VectorEncoding> {
        self.fields.get(&field_number).map(|meta| meta.encoding)
    }

    /// The vector of document `doc` in `field_number`.
    ///
    /// Returns `None` when the field is absent or `doc` has no vector. A byte
    /// field's samples are returned as the exact integer value each `i8`
    /// represents and a half field's as their widened `f32`; use
    /// [`encoding`](Self::encoding) to tell them apart.
    pub fn vector(&self, field_number: i32, doc: i32) -> Option<Vec<f32>> {
        let meta = self.fields.get(&field_number)?;
        let ordinal = meta.docs.binary_search(&doc).ok()?;
        let width = meta.encoding.byte_size();
        let start = meta.offset + ordinal * meta.dims * width;
        let end = start + meta.dims * width;
        let bytes = self.vec.get(start..end)?;
        Some(match meta.encoding {
            // `end - start == dims * 4`, so `as_chunks` leaves no remainder.
            VectorEncoding::Float32 => bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|chunk| f32::from_le_bytes(*chunk))
                .collect(),
            VectorEncoding::Byte => bytes.iter().map(|byte| *byte as i8 as f32).collect(),
            // `end - start == dims * 2`, so `as_chunks` leaves no remainder.
            VectorEncoding::Float16 => bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|chunk| f16_bits_to_f32(u16::from_le_bytes(*chunk)))
                .collect(),
        })
    }

    /// The document ids that have a vector in `field_number`, ascending.
    pub fn doc_ids(&self, field_number: i32) -> Option<&[i32]> {
        self.fields
            .get(&field_number)
            .map(|meta| meta.docs.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<FieldVectors> {
        vec![
            FieldVectors {
                field_number: 0,
                dims: 3,
                encoding: VectorEncoding::Float32,
                similarity: VectorSimilarityFunction::Euclidean,
                vectors: vec![
                    (vec![f32::NAN, -0.0, 1.5], 0),
                    (vec![-2.0, f32::INFINITY, -1.5], 1),
                ],
            },
            FieldVectors {
                field_number: 5,
                dims: 2,
                encoding: VectorEncoding::Float32,
                similarity: VectorSimilarityFunction::Cosine,
                vectors: vec![(vec![0.0, -0.0], 0)],
            },
        ]
    }

    fn same_bits(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    #[test]
    fn round_trips_dims_similarity_and_vectors_exactly() {
        let fields = sample();
        let files = write_all(&fields).unwrap();
        let reader = VectorValuesReader::open(&files.vem, &files.vec).unwrap();

        assert_eq!(reader.field_numbers(), vec![0, 5]);
        assert_eq!(reader.dims(0), Some(3));
        assert_eq!(reader.dims(5), Some(2));
        assert_eq!(reader.dims(99), None);
        assert_eq!(
            reader.similarity(0),
            Some(VectorSimilarityFunction::Euclidean)
        );
        assert_eq!(reader.similarity(5), Some(VectorSimilarityFunction::Cosine));
        assert_eq!(reader.similarity(99), None);

        for field in &fields {
            for (vector, doc) in &field.vectors {
                let got = reader.vector(field.field_number, *doc).unwrap();
                assert!(
                    same_bits(&got, vector),
                    "field {} doc {doc} mismatch",
                    field.field_number
                );
            }
        }

        assert_eq!(reader.vector(99, 0), None);
        assert_eq!(reader.vector(0, 2), None);
        assert_eq!(reader.vector(0, -1), None);
    }

    #[test]
    fn vec_payload_is_little_endian_f32() {
        let files = write_all(&[FieldVectors {
            field_number: 7,
            dims: 2,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::DotProduct,
            vectors: vec![(vec![1.0, -2.5], 0)],
        }])
        .unwrap();
        let mut expected = Vec::new();
        expected.extend_from_slice(&1.0f32.to_le_bytes());
        expected.extend_from_slice(&(-2.5f32).to_le_bytes());
        assert_eq!(files.vec, expected);
        assert_eq!(files.vec.len(), 8);
    }

    #[test]
    fn empty_fields_produce_an_empty_reader() {
        let files = write_all(&[]).unwrap();
        assert!(files.vec.is_empty());
        let reader = VectorValuesReader::open(&files.vem, &files.vec).unwrap();
        assert!(reader.field_numbers().is_empty());
        assert_eq!(reader.vector(0, 0), None);
    }

    #[test]
    fn unknown_similarity_code_is_rejected() {
        let mut vem = ByteArrayDataOutput::new();
        vem.write_vint(1).unwrap(); // field count
        vem.write_vint(0).unwrap(); // field number
        vem.write_vint(2).unwrap(); // dims
        vem.write_vint(VectorEncoding::Float32.code()).unwrap();
        vem.write_vint(9).unwrap(); // not a known similarity code
        vem.write_vlong(1).unwrap(); // vector count
        vem.write_vlong(0).unwrap(); // offset
        vem.write_vlong(8).unwrap(); // byte length
        vem.write_vlong(0).unwrap(); // doc id
        let vec = vec![0u8; 8];
        assert!(VectorValuesReader::open(&vem.into_bytes(), &vec).is_err());
    }

    #[test]
    fn unknown_encoding_code_is_rejected() {
        let mut vem = ByteArrayDataOutput::new();
        vem.write_vint(1).unwrap(); // field count
        vem.write_vint(0).unwrap(); // field number
        vem.write_vint(2).unwrap(); // dims
        vem.write_vint(5).unwrap(); // not a known encoding code
        vem.write_vint(0).unwrap(); // similarity code
        vem.write_vlong(1).unwrap(); // vector count
        vem.write_vlong(0).unwrap(); // offset
        vem.write_vlong(8).unwrap(); // byte length
        vem.write_vlong(0).unwrap(); // doc id
        let vec = vec![0u8; 8];
        assert!(VectorValuesReader::open(&vem.into_bytes(), &vec).is_err());
    }

    #[test]
    fn sparse_documents_round_trip_by_document_id() {
        let files = write_all(&[FieldVectors {
            field_number: 0,
            dims: 2,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            // Doc 1 has no vector; the reader must still map docs 0 and 2.
            vectors: vec![(vec![1.0, 2.0], 0), (vec![3.0, 4.0], 2)],
        }])
        .unwrap();
        let reader = VectorValuesReader::open(&files.vem, &files.vec).unwrap();
        assert_eq!(reader.doc_ids(0), Some([0, 2].as_slice()));
        assert_eq!(reader.vector(0, 0), Some(vec![1.0, 2.0]));
        assert_eq!(reader.vector(0, 1), None);
        assert_eq!(reader.vector(0, 2), Some(vec![3.0, 4.0]));
        assert_eq!(reader.vector(0, 3), None);
    }

    #[test]
    fn truncated_payloads_are_rejected() {
        let files = write_all(&sample()).unwrap();

        // A `.vec` payload one byte short of the last field's slice.
        let short_vec = &files.vec[..files.vec.len() - 1];
        assert!(VectorValuesReader::open(&files.vem, short_vec).is_err());

        // An empty `.vec` payload with metadata claiming data.
        assert!(VectorValuesReader::open(&files.vem, &[]).is_err());

        // A `.vem` payload cut short mid-field.
        let short_vem = &files.vem[..files.vem.len() - 1];
        assert!(VectorValuesReader::open(short_vem, &files.vec).is_err());
    }

    #[test]
    fn invalid_field_shapes_are_rejected_on_write() {
        let zero_dims = FieldVectors {
            field_number: 0,
            dims: 0,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: Vec::new(),
        };
        assert!(write_all(&[zero_dims]).is_err());

        let wrong_length = FieldVectors {
            field_number: 0,
            dims: 2,
            encoding: VectorEncoding::Float32,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: vec![(vec![1.0], 0)],
        };
        assert!(write_all(&[wrong_length]).is_err());
    }

    #[test]
    fn byte_fields_round_trip_one_byte_per_dimension() {
        let files = write_all(&[FieldVectors {
            field_number: 2,
            dims: 3,
            encoding: VectorEncoding::Byte,
            similarity: VectorSimilarityFunction::DotProduct,
            vectors: vec![(vec![-128.0, 0.0, 127.0], 4), (vec![1.0, -2.0, 3.0], 9)],
        }])
        .unwrap();

        // 2 vectors x 3 dimensions x 1 byte each.
        assert_eq!(
            files.vec,
            vec![0x80, 0x00, 0x7f, 0x01, 0xfe, 0x03],
            "one byte per sample, two's complement"
        );

        let reader = VectorValuesReader::open(&files.vem, &files.vec).unwrap();
        assert_eq!(reader.encoding(2), Some(VectorEncoding::Byte));
        assert_eq!(
            reader.similarity(2),
            Some(VectorSimilarityFunction::DotProduct)
        );
        assert_eq!(reader.dims(2), Some(3));
        assert_eq!(reader.vector(2, 4), Some(vec![-128.0, 0.0, 127.0]));
        assert_eq!(reader.vector(2, 9), Some(vec![1.0, -2.0, 3.0]));
        assert_eq!(reader.vector(2, 5), None);
    }

    #[test]
    fn a_byte_field_rejects_a_non_integer_sample() {
        let field = FieldVectors {
            field_number: 0,
            dims: 2,
            encoding: VectorEncoding::Byte,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: vec![(vec![1.5, 0.0], 0)],
        };
        assert!(write_all(&[field]).is_err());

        let too_large = FieldVectors {
            field_number: 0,
            dims: 1,
            encoding: VectorEncoding::Byte,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: vec![(vec![200.0], 0)],
        };
        assert!(write_all(&[too_large]).is_err());
    }
}
