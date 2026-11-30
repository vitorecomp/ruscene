//! An in-memory [`Directory`], Lucene's `RAMDirectory`.
//!
//! Files live as immutable byte buffers behind a shared map, so a reader can
//! hand out cheap cloneable snapshots while a writer keeps appending privately
//! and publishes the finished buffer when the output is closed.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::error::{Error, Result};

use super::directory::next_temp_name;
use super::lock::{LockRegistry, acquire_in_memory_lock};
use super::{DataInput, DataOutput, Directory, IOContext, IndexInput, IndexOutput, Lock};

type FileMap = Arc<RwLock<BTreeMap<String, Arc<Vec<u8>>>>>;

/// A [`Directory`] that keeps every file in memory.
#[derive(Clone, Debug, Default)]
pub struct RamDirectory {
    files: FileMap,
    locks: LockRegistry,
}

impl RamDirectory {
    /// Creates a new, empty directory.
    pub fn new() -> Self {
        RamDirectory::default()
    }

    fn snapshot(&self, name: &str) -> Result<Arc<Vec<u8>>> {
        self.files
            .read()
            .unwrap()
            .get(name)
            .cloned()
            .ok_or_else(|| Error::illegal_argument(format!("file does not exist: {name}")))
    }
}

impl Directory for RamDirectory {
    fn clone_box(&self) -> Box<dyn Directory> {
        Box::new(self.clone())
    }

    fn create_output(&self, name: &str, _context: IOContext) -> Result<Box<dyn IndexOutput>> {
        self.files
            .write()
            .unwrap()
            .insert(name.to_string(), Arc::new(Vec::new()));
        Ok(Box::new(RamIndexOutput {
            files: Arc::clone(&self.files),
            name: name.to_string(),
            buffer: Vec::new(),
            closed: false,
        }))
    }

    fn create_temp_output(
        &self,
        prefix: &str,
        suffix: &str,
        context: IOContext,
    ) -> Result<Box<dyn IndexOutput>> {
        self.create_output(&next_temp_name(prefix, suffix), context)
    }

    fn open_input(&self, name: &str, _context: IOContext) -> Result<Box<dyn IndexInput>> {
        let data = self.snapshot(name)?;
        let length = data.len();
        Ok(Box::new(RamIndexInput {
            name: name.to_string(),
            data,
            offset: 0,
            length,
            position: 0,
        }))
    }

    fn file_length(&self, name: &str) -> Result<u64> {
        Ok(self.snapshot(name)?.len() as u64)
    }

    fn delete_file(&self, name: &str) -> Result<()> {
        self.files.write().unwrap().remove(name);
        Ok(())
    }

    fn file_exists(&self, name: &str) -> bool {
        self.files.read().unwrap().contains_key(name)
    }

    fn list_all(&self) -> Result<Vec<String>> {
        // BTreeMap keeps the keys sorted, which is what Lucene's listAll promises.
        Ok(self.files.read().unwrap().keys().cloned().collect())
    }

    fn rename(&self, source: &str, dest: &str) -> Result<()> {
        let mut files = self.files.write().unwrap();
        let data = files
            .remove(source)
            .ok_or_else(|| Error::illegal_argument(format!("file does not exist: {source}")))?;
        files.insert(dest.to_string(), data);
        Ok(())
    }

    fn sync(&self, _names: &[String]) -> Result<()> {
        Ok(())
    }

    fn sync_meta_data(&self) -> Result<()> {
        Ok(())
    }

    fn obtain_lock(&self, name: &str) -> Result<Box<dyn Lock>> {
        acquire_in_memory_lock(&self.locks, name)
    }
}

/// A write buffer published to the directory when closed.
struct RamIndexOutput {
    files: FileMap,
    name: String,
    buffer: Vec<u8>,
    closed: bool,
}

impl RamIndexOutput {
    fn publish(&mut self) {
        if self.closed {
            return;
        }
        self.files.write().unwrap().insert(
            self.name.clone(),
            Arc::new(std::mem::take(&mut self.buffer)),
        );
        self.closed = true;
    }
}

impl Drop for RamIndexOutput {
    fn drop(&mut self) {
        // Best effort: `Directory` users are expected to call `close`, but never
        // silently lose the bytes if they forget.
        self.publish();
    }
}

impl DataOutput for RamIndexOutput {
    fn write_byte(&mut self, byte: u8) -> Result<()> {
        self.buffer.push(byte);
        Ok(())
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.buffer.extend_from_slice(bytes);
        Ok(())
    }
}

