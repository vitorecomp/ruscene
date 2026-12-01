//! Flat vector values, a dense-vector analog of Lucene's `Lucene90VectorFormat`.
//!
//! A vector field stores one fixed-width `f32` vector per document so that
//! nearest-neighbour queries can be answered from an index instead of a field
//! linear scan. The pairing mirrors Lucene: a `.vem` **metadata** file lists
//! each field's shape and where its vectors live, and a `.vec` **data** file
//! holds the raw little-endian `f32` payloads.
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
use crate::index::VectorSimilarityFunction;
use crate::store::{ByteArrayDataInput, ByteArrayDataOutput, DataInput, DataOutput};

/// Codec name recorded in the `.vem` header.
pub const VECTOR_VALUES_CODEC: &str = "RusceneVectors";

/// Format version recorded in the `.vem` header.
pub const VECTOR_VALUES_VERSION: i32 = 1;

/// One field's dense vectors, ready to be written.
#[derive(Clone, Debug)]
pub struct FieldVectors {
    /// The field's number.
    pub field_number: i32,
    /// The number of dimensions each vector has.
    pub dims: usize,
    /// How the field's vectors are compared for similarity.
    pub similarity: VectorSimilarityFunction,
    /// Each vector paired with its document number, in ascending doc order.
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
/// The `.vec` payload holds, per field, `doc_count * dims` little-endian `f32`
/// values in ascending document order. The `.vem` payload records each field's
/// number, dimensions, similarity, document count, and the offset and length of
/// its slice of `.vec`.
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
        let offset = vec_data.len();
        for (vector, _doc) in &field.vectors {
            if vector.len() != field.dims {
                return Err(Error::corrupt(format!(
                    "vector in field {} has {} dimensions, expected {}",
                    field.field_number,
                    vector.len(),
                    field.dims
                )));
            }
            for value in vector {
                vec_data.extend_from_slice(&value.to_le_bytes());
            }
        }
        let byte_len = vec_data.len() - offset;

        vem.write_vint(field.field_number)?;
        vem.write_vint(field.dims as i32)?;
        vem.write_vint(similarity_to_code(field.similarity))?;
        vem.write_vlong(field.vectors.len() as i64)?;
        vem.write_vlong(offset as i64)?;
        vem.write_vlong(byte_len as i64)?;
    }
    Ok(VectorValuesFiles {
        vec: vec_data,
        vem: vem.into_bytes(),
    })
}

/// Reads the vector metadata and data built by [`write_all`].
pub struct VectorValuesReader {
    fields: BTreeMap<i32, FieldMeta>,
    vec: Vec<u8>,
}

/// One field's validated location within the `.vec` payload.
#[derive(Clone, Copy, Debug)]
struct FieldMeta {
    dims: usize,
    similarity: VectorSimilarityFunction,
    doc_count: usize,
    offset: usize,
}

impl VectorValuesReader {
    /// Opens a reader over a `.vem` metadata payload and `.vec` data payload.
    ///
    /// Errors when the metadata is truncated, when a field's dimensions are
    /// non-positive, when a similarity code is unknown, or when a field's
    /// recorded slice does not fit exactly within the `.vec` payload.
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
            let similarity_code = input.read_vint()?;
            let doc_count = input.read_vlong()?;
            let offset = input.read_vlong()?;
            let byte_len = input.read_vlong()?;

            if dims <= 0 {
                return Err(Error::corrupt(format!(
                    "invalid vector dims for field {field_number}: {dims}"
                )));
            }
            let similarity = code_to_similarity(similarity_code)?;
            if doc_count < 0 || offset < 0 || byte_len < 0 {
                return Err(Error::corrupt(format!(
                    "negative vector metadata for field {field_number}"
                )));
            }
            let dims = dims as usize;
            let doc_count = doc_count as usize;
            let offset = offset as usize;
            let byte_len = byte_len as usize;

            let expected = doc_count
                .checked_mul(dims)
                .and_then(|count| count.checked_mul(4))
                .ok_or_else(|| Error::corrupt("vector data length overflows"))?;
            if byte_len != expected {
                return Err(Error::corrupt(format!(
                    "vector data length mismatch for field {field_number}: \
                     {byte_len} bytes for {doc_count} docs x {dims} dims"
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

            fields.insert(
                field_number,
                FieldMeta {
                    dims,
                    similarity,
                    doc_count,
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

    /// The vector of `doc` (its 0-based ordinal) in `field_number`.
    ///
    /// Returns `None` when the field is absent or the doc is out of range.
    pub fn vector(&self, field_number: i32, doc: i32) -> Option<Vec<f32>> {
        let meta = self.fields.get(&field_number)?;
        if doc < 0 || doc as usize >= meta.doc_count {
            return None;
        }
        let start = meta.offset + doc as usize * meta.dims * 4;
        let end = start + meta.dims * 4;
        let bytes = self.vec.get(start..end)?;
        // `end - start == dims * 4`, so `as_chunks` leaves no remainder.
        Some(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|chunk| f32::from_le_bytes(*chunk))
                .collect(),
        )
    }
}

/// Maps a similarity function to the code stored on disk.
fn similarity_to_code(similarity: VectorSimilarityFunction) -> i32 {
    match similarity {
        VectorSimilarityFunction::Euclidean => 0,
        VectorSimilarityFunction::Cosine => 1,
        VectorSimilarityFunction::DotProduct => 2,
        VectorSimilarityFunction::MaximumInnerProduct => 3,
    }
}

/// Maps an on-disk similarity code back to a similarity function.
fn code_to_similarity(code: i32) -> Result<VectorSimilarityFunction> {
    match code {
        0 => Ok(VectorSimilarityFunction::Euclidean),
        1 => Ok(VectorSimilarityFunction::Cosine),
        2 => Ok(VectorSimilarityFunction::DotProduct),
        3 => Ok(VectorSimilarityFunction::MaximumInnerProduct),
        _ => Err(Error::corrupt(format!(
            "unknown vector similarity code: {code}"
        ))),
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
                similarity: VectorSimilarityFunction::Euclidean,
                vectors: vec![
                    (vec![f32::NAN, -0.0, 1.5], 0),
                    (vec![-2.0, f32::INFINITY, -1.5], 1),
                ],
            },
            FieldVectors {
                field_number: 5,
                dims: 2,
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
        vem.write_vint(1).unwrap();
        vem.write_vint(0).unwrap();
        vem.write_vint(2).unwrap();
        vem.write_vint(9).unwrap(); // not a known similarity code
        vem.write_vlong(1).unwrap();
        vem.write_vlong(0).unwrap();
        vem.write_vlong(8).unwrap();
        let vec = vec![0u8; 8];
        assert!(VectorValuesReader::open(&vem.into_bytes(), &vec).is_err());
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
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: Vec::new(),
        };
        assert!(write_all(&[zero_dims]).is_err());

        let wrong_length = FieldVectors {
            field_number: 0,
            dims: 2,
            similarity: VectorSimilarityFunction::Euclidean,
            vectors: vec![(vec![1.0], 0)],
        };
        assert!(write_all(&[wrong_length]).is_err());
    }
}
