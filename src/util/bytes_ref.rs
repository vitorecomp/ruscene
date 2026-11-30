//! A byte sequence value type, Lucene's `BytesRef`.
//!
//! Unlike the Java version (which is a `(byte[], offset, length)` view) this is
//! an owned buffer, which keeps lifetimes out of the public API. Ordering is
//! lexicographic over unsigned bytes, matching Lucene's comparison.

use std::fmt;

/// An owned sequence of bytes.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BytesRef {
    bytes: Vec<u8>,
}

impl BytesRef {
    /// Creates an empty reference.
    pub fn new() -> Self {
        BytesRef { bytes: Vec::new() }
    }

    /// Creates a reference by copying `bytes`.
    pub fn from_slice(bytes: &[u8]) -> Self {
        BytesRef {
            bytes: bytes.to_vec(),
        }
    }

    /// The bytes as a slice.
    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes as a mutable slice.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.bytes
    }

    /// The number of bytes.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether there are no bytes.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Interprets the bytes as UTF-8, replacing invalid sequences.
    pub fn utf8_to_string_lossy(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

impl From<&str> for BytesRef {
    fn from(value: &str) -> Self {
        BytesRef::from_slice(value.as_bytes())
    }
}

impl From<String> for BytesRef {
    fn from(value: String) -> Self {
        BytesRef::from_slice(value.as_bytes())
    }
}

impl From<Vec<u8>> for BytesRef {
    fn from(bytes: Vec<u8>) -> Self {
        BytesRef { bytes }
    }
}

impl From<&[u8]> for BytesRef {
    fn from(bytes: &[u8]) -> Self {
        BytesRef::from_slice(bytes)
    }
}

impl AsRef<[u8]> for BytesRef {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

impl fmt::Debug for BytesRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BytesRef({:?})", self.utf8_to_string_lossy())
    }
}

impl fmt::Display for BytesRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.utf8_to_string_lossy())
    }
}

/// A reusable buffer for building [`BytesRef`]s, Lucene's `BytesRefBuilder`.
#[derive(Clone, Default)]
pub struct BytesRefBuilder {
    inner: BytesRef,
}

impl BytesRefBuilder {
    /// Creates an empty builder.
    pub fn new() -> Self {
        BytesRefBuilder::default()
    }

    /// Replaces the contents with `bytes`.
    pub fn set(&mut self, bytes: &[u8]) {
        self.inner.bytes.clear();
        self.inner.bytes.extend_from_slice(bytes);
    }

    /// Appends a single byte.
    pub fn append_byte(&mut self, byte: u8) {
        self.inner.bytes.push(byte);
    }

    /// Appends `bytes`.
    pub fn append(&mut self, bytes: &[u8]) {
        self.inner.bytes.extend_from_slice(bytes);
    }

    /// Removes all bytes.
    pub fn clear(&mut self) {
        self.inner.bytes.clear();
    }

    /// The number of bytes held.
    pub fn len(&self) -> usize {
        self.inner.bytes.len()
    }

    /// Whether the builder is empty.
    pub fn is_empty(&self) -> bool {
        self.inner.bytes.is_empty()
    }

    /// Borrows the current contents.
    pub fn as_bytes_ref(&self) -> &BytesRef {
        &self.inner
    }

    /// Consumes the builder, returning the contents.
    pub fn into_bytes_ref(self) -> BytesRef {
        self.inner
    }
}

impl std::ops::Deref for BytesRefBuilder {
    type Target = BytesRef;

    fn deref(&self) -> &BytesRef {
        &self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordering_is_unsigned_lexicographic() {
        let a = BytesRef::from_slice(&[0x80]);
        let b = BytesRef::from_slice(&[0x01, 0x00]);
        // 0x80 as an unsigned byte sorts after 0x01, even though 0x80 is
        // negative when read as i8.
        assert!(a > b);
    }

    #[test]
    fn builder_roundtrip() {
        let mut builder = BytesRefBuilder::new();
        builder.append_byte(b'a');
        builder.append(b"bc");
        assert_eq!(builder.as_bytes_ref().utf8_to_string_lossy(), "abc");
        assert_eq!(builder.into_bytes_ref().len(), 3);
    }
}
