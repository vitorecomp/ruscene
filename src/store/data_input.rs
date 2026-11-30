//! The [`DataInput`] trait: reads Lucene's primitive wire encodings.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::util::math_util;

/// Reads primitive values using Lucene's encodings.
///
/// Only [`DataInput::read_byte`] and [`DataInput::read_bytes`] are required;
/// every other method has a correct default built on top of them, so an
/// implementor can stay small and still support the full encoding surface.
pub trait DataInput {
    /// Reads one byte.
    fn read_byte(&mut self) -> Result<u8>;

    /// Reads exactly `buf.len()` bytes into `buf`.
    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()>;

    /// Reads a big-endian `i16`.
    fn read_short(&mut self) -> Result<i16> {
        let hi = self.read_byte()?;
        let lo = self.read_byte()?;
        Ok(i16::from_be_bytes([hi, lo]))
    }

    /// Reads a big-endian `i32`.
    fn read_int(&mut self) -> Result<i32> {
        let mut buf = [0u8; 4];
        self.read_bytes(&mut buf)?;
        Ok(i32::from_be_bytes(buf))
    }

    /// Reads a big-endian `i64`.
    fn read_long(&mut self) -> Result<i64> {
        let mut buf = [0u8; 8];
        self.read_bytes(&mut buf)?;
        Ok(i64::from_be_bytes(buf))
    }

    /// Reads a 7-bit variable length `i32`.
    fn read_vint(&mut self) -> Result<i32> {
        let mut value = 0i32;
        let mut shift = 0;
        loop {
            let byte = self.read_byte()?;
            let mask = if shift == 28 { 0x0F } else { 0x7F };
            value |= ((byte & mask) as i32) << shift;
            if byte < 0x80 {
                return Ok(value);
            }
            if shift >= 28 {
                return Err(Error::corrupt("invalid vInt encoding"));
            }
            shift += 7;
        }
    }

    /// Reads a 7-bit variable length `i64`.
    ///
    /// Supports the full range, including the 10-byte encoding of negative
    /// values, matching [`DataOutput::write_vlong`](super::DataOutput::write_vlong).
    fn read_vlong(&mut self) -> Result<i64> {
        let mut value = 0i64;
        let mut shift = 0u32;
        loop {
            let byte = self.read_byte()?;
            value |= ((byte & 0x7F) as i64) << shift;
            if byte < 0x80 {
                return Ok(value);
            }
            if shift >= 63 {
                return Err(Error::corrupt("invalid vLong encoding"));
            }
            shift += 7;
        }
    }

    /// Reads a zig-zag encoded `i32`.
    fn read_zint(&mut self) -> Result<i32> {
        Ok(math_util::zig_zag_decode_i32(self.read_vint()? as u32))
    }

    /// Reads a zig-zag encoded `i64`.
    fn read_zlong(&mut self) -> Result<i64> {
        Ok(math_util::zig_zag_decode_i64(self.read_vlong()? as u64))
    }

    /// Reads a UTF-8 string prefixed by its byte length.
    fn read_string(&mut self) -> Result<String> {
        let length = self.read_vint()?;
        if length < 0 {
            return Err(Error::corrupt(format!("negative string length: {length}")));
        }
        let mut buf = vec![0u8; length as usize];
        self.read_bytes(&mut buf)?;
        String::from_utf8(buf).map_err(|e| Error::corrupt(format!("invalid UTF-8 string: {e}")))
    }

    /// Reads a map of strings written by
    /// [`DataOutput::write_map_of_strings`](super::DataOutput::write_map_of_strings).
    ///
    /// The keys are returned in sorted order, matching Lucene.
    fn read_map_of_strings(&mut self) -> Result<BTreeMap<String, String>> {
        let count = self.read_vint()?;
        if count < 0 {
            return Err(Error::corrupt(format!("negative map size: {count}")));
        }
        let mut map = BTreeMap::new();
        for _ in 0..count {
            let key = self.read_string()?;
            let value = self.read_string()?;
            map.insert(key, value);
        }
        Ok(map)
    }

    /// Reads a set of strings written by
    /// [`DataOutput::write_set_of_strings`](super::DataOutput::write_set_of_strings).
    fn read_set_of_strings(&mut self) -> Result<BTreeSet<String>> {
        let count = self.read_vint()?;
        if count < 0 {
            return Err(Error::corrupt(format!("negative set size: {count}")));
        }
        let mut set = BTreeSet::new();
        for _ in 0..count {
            set.insert(self.read_string()?);
        }
        Ok(set)
    }

    /// Skips `num_bytes` bytes.
    fn skip_bytes(&mut self, mut num_bytes: u64) -> Result<()> {
        let mut scratch = [0u8; 1024];
        while num_bytes > 0 {
            let chunk = num_bytes.min(scratch.len() as u64) as usize;
            self.read_bytes(&mut scratch[..chunk])?;
            num_bytes -= chunk as u64;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ByteArrayDataInput, ByteArrayDataOutput, DataOutput};
    use super::*;

    fn vlong_roundtrip(value: i64) {
        let mut out = ByteArrayDataOutput::new();
        out.write_vlong(value).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(input.read_vlong().unwrap(), value);
    }

    #[test]
    fn vlong_handles_full_range() {
        for value in [
            0i64,
            1,
            -1,
            i64::MIN,
            i64::MAX,
            -123456789,
            1 << 62,
            -(1 << 62),
        ] {
            vlong_roundtrip(value);
        }
    }

    #[test]
    fn vint_handles_full_range() {
        for value in [0i32, 1, -1, i32::MIN, i32::MAX, -123456789] {
            let mut out = ByteArrayDataOutput::new();
            out.write_vint(value).unwrap();
            let mut input = ByteArrayDataInput::new(out.into_bytes());
            assert_eq!(input.read_vint().unwrap(), value);
        }
    }
}
