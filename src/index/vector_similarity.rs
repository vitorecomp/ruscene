//! Vector similarity functions for dense vector fields.
//!
//! Mirrors Lucene's `org.apache.lucene.index.VectorSimilarityFunction`. The
//! variants are the Rust counterparts of Lucene's `EUCLIDEAN`, `COSINE`,
//! `DOT_PRODUCT` and `MAXIMUM_INNER_PRODUCT`.
//!
//! Every function returns a score in which a **higher** value means the two
//! vectors are **more** similar (Lucene semantics), so callers can rank
//! candidates by descending score regardless of the function chosen.

use crate::error::{Error, Result};

use super::vector_encoding::VectorEncoding;

/// How the similarity between two dense vectors is measured.
///
/// The variants mirror Lucene's `VectorSimilarityFunction` constants; see the
/// [module documentation](self) for the name mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorSimilarityFunction {
    /// Inverse of the squared Euclidean distance: `1.0 / (1.0 + Σ (aᵢ - bᵢ)²)`.
    ///
    /// Identical vectors score `1.0`; the score decreases toward `0.0` as the
    /// vectors move apart.
    Euclidean,
    /// Cosine of the angle between the vectors: `a·b / (‖a‖ · ‖b‖)`.
    ///
    /// Ranges from `-1.0` (opposite) through `0.0` (orthogonal) to `1.0`
    /// (identical direction). Returns `0.0` if either vector has zero norm.
    Cosine,
    /// Raw inner product `Σ aᵢ · bᵢ`. Not normalized and may be negative.
    DotProduct,
    /// Inner product clamped at zero: `max(Σ aᵢ · bᵢ, 0.0)`.
    MaximumInnerProduct,
}

impl VectorSimilarityFunction {
    /// Scores how similar `a` and `b` are, where a higher value means more
    /// similar.
    ///
    /// # Panics
    ///
    /// Panics if `a` and `b` have different lengths.
    pub fn compare(&self, a: &[f32], b: &[f32]) -> f32 {
        assert_eq!(
            a.len(),
            b.len(),
            "vectors must have the same number of dimensions"
        );
        match self {
            VectorSimilarityFunction::Euclidean => {
                let sum_sq: f32 = a
                    .iter()
                    .zip(b)
                    .map(|(x, y)| {
                        let diff = x - y;
                        diff * diff
                    })
                    .sum();
                1.0 / (1.0 + sum_sq)
            }
            VectorSimilarityFunction::Cosine => {
                let mut dot = 0.0f32;
                let mut norm_a = 0.0f32;
                let mut norm_b = 0.0f32;
                for (x, y) in a.iter().zip(b) {
                    dot += x * y;
                    norm_a += x * x;
                    norm_b += y * y;
                }
                let denom = norm_a.sqrt() * norm_b.sqrt();
                if denom == 0.0 { 0.0 } else { dot / denom }
            }
            VectorSimilarityFunction::DotProduct => a.iter().zip(b).map(|(x, y)| x * y).sum(),
            VectorSimilarityFunction::MaximumInnerProduct => {
                let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
                dot.max(0.0)
            }
        }
    }

    /// Scores two **byte** vectors, Lucene's
    /// `VectorSimilarityFunction.compare(byte[], byte[])`.
    ///
    /// Every sample is a signed 8-bit integer and the arithmetic is integer
    /// throughout, exactly as Lucene's `DefaultVectorUtilSupport` performs it,
    /// so the returned score (higher means more similar) is bit-identical:
    ///
    /// - `EUCLIDEAN`: `1 / (1 + Σ (aᵢ - bᵢ)²)`
    /// - `DOT_PRODUCT`: `0.5 + Σ aᵢ·bᵢ / (len · 2¹⁵)`
    /// - `COSINE`: `(1 + Σ aᵢ·bᵢ / √(Σ aᵢ² · Σ bᵢ²)) / 2`
    /// - `MAXIMUM_INNER_PRODUCT`: the dot product rescaled so it is never
    ///   negative, `1 / (1 - dot)` when `dot < 0` and `dot + 1` otherwise
    ///
    /// # Panics
    ///
    /// Panics if `a` and `b` have different lengths.
    pub fn compare_bytes(&self, a: &[i8], b: &[i8]) -> f32 {
        assert_eq!(
            a.len(),
            b.len(),
            "vectors must have the same number of dimensions"
        );
        match self {
            VectorSimilarityFunction::Euclidean => {
                let square_sum = square_distance_bytes(a, b);
                1.0 / (1.0 + square_sum as f32)
            }
            VectorSimilarityFunction::Cosine => (1.0 + cosine_bytes(a, b)) / 2.0,
            VectorSimilarityFunction::DotProduct => dot_product_score_bytes(a, b),
            VectorSimilarityFunction::MaximumInnerProduct => {
                scale_max_inner_product_score(dot_product_bytes(a, b) as f32)
            }
        }
    }

