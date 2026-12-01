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
}
