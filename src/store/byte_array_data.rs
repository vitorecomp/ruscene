//! In-memory byte array streams, Lucene's `ByteArrayDataInput`/`DataOutput`.

use crate::error::{Error, Result};

use super::{DataInput, DataOutput, IndexInput, IndexOutput};

/// A [`DataInput`] reading from an owned byte buffer.
#[derive(Clone, Debug)]
pub struct ByteArrayDataInput {
    bytes: Vec<u8>,
    position: usize,
}

impl ByteArrayDataInput {
    /// Creates an input over `bytes`.
    pub fn new(bytes: Vec<u8>) -> Self {
        ByteArrayDataInput { bytes, position: 0 }
    }

    /// Creates an input by copying `bytes`.
    pub fn from_slice(bytes: &[u8]) -> Self {
        ByteArrayDataInput::new(bytes.to_vec())
    }

    /// The current read position.
    pub fn position(&self) -> usize {
        self.position
    }

    /// The number of bytes left to read.
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.position
    }

    /// Rewinds the read position to the start.
    pub fn reset(&mut self) {
        self.position = 0;
    }
}

impl DataInput for ByteArrayDataInput {
    fn read_byte(&mut self) -> Result<u8> {
        let byte = self.bytes.get(self.position).copied().ok_or(Error::Eof {
            expected: 1,
            offset: self.position as u64,
        })?;
        self.position += 1;
        Ok(byte)
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()> {
        let end = self.position + buf.len();
        if end > self.bytes.len() {
            return Err(Error::Eof {
                expected: buf.len(),
                offset: self.position as u64,
            });
        }
        buf.copy_from_slice(&self.bytes[self.position..end]);
        self.position = end;
        Ok(())
    }
}

impl IndexInput for ByteArrayDataInput {
    fn clone_box(&self) -> Box<dyn IndexInput> {
        Box::new(self.clone())
    }

    fn file_pointer(&self) -> u64 {
        self.position as u64
    }

    fn seek(&mut self, position: u64) -> Result<()> {
        if position > self.bytes.len() as u64 {
            return Err(Error::illegal_argument(format!(
                "cannot seek to {position} in a {} byte buffer",
                self.bytes.len()
            )));
        }
        self.position = position as usize;
        Ok(())
    }

    fn length(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn name(&self) -> &str {
        "ByteArrayDataInput"
    }

    fn slice(&self, _description: &str, offset: u64, length: u64) -> Result<Box<dyn IndexInput>> {
        let end = offset
            .checked_add(length)
            .ok_or_else(|| Error::illegal_argument("slice offset overflows".to_string()))?;
        if end > self.bytes.len() as u64 {
            return Err(Error::illegal_argument(format!(
                "slice [{offset}, {end}) exceeds buffer length {}",
                self.bytes.len()
            )));
        }
        let start = offset as usize;
        let end = start + length as usize;
        Ok(Box::new(ByteArrayDataInput::new(
            self.bytes[start..end].to_vec(),
        )))
    }
}

/// A [`DataOutput`] appending to an owned byte buffer.
#[derive(Clone, Debug, Default)]
pub struct ByteArrayDataOutput {
    bytes: Vec<u8>,
}

impl ByteArrayDataOutput {
    /// Creates an empty output.
    pub fn new() -> Self {
        ByteArrayDataOutput { bytes: Vec::new() }
    }

    /// Creates an empty output with the given initial capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        ByteArrayDataOutput {
            bytes: Vec::with_capacity(capacity),
        }
    }

    /// The number of bytes written.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether nothing has been written yet.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The written bytes as a slice.
    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    /// Consumes the output, returning the written bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Clears the buffer for reuse.
    pub fn reset(&mut self) {
        self.bytes.clear();
    }
}

impl DataOutput for ByteArrayDataOutput {
    fn write_byte(&mut self, byte: u8) -> Result<()> {
        self.bytes.push(byte);
        Ok(())
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
}

impl IndexOutput for ByteArrayDataOutput {
    fn file_pointer(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn name(&self) -> &str {
        "ByteArrayDataOutput"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_read_primitives() {
        let mut out = ByteArrayDataOutput::new();
        out.write_int(0x0102_0304).unwrap();
        out.write_long(-1).unwrap();
        out.write_vint(300).unwrap();
        out.write_zint(-12345).unwrap();
        out.write_string("héllo").unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(input.read_int().unwrap(), 0x0102_0304);
        assert_eq!(input.read_long().unwrap(), -1);
        assert_eq!(input.read_vint().unwrap(), 300);
        assert_eq!(input.read_zint().unwrap(), -12345);
        assert_eq!(input.read_string().unwrap(), "héllo");
        assert_eq!(input.remaining(), 0);
    }

    #[test]
    fn eof_is_reported() {
        let mut input = ByteArrayDataInput::new(vec![1, 2]);
        assert_eq!(input.read_byte().unwrap(), 1);
        assert_eq!(input.read_byte().unwrap(), 2);
        assert!(matches!(input.read_byte(), Err(Error::Eof { .. })));
    }
}
