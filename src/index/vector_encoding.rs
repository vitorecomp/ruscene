//! The element type a dense vector field stores.
//!
//! Mirrors Lucene's `org.apache.lucene.index.VectorEncoding`. A vector field
//! fixes one encoding up front: a signed byte, a 32-bit float, or a 16-bit
//! half float.
//!
//! The encoding decides how many bytes one dimension occupies on disk (Lucene's
//! `byteSize`) and which arithmetic a similarity comparison uses: `FLOAT32` and
//! `FLOAT16` compare `f32` samples (half samples are widened first), `BYTE`
//! compares signed 8-bit integer samples with integer arithmetic.

use crate::error::{Error, Result};

/// The element type of a dense vector field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorEncoding {
    /// Signed 8-bit integer samples, one byte per dimension (`BYTE`).
    Byte,
    /// 32-bit IEEE-754 float samples, four bytes per dimension (`FLOAT32`).
    Float32,
    /// 16-bit IEEE-754 half float samples, two bytes per dimension (`FLOAT16`).
    ///
    /// Samples are widened to `f32` on read, so scoring uses the same float
    /// arithmetic as `FLOAT32`; only the stored precision differs.
    Float16,
}

impl VectorEncoding {
    /// The number of bytes one dimension occupies on disk (Lucene's
    /// `byteSize`).
    pub const fn byte_size(self) -> usize {
        match self {
            VectorEncoding::Byte => 1,
            VectorEncoding::Float32 => 4,
            VectorEncoding::Float16 => 2,
        }
    }

    /// Whether the samples are floating point, Lucene's `isFloatingPoint`.
    pub const fn is_floating_point(self) -> bool {
        matches!(self, VectorEncoding::Float32 | VectorEncoding::Float16)
    }

    /// The stable on-disk code: `0` for `Byte`, `1` for `Float32`, `2` for
    /// `Float16`.
    pub const fn code(self) -> i32 {
        match self {
            VectorEncoding::Byte => 0,
            VectorEncoding::Float32 => 1,
            VectorEncoding::Float16 => 2,
        }
    }

    /// Decodes an on-disk code produced by [`VectorEncoding::code`].
    pub fn from_code(code: i32) -> Result<Self> {
        match code {
            0 => Ok(VectorEncoding::Byte),
            1 => Ok(VectorEncoding::Float32),
            2 => Ok(VectorEncoding::Float16),
            other => Err(Error::corrupt(format!(
                "unknown vector encoding code: {other}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_sizes_match_lucene() {
        assert_eq!(VectorEncoding::Byte.byte_size(), 1);
        assert_eq!(VectorEncoding::Float32.byte_size(), 4);
        assert_eq!(VectorEncoding::Float16.byte_size(), 2);
    }

    #[test]
    fn only_float_encodings_are_floating_point() {
        assert!(VectorEncoding::Float32.is_floating_point());
        assert!(VectorEncoding::Float16.is_floating_point());
        assert!(!VectorEncoding::Byte.is_floating_point());
    }

    #[test]
    fn codes_round_trip() {
        for encoding in [
            VectorEncoding::Byte,
            VectorEncoding::Float32,
            VectorEncoding::Float16,
        ] {
            assert_eq!(
                VectorEncoding::from_code(encoding.code()).unwrap(),
                encoding
            );
        }
    }

    #[test]
    fn unknown_codes_are_rejected() {
        assert!(VectorEncoding::from_code(7).is_err());
        assert!(VectorEncoding::from_code(-1).is_err());
    }
}
