//! Checksum framing, Lucene's `ChecksumIndexInput`/`ChecksumIndexOutput`.
//!
//! Both wrap a delegate stream and keep a running CRC32 over every byte that
//! passes through them. A writer records the digest at the end of a file with
//! [`ChecksumIndexOutput::write_checksum`], and a reader verifies it with
//! [`ChecksumIndexInput::verify_checksum`].
//!
//! The digest is a plain little-endian `i32` so that it is byte-for-byte
//! compatible with Lucene's `writeInt((int) digest.getValue())`.

use crate::error::{Error, Result};
use crate::util::crc32;

use super::{DataInput, DataOutput, IndexInput, IndexOutput};

/// An [`IndexOutput`] that hashes everything written through it.
pub struct ChecksumIndexOutput {
    inner: Box<dyn IndexOutput>,
    hasher: crc32::Hasher,
}

impl ChecksumIndexOutput {
    /// Wraps `inner`, hashing all subsequent writes.
    pub fn new(inner: Box<dyn IndexOutput>) -> Self {
        ChecksumIndexOutput {
            inner,
            hasher: crc32::Hasher::new(),
        }
    }

    /// The CRC32 of all bytes written so far.
    pub fn checksum(&self) -> u32 {
        self.hasher.clone().finalize()
    }

    /// Writes the current checksum as a little-endian `i32`.
    ///
    /// The checksum bytes are written directly to the delegate and are *not*
    /// folded into the digest, matching Lucene.
    pub fn write_checksum(&mut self) -> Result<()> {
        let value = self.checksum();
        self.inner.write_int(value as i32)
    }

    /// Consumes this output, returning the wrapped stream.
    pub fn into_inner(self) -> Box<dyn IndexOutput> {
        self.inner
    }
}

impl DataOutput for ChecksumIndexOutput {
    fn write_byte(&mut self, byte: u8) -> Result<()> {
        self.hasher.update(&[byte]);
        self.inner.write_byte(byte)
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.hasher.update(bytes);
        self.inner.write_bytes(bytes)
    }
}

impl IndexOutput for ChecksumIndexOutput {
    fn file_pointer(&self) -> u64 {
        self.inner.file_pointer()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn checksum(&self) -> u64 {
        self.checksum() as u64
    }

    fn close(&mut self) -> Result<()> {
        self.inner.close()
    }
}

/// An [`IndexInput`] that hashes everything read through it.
pub struct ChecksumIndexInput {
    inner: Box<dyn IndexInput>,
    hasher: crc32::Hasher,
}

impl ChecksumIndexInput {
    /// Wraps `inner`, hashing all subsequent reads.
    pub fn new(inner: Box<dyn IndexInput>) -> Self {
        ChecksumIndexInput {
            inner,
            hasher: crc32::Hasher::new(),
        }
    }

    /// The CRC32 of all bytes read so far.
    pub fn checksum(&self) -> u32 {
        self.hasher.clone().finalize()
    }

    /// Reads a trailing `i32` checksum and compares it to the running digest.
    pub fn verify_checksum(&mut self) -> Result<()> {
        let expected = self.inner.read_int()? as u32;
        let actual = self.checksum();
        if expected != actual {
            return Err(Error::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    /// Consumes this input, returning the wrapped stream.
    pub fn into_inner(self) -> Box<dyn IndexInput> {
        self.inner
    }
}

impl DataInput for ChecksumIndexInput {
    fn read_byte(&mut self) -> Result<u8> {
        let byte = self.inner.read_byte()?;
        self.hasher.update(&[byte]);
        Ok(byte)
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()> {
        self.inner.read_bytes(buf)?;
        self.hasher.update(buf);
        Ok(())
    }
}

impl IndexInput for ChecksumIndexInput {
    fn clone_box(&self) -> Box<dyn IndexInput> {
        Box::new(ChecksumIndexInput {
            inner: self.inner.clone_box(),
            hasher: self.hasher.clone(),
        })
    }

    fn file_pointer(&self) -> u64 {
        self.inner.file_pointer()
    }

    /// Seeks forward by reading (and hashing) the skipped bytes.
    ///
    /// Backward seeks are rejected, matching Lucene's `ChecksumIndexInput`,
    /// because they would silently corrupt the running digest.
    fn seek(&mut self, position: u64) -> Result<()> {
        let current = self.inner.file_pointer();
        if position < current {
            return Err(Error::illegal_argument(format!(
                "ChecksumIndexInput cannot seek backwards (pos={position} filePointer={current})"
            )));
        }
        let mut remaining = position - current;
        let mut buffer = [0u8; 1024];
        while remaining > 0 {
            let step = remaining.min(buffer.len() as u64) as usize;
            self.read_bytes(&mut buffer[..step])?;
            remaining -= step as u64;
        }
        Ok(())
    }

    fn length(&self) -> u64 {
        self.inner.length()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn slice(&self, description: &str, offset: u64, length: u64) -> Result<Box<dyn IndexInput>> {
        let inner = self.inner.slice(description, offset, length)?;
        Ok(Box::new(ChecksumIndexInput::new(inner)))
    }

    fn close(&mut self) -> Result<()> {
        self.inner.close()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use crate::store::ByteArrayDataInput;

    use super::*;

    /// An [`IndexOutput`] writing into a byte buffer shared with the test.
    #[derive(Clone, Default)]
    struct SharedOutput {
        buffer: Arc<Mutex<Vec<u8>>>,
    }

    impl SharedOutput {
        fn bytes(&self) -> Vec<u8> {
            self.buffer.lock().unwrap().clone()
        }
    }

    impl DataOutput for SharedOutput {
        fn write_byte(&mut self, byte: u8) -> Result<()> {
            self.buffer.lock().unwrap().push(byte);
            Ok(())
        }

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
            self.buffer.lock().unwrap().extend_from_slice(bytes);
            Ok(())
        }
    }

    impl IndexOutput for SharedOutput {
        fn file_pointer(&self) -> u64 {
            self.buffer.lock().unwrap().len() as u64
        }

        fn name(&self) -> &str {
            "shared"
        }
    }

    #[test]
    fn output_then_input_roundtrip_verifies() {
        let shared = SharedOutput::default();
        let mut output = ChecksumIndexOutput::new(Box::new(shared.clone()));
        output.write_string("hello world").unwrap();
        output.write_vlong(42).unwrap();
        output.write_checksum().unwrap();

        let bytes = shared.bytes();
        assert_eq!(bytes.len() as u64, output.file_pointer());

        let mut input = ChecksumIndexInput::new(Box::new(ByteArrayDataInput::new(bytes)));
        assert_eq!(input.read_string().unwrap(), "hello world");
        assert_eq!(input.read_vlong().unwrap(), 42);
        input.verify_checksum().unwrap();
    }

    #[test]
    fn corrupted_payload_is_detected() {
        let shared = SharedOutput::default();
        let mut output = ChecksumIndexOutput::new(Box::new(shared.clone()));
        output.write_int(7).unwrap();
        output.write_checksum().unwrap();

        let mut bytes = shared.bytes();
        bytes[0] ^= 0xFF;

        let mut input = ChecksumIndexInput::new(Box::new(ByteArrayDataInput::new(bytes)));
        input.read_int().unwrap();
        assert!(matches!(
            input.verify_checksum(),
            Err(Error::ChecksumMismatch { .. })
        ));
    }
}