impl IndexOutput for RamIndexOutput {
    fn file_pointer(&self) -> u64 {
        self.buffer.len() as u64
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn close(&mut self) -> Result<()> {
        self.publish();
        Ok(())
    }
}

/// A read view over a directory snapshot.
struct RamIndexInput {
    name: String,
    data: Arc<Vec<u8>>,
    offset: usize,
    length: usize,
    position: usize,
}

impl RamIndexInput {
    fn ensure_available(&self, requested: usize) -> Result<usize> {
        let remaining = self.length - self.position;
        if requested > remaining {
            return Err(Error::Eof {
                expected: requested,
                offset: (self.offset + self.position) as u64,
            });
        }
        Ok(self.offset + self.position)
    }
}

impl DataInput for RamIndexInput {
    fn read_byte(&mut self) -> Result<u8> {
        let start = self.ensure_available(1)?;
        let byte = self.data[start];
        self.position += 1;
        Ok(byte)
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()> {
        let start = self.ensure_available(buf.len())?;
        buf.copy_from_slice(&self.data[start..start + buf.len()]);
        self.position += buf.len();
        Ok(())
    }
}

impl IndexInput for RamIndexInput {
    fn clone_box(&self) -> Box<dyn IndexInput> {
        Box::new(RamIndexInput {
            name: self.name.clone(),
            data: Arc::clone(&self.data),
            offset: self.offset,
            length: self.length,
            position: self.position,
        })
    }

    fn file_pointer(&self) -> u64 {
        self.position as u64
    }

    fn seek(&mut self, position: u64) -> Result<()> {
        if position > self.length as u64 {
            return Err(Error::illegal_argument(format!(
                "cannot seek to {position} in a {} byte slice",
                self.length
            )));
        }
        self.position = position as usize;
        Ok(())
    }

    fn length(&self) -> u64 {
        self.length as u64
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn slice(&self, description: &str, offset: u64, length: u64) -> Result<Box<dyn IndexInput>> {
        let end = offset
            .checked_add(length)
            .ok_or_else(|| Error::illegal_argument("slice offset overflows".to_string()))?;
        if end > self.length as u64 {
            return Err(Error::illegal_argument(format!(
                "slice [{offset}, {end}) exceeds slice length {}",
                self.length
            )));
        }
        Ok(Box::new(RamIndexInput {
            name: description.to_string(),
            data: Arc::clone(&self.data),
            offset: self.offset + offset as usize,
            length: length as usize,
            position: 0,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_roundtrip() {
        let dir = RamDirectory::new();
        {
            let mut out = dir.create_output("test.bin", IOContext::DEFAULT).unwrap();
            out.write_int(0x0102_0304).unwrap();
            out.write_string("ruscene").unwrap();
            out.close().unwrap();
        }

        assert!(dir.file_exists("test.bin"));
        assert_eq!(dir.file_length("test.bin").unwrap(), 4 + 1 + 7);

        let mut input = dir.open_input("test.bin", IOContext::DEFAULT).unwrap();
        assert_eq!(input.read_int().unwrap(), 0x0102_0304);
        assert_eq!(input.read_string().unwrap(), "ruscene");
    }

    #[test]
    fn list_is_sorted_and_delete_removes() {
        let dir = RamDirectory::new();
        for name in ["b", "a", "c"] {
            dir.create_output(name, IOContext::DEFAULT).unwrap();
        }
        assert_eq!(dir.list_all().unwrap(), vec!["a", "b", "c"]);

        dir.delete_file("b").unwrap();
        assert!(!dir.file_exists("b"));
        assert_eq!(dir.list_all().unwrap(), vec!["a", "c"]);
    }

    #[test]
    fn slices_share_the_underlying_buffer() {
        let dir = RamDirectory::new();
        {
            let mut out = dir.create_output("nums", IOContext::DEFAULT).unwrap();
            out.write_bytes(&[10, 20, 30, 40, 50]).unwrap();
            out.close().unwrap();
        }

        let input = dir.open_input("nums", IOContext::DEFAULT).unwrap();
        let mut slice = input.slice("middle", 1, 3).unwrap();
        assert_eq!(slice.length(), 3);
        assert_eq!(slice.read_byte().unwrap(), 20);
        slice.seek(2).unwrap();
        assert_eq!(slice.read_byte().unwrap(), 40);
        assert!(slice.read_byte().is_err());
    }

    #[test]
    fn rename_moves_contents() {
        let dir = RamDirectory::new();
        {
            let mut out = dir.create_output("old", IOContext::DEFAULT).unwrap();
            out.write_int(99).unwrap();
            out.close().unwrap();
        }
        dir.rename("old", "new").unwrap();
        assert!(!dir.file_exists("old"));
        assert!(dir.file_exists("new"));
        let mut input = dir.open_input("new", IOContext::DEFAULT).unwrap();
        assert_eq!(input.read_int().unwrap(), 99);
    }
}