    /// Scores `a` and `b` under `encoding`: [`compare`](Self::compare) for
    /// float samples, [`compare_bytes`](Self::compare_bytes) for byte samples.
    ///
    /// This is the bridge used by the vector pipeline, which holds every
    /// field's samples as `f32` internally. A byte field's samples are stored as
    /// the exact integer they represent (see
    /// [`VectorEncoding::Byte`]), so the round-trip back to `i8` is lossless and
    /// the score equals [`compare_bytes`](Self::compare_bytes).
    ///
    /// # Panics
    ///
    /// Panics if `a` and `b` have different lengths.
    pub fn compare_values(&self, encoding: VectorEncoding, a: &[f32], b: &[f32]) -> f32 {
        match encoding {
            VectorEncoding::Float32 | VectorEncoding::Float16 => self.compare(a, b),
            VectorEncoding::Byte => {
                let a: Vec<i8> = a.iter().map(|&value| value as i8).collect();
                let b: Vec<i8> = b.iter().map(|&value| value as i8).collect();
                self.compare_bytes(&a, &b)
            }
        }
    }

    /// The stable on-disk code for this similarity function.
    ///
    /// `0` Euclidean, `1` Cosine, `2` DotProduct, `3` MaximumInnerProduct.
    pub const fn code(self) -> i32 {
        match self {
            VectorSimilarityFunction::Euclidean => 0,
            VectorSimilarityFunction::Cosine => 1,
            VectorSimilarityFunction::DotProduct => 2,
            VectorSimilarityFunction::MaximumInnerProduct => 3,
        }
    }

    /// Decodes an on-disk code produced by [`VectorSimilarityFunction::code`].
    pub fn from_code(code: i32) -> Result<Self> {
        match code {
            0 => Ok(VectorSimilarityFunction::Euclidean),
            1 => Ok(VectorSimilarityFunction::Cosine),
            2 => Ok(VectorSimilarityFunction::DotProduct),
            3 => Ok(VectorSimilarityFunction::MaximumInnerProduct),
            other => Err(Error::corrupt(format!(
                "unknown vector similarity code: {other}"
            ))),
        }
    }
}

/// The dot product of two byte vectors, accumulated in `i32` as Lucene does.
fn dot_product_bytes(a: &[i8], b: &[i8]) -> i32 {
    let mut total = 0i32;
    for (x, y) in a.iter().zip(b) {
        total += i32::from(*x) * i32::from(*y);
    }
    total
}

/// The sum of squared differences of two byte vectors.
fn square_distance_bytes(a: &[i8], b: &[i8]) -> i32 {
    let mut square_sum = 0i32;
    for (x, y) in a.iter().zip(b) {
        let diff = i32::from(*x) - i32::from(*y);
        square_sum += diff * diff;
    }
    square_sum
}

/// The cosine of two byte vectors, Lucene's `DefaultVectorUtilSupport.cosine`.
fn cosine_bytes(a: &[i8], b: &[i8]) -> f32 {
    let mut sum = 0i32;
    let mut norm_a = 0i32;
    let mut norm_b = 0i32;
    for (x, y) in a.iter().zip(b) {
        let x = i32::from(*x);
        let y = i32::from(*y);
        sum += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }
    (sum as f64 / (f64::from(norm_a) * f64::from(norm_b)).sqrt()) as f32
}

/// Lucene's `VectorUtil.dotProductScore`: a byte dot product mapped so the score
/// sits in `[0, 1]` (the denominator is `len · 2¹⁵`, the largest absolute value
/// two signed byte samples can produce).
fn dot_product_score_bytes(a: &[i8], b: &[i8]) -> f32 {
    let denom = a.len() as f32 * (1i32 << 15) as f32;
    0.5 + dot_product_bytes(a, b) as f32 / denom
}

