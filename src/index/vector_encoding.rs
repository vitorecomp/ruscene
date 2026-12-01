//! The element type a dense vector field stores.
//!
//! Mirrors Lucene's `org.apache.lucene.index.VectorEncoding`. A vector field
//! fixes one encoding up front; Lucene also defines a half-precision `FLOAT16`
//! that this port does not implement yet.
//!
//! The encoding decides how many bytes one dimension occupies on disk (Lucene's
//! `byteSize`) and which arithmetic a similarity comparison uses: `FLOAT32`
//! compares `f32` samples, `BYTE` compares signed 8-bit integer samples with
//! integer arithmetic.

use crate::error::{Error, Result};

/// The element type of a dense vector field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorEncoding {
    /// Signed 8-bit integer samples, one byte per dimension (`BYTE`).
    Byte,
    /// 32-bit IEEE-754 float samples, four bytes per dimension (`FLOAT32`).
    Float32,
}

impl VectorEncoding {
    /// The number of bytes one dimension occupies on disk (Lucene's
    /// `byteSize`).
    pub const fn byte_size(self) -> usize {
        match self {
            VectorEncoding::Byte => 1,
            VectorEncoding::Float32 => 4,
        }
    }

    /// Whether the samples are floating point, Lucene's `isFloatingPoint`.
    pub const fn is_floating_point(self) -> bool {
        matches!(self, VectorEncoding::Float32)
    }

    /// The stable on-disk code: `0` for `Byte`, `1` for `Float32`.
    pub const fn code(self) -> i32 {
        match self {
            VectorEncoding::Byte => 0,
            VectorEncoding::Float32 => 1,
        }
    }

    /// Decodes an on-disk code produced by [`VectorEncoding::code`].
    pub fn from_code(code: i32) -> Result<Self> {
        match code {
            0 => Ok(VectorEncoding::Byte),
            1 => Ok(VectorEncoding::Float32),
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
    }

    #[test]
    fn only_float32_is_floating_point() {
        assert!(VectorEncoding::Float32.is_floating_point());
        assert!(!VectorEncoding::Byte.is_floating_point());
    }

    #[test]
    fn codes_round_trip() {
        for encoding in [VectorEncoding::Byte, VectorEncoding::Float32] {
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
