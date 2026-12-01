//! The [`DataOutput`] trait: writes Lucene's primitive wire encodings.
//!
//! Fixed width integers are little-endian, matching Lucene's `DataOutput`.
//! Codec headers and footers are the exception: they use the explicit
//! big-endian [`DataOutput::write_be_int`] and [`DataOutput::write_be_long`].

use std::collections::{BTreeMap, BTreeSet};

use crate::error::Result;
use crate::util::math_util;

/// Writes primitive values using Lucene's encodings.
///
/// Only [`DataOutput::write_byte`] and [`DataOutput::write_bytes`] are required;
/// the remaining methods are provided in terms of them.
pub trait DataOutput {
    /// Writes one byte.
    fn write_byte(&mut self, byte: u8) -> Result<()>;

    /// Writes all bytes in `bytes`.
    fn write_bytes(&mut self, bytes: &[u8]) -> Result<()>;

    /// Writes a little-endian `i16`, matching Lucene's `DataOutput.writeShort`.
    fn write_short(&mut self, value: i16) -> Result<()> {
        self.write_bytes(&value.to_le_bytes())
    }

    /// Writes a little-endian `i32`, matching Lucene's `DataOutput.writeInt`.
    fn write_int(&mut self, value: i32) -> Result<()> {
        self.write_bytes(&value.to_le_bytes())
    }

    /// Writes a little-endian `i64`, matching Lucene's `DataOutput.writeLong`.
    fn write_long(&mut self, value: i64) -> Result<()> {
        self.write_bytes(&value.to_le_bytes())
    }

    /// Writes a big-endian `i32`, matching Lucene's `CodecUtil.writeBEInt`.
    ///
    /// Only codec headers and footers are big-endian; the rest of Lucene's
    /// primitive IO is little-endian.
    fn write_be_int(&mut self, value: i32) -> Result<()> {
        self.write_bytes(&value.to_be_bytes())
    }

    /// Writes a big-endian `i64`, matching Lucene's `CodecUtil.writeBELong`.
    fn write_be_long(&mut self, value: i64) -> Result<()> {
        self.write_bytes(&value.to_be_bytes())
    }

    /// Writes every `i16` in `values` little-endian.
    ///
    /// The counterpart of [`DataInput::read_shorts`](super::DataInput::read_shorts);
    /// Lucene spells out the same loop at each `writeShort` call site.
    fn write_shorts(&mut self, values: &[i16]) -> Result<()> {
        for value in values {
            self.write_short(*value)?;
        }
        Ok(())
    }

    /// Writes every `i32` in `values` little-endian.
    ///
    /// The counterpart of [`DataInput::read_ints`](super::DataInput::read_ints).
    fn write_ints(&mut self, values: &[i32]) -> Result<()> {
        for value in values {
            self.write_int(*value)?;
        }
        Ok(())
    }

    /// Writes every `i64` in `values` little-endian.
    ///
    /// The counterpart of [`DataInput::read_longs`](super::DataInput::read_longs).
    fn write_longs(&mut self, values: &[i64]) -> Result<()> {
        for value in values {
            self.write_long(*value)?;
        }
        Ok(())
    }

    /// Writes every `f32` in `values` little-endian, as its `i32` bit pattern.
    ///
    /// The counterpart of [`DataInput::read_floats`](super::DataInput::read_floats).
    fn write_floats(&mut self, values: &[f32]) -> Result<()> {
        for value in values {
            self.write_int(value.to_bits() as i32)?;
        }
        Ok(())
    }

    /// Writes a 7-bit variable length `i32`.
    fn write_vint(&mut self, mut value: i32) -> Result<()> {
        while (value & !0x7F) != 0 {
            self.write_byte(((value & 0x7F) | 0x80) as u8)?;
            value = ((value as u32) >> 7) as i32;
        }
        self.write_byte(value as u8)
    }

    /// Writes a 7-bit variable length `i64`.
    fn write_vlong(&mut self, mut value: i64) -> Result<()> {
        while (value & !0x7F) != 0 {
            self.write_byte(((value & 0x7F) | 0x80) as u8)?;
            value = ((value as u64) >> 7) as i64;
        }
        self.write_byte(value as u8)
    }

    /// Writes a zig-zag encoded `i32`.
    fn write_zint(&mut self, value: i32) -> Result<()> {
        self.write_vint(math_util::zig_zag_encode_i32(value) as i32)
    }

    /// Writes a zig-zag encoded `i64`.
    fn write_zlong(&mut self, value: i64) -> Result<()> {
        self.write_vlong(math_util::zig_zag_encode_i64(value) as i64)
    }

    /// Writes a UTF-8 string prefixed by its byte length.
    fn write_string(&mut self, value: &str) -> Result<()> {
        self.write_vint(value.len() as i32)?;
        self.write_bytes(value.as_bytes())
    }

    /// Writes a map of strings.
    ///
    /// A [`BTreeMap`] is required so that keys are emitted in sorted order, which
    /// is what Lucene expects to be able to read them back.
    fn write_map_of_strings(&mut self, map: &BTreeMap<String, String>) -> Result<()> {
        self.write_vint(map.len() as i32)?;
        for (key, value) in map {
            self.write_string(key)?;
            self.write_string(value)?;
        }
        Ok(())
    }

    /// Writes a set of strings in sorted order.
    fn write_set_of_strings(&mut self, set: &BTreeSet<String>) -> Result<()> {
        self.write_vint(set.len() as i32)?;
        for value in set {
            self.write_string(value)?;
        }
        Ok(())
    }
}