/// Lucene's `VectorUtil.scaleMaxInnerProductScore`: rescales a raw dot product
/// so a maximum-inner-product score is never negative.
fn scale_max_inner_product_score(similarity: f32) -> f32 {
    if similarity < 0.0 {
        1.0 / (1.0 - similarity)
    } else {
        similarity + 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euclidean_of_identical_vectors_is_one() {
        let v = [1.0f32, 2.0, 3.0];
        assert_eq!(VectorSimilarityFunction::Euclidean.compare(&v, &v), 1.0);
    }

    #[test]
    fn euclidean_decreases_with_distance() {
        let near = VectorSimilarityFunction::Euclidean.compare(&[0.0, 0.0], &[1.0, 0.0]);
        let far = VectorSimilarityFunction::Euclidean.compare(&[0.0, 0.0], &[10.0, 0.0]);
        assert!(near > far);
        assert!(near > 0.0 && near < 1.0);
    }

    #[test]
    fn cosine_of_identical_vectors_is_one() {
        let v = [3.0f32, -4.0, 12.0];
        assert!((VectorSimilarityFunction::Cosine.compare(&v, &v) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cosine_of_orthogonal_vectors_is_zero() {
        let score = VectorSimilarityFunction::Cosine.compare(&[1.0, 0.0], &[0.0, 1.0]);
        assert_eq!(score, 0.0);
    }

    #[test]
    fn cosine_of_zero_vector_is_zero() {
        let score = VectorSimilarityFunction::Cosine.compare(&[0.0, 0.0], &[1.0, 1.0]);
        assert_eq!(score, 0.0);
    }

    #[test]
    fn dot_product_of_orthogonal_vectors_is_zero() {
        let score = VectorSimilarityFunction::DotProduct.compare(&[1.0, 0.0], &[0.0, 1.0]);
        assert_eq!(score, 0.0);
    }

    #[test]
    fn dot_product_sums_products() {
        let score =
            VectorSimilarityFunction::DotProduct.compare(&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]);
        assert_eq!(score, 32.0);
    }

    #[test]
    fn maximum_inner_product_of_opposite_vectors_is_zero() {
        let score =
            VectorSimilarityFunction::MaximumInnerProduct.compare(&[1.0, 2.0], &[-1.0, -2.0]);
        assert_eq!(score, 0.0);
    }

    #[test]
    fn maximum_inner_product_keeps_positive_scores() {
        let score = VectorSimilarityFunction::MaximumInnerProduct.compare(&[1.0, 2.0], &[1.0, 2.0]);
        assert_eq!(score, 5.0);
    }

    #[test]
    #[should_panic(expected = "vectors must have the same number of dimensions")]
    fn compare_rejects_mismatched_lengths() {
        VectorSimilarityFunction::Euclidean.compare(&[1.0, 2.0], &[1.0]);
    }

    #[test]
    fn byte_euclidean_matches_lucenes_integer_arithmetic() {
        // Identical vectors are as close as possible.
        assert_eq!(
            VectorSimilarityFunction::Euclidean.compare_bytes(&[1, 2, 3], &[1, 2, 3]),
            1.0
        );
        // One unit apart on one axis: 1 / (1 + 1).
        assert_eq!(
            VectorSimilarityFunction::Euclidean.compare_bytes(&[0, 0], &[1, 0]),
            0.5
        );
        // Ten units apart on one axis: 1 / (1 + 100).
        assert_eq!(
            VectorSimilarityFunction::Euclidean.compare_bytes(&[0, 0], &[10, 0]),
            1.0 / 101.0
        );
        // The most negative and most positive samples still fit an i32 sum.
        assert_eq!(
            VectorSimilarityFunction::Euclidean.compare_bytes(&[-128], &[127]),
            1.0 / (1.0 + 255.0 * 255.0)
        );
    }

    #[test]
    fn byte_dot_product_uses_the_high_bit_denominator() {
        // 1*4 + 2*5 + 3*6 = 32, over len * 2^15 = 3 * 32768.
        let expected = 0.5 + 32.0 / (3.0 * 32768.0);
        assert_eq!(
            VectorSimilarityFunction::DotProduct.compare_bytes(&[1, 2, 3], &[4, 5, 6]),
            expected
        );
        // The dot product is centred on 0.5: opposite vectors fall just below it.
        assert_eq!(
            VectorSimilarityFunction::DotProduct.compare_bytes(&[1, 2], &[-1, -2]),
            0.5 - 5.0 / (2.0 * 32768.0)
        );
    }

    #[test]
    fn byte_cosine_matches_lucene() {
        assert_eq!(
            VectorSimilarityFunction::Cosine.compare_bytes(&[3, -4, 12], &[3, -4, 12]),
            1.0
        );
        // Orthogonal byte vectors: (1 + 0) / 2.
        assert_eq!(
            VectorSimilarityFunction::Cosine.compare_bytes(&[1, 0], &[0, 1]),
            0.5
        );
        // A zero vector makes the denominator zero; Lucene yields NaN, which is
        // exactly why a byte field with cosine similarity forbids it.
        assert!(
            VectorSimilarityFunction::Cosine
                .compare_bytes(&[0, 0], &[1, 1])
                .is_nan()
        );
    }

    #[test]
    fn byte_maximum_inner_product_is_never_negative() {
        // A positive dot product is shifted up by one.
        assert_eq!(
            VectorSimilarityFunction::MaximumInnerProduct.compare_bytes(&[1, 2], &[1, 2]),
            6.0
        );
        // A negative dot product is folded into (0, 1): 1 / (1 + 5).
        assert_eq!(
            VectorSimilarityFunction::MaximumInnerProduct.compare_bytes(&[1, 2], &[-1, -2]),
            1.0 / 6.0
        );
    }

    #[test]
    fn compare_values_dispatches_on_the_encoding() {
        let a = [1.0f32, -2.0, 3.0];
        let b = [4.0f32, 5.0, -6.0];
        assert_eq!(
            VectorSimilarityFunction::DotProduct.compare_values(VectorEncoding::Float32, &a, &b),
            VectorSimilarityFunction::DotProduct.compare(&a, &b)
        );
        assert_eq!(
            VectorSimilarityFunction::DotProduct.compare_values(VectorEncoding::Byte, &a, &b),
            VectorSimilarityFunction::DotProduct.compare_bytes(&[1, -2, 3], &[4, 5, -6])
        );
    }

    #[test]
    #[should_panic(expected = "vectors must have the same number of dimensions")]
    fn compare_bytes_rejects_mismatched_lengths() {
        VectorSimilarityFunction::Euclidean.compare_bytes(&[1, 2], &[1]);
    }
}
