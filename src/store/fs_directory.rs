//! A filesystem-backed [`Directory`], Lucene's `FSDirectory`.
//!
//! This is the straightforward `std::fs` implementation: every index file is a
//! file in a single directory, written through a buffered writer and read
//! through a seekable handle. Memory mapping and `NIOFS`-style optimisations
//! are deliberately left for a later milestone.

use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

use super::directory::next_temp_name;
use super::lock::FsLock;
use super::{DataInput, DataOutput, Directory, IOContext, IndexInput, IndexOutput, Lock};

/// A [`Directory`] rooted at a directory on the local filesystem.
#[derive(Debug)]
pub struct FsDirectory {
    path: PathBuf,
}

impl FsDirectory {
    /// Opens (creating if needed) the directory at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        fs::create_dir_all(&path)?;
        Ok(FsDirectory { path })
    }

    /// The directory this instance reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn file_path(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Directory for FsDirectory {
    fn clone_box(&self) -> Box<dyn Directory> {
        Box::new(FsDirectory {
            path: self.path.clone(),
        })
    }

    fn create_output(&self, name: &str, _context: IOContext) -> Result<Box<dyn IndexOutput>> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(self.file_path(name))?;
        Ok(Box::new(FsIndexOutput {
            name: name.to_string(),
            writer: BufWriter::new(file),
            position: 0,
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
        let file = File::open(self.file_path(name))?;
        let length = file.metadata()?.len();
        Ok(Box::new(FsIndexInput {
            name: name.to_string(),
            file,
            length,
            position: 0,
        }))
    }

    fn file_length(&self, name: &str) -> Result<u64> {
        Ok(fs::metadata(self.file_path(name))?.len())
    }

    fn delete_file(&self, name: &str) -> Result<()> {
        match fs::remove_file(self.file_path(name)) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    fn file_exists(&self, name: &str) -> bool {
        self.file_path(name).is_file()
    }

    fn list_all(&self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.path)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                names.push(name.to_string());
            }
        }
        names.sort();
        Ok(names)
    }

    fn rename(&self, source: &str, dest: &str) -> Result<()> {
        fs::rename(self.file_path(source), self.file_path(dest))?;
        Ok(())
    }

    fn sync(&self, names: &[String]) -> Result<()> {
        if names.is_empty() {
            for name in self.list_all()? {
                File::open(self.file_path(&name))?.sync_all()?;
            }
        } else {
            for name in names {
                File::open(self.file_path(name))?.sync_all()?;
            }
        }
        Ok(())
    }

    fn sync_meta_data(&self) -> Result<()> {
        // `std::fs` cannot fsync a directory portably; opening the directory
        // handle and syncing at least flushes on platforms that support it.
        let dir = File::open(&self.path)?;
        match dir.sync_all() {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::InvalidInput => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    fn obtain_lock(&self, name: &str) -> Result<Box<dyn Lock>> {
        let path = self.file_path(name);
        // `create_new` is atomic, so exactly one process wins the race.
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => Ok(Box::new(FsLock::new(path))),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => Err(
                Error::illegal_argument(format!("lock already held: {name}")),
            ),
            Err(err) => Err(err.into()),
        }
    }
}

struct FsIndexOutput {
    name: String,
    writer: BufWriter<File>,
    position: u64,
}

impl DataOutput for FsIndexOutput {
    fn write_byte(&mut self, byte: u8) -> Result<()> {
        self.writer.write_all(&[byte])?;
        self.position += 1;
        Ok(())
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.writer.write_all(bytes)?;
        self.position += bytes.len() as u64;
        Ok(())
    }
}

impl IndexOutput for FsIndexOutput {
    fn file_pointer(&self) -> u64 {
        self.position
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn close(&mut self) -> Result<()> {
        self.writer.flush()?;
        Ok(())
    }
}

struct FsIndexInput {
    name: String,
    file: File,
    length: u64,
    position: u64,
}

impl DataInput for FsIndexInput {
    fn read_byte(&mut self) -> Result<u8> {
        let mut byte = [0u8; 1];
        self.read_bytes(&mut byte)?;
        Ok(byte[0])
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()> {
        if self.position + buf.len() as u64 > self.length {
            return Err(Error::Eof {
                expected: buf.len(),
                offset: self.position,
            });
        }
        self.file.read_exact(buf)?;
        self.position += buf.len() as u64;
        Ok(())
    }
}

impl IndexInput for FsIndexInput {
    fn clone_box(&self) -> Box<dyn IndexInput> {
        let file = self
            .file
            .try_clone()
            .expect("cloning an open file handle should not fail");
        Box::new(FsIndexInput {
            name: self.name.clone(),
            file,
            length: self.length,
            position: self.position,
        })
    }

    fn file_pointer(&self) -> u64 {
        self.position
    }

    fn seek(&mut self, position: u64) -> Result<()> {
        if position > self.length {
            return Err(Error::illegal_argument(format!(
                "cannot seek to {position} in a {} byte file",
                self.length
            )));
        }
        self.file.seek(SeekFrom::Start(position))?;
        self.position = position;
        Ok(())
    }

    fn length(&self) -> u64 {
        self.length
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn slice(&self, description: &str, offset: u64, length: u64) -> Result<Box<dyn IndexInput>> {
        let end = offset
            .checked_add(length)
            .ok_or_else(|| Error::illegal_argument("slice offset overflows".to_string()))?;
        if end > self.length {
            return Err(Error::illegal_argument(format!(
                "slice [{offset}, {end}) exceeds file length {}",
                self.length
            )));
        }
        let mut file = self.file.try_clone()?;
        file.seek(SeekFrom::Start(offset))?;
        Ok(Box::new(FsIndexInput {
            name: description.to_string(),
            file,
            length,
            position: 0,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(next_temp_name("ruscene-fs-", ""));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_read_roundtrip() {
        let root = temp_dir();
        let dir = FsDirectory::open(&root).unwrap();
        {
            let mut out = dir.create_output("test.bin", IOContext::DEFAULT).unwrap();
            out.write_long(-7).unwrap();
            out.write_string("hello").unwrap();
            out.close().unwrap();
        }

        assert!(dir.file_exists("test.bin"));
        assert_eq!(dir.file_length("test.bin").unwrap(), 8 + 1 + 5);

        let mut input = dir.open_input("test.bin", IOContext::DEFAULT).unwrap();
        assert_eq!(input.read_long().unwrap(), -7);
        assert_eq!(input.read_string().unwrap(), "hello");

        let mut slice = input.slice("tail", 8, 6).unwrap();
        assert_eq!(slice.read_string().unwrap(), "hello");

        dir.close().unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn list_and_rename() {
        let root = temp_dir();
        let dir = FsDirectory::open(&root).unwrap();
        dir.create_output("b", IOContext::DEFAULT).unwrap();
        dir.create_output("a", IOContext::DEFAULT).unwrap();
        assert_eq!(dir.list_all().unwrap(), vec!["a", "b"]);

        dir.rename("a", "c").unwrap();
        assert!(!dir.file_exists("a"));
        assert!(dir.file_exists("c"));

        dir.delete_file("c").unwrap();
        dir.delete_file("c").unwrap(); // deleting twice is fine
        fs::remove_dir_all(&root).unwrap();
    }
}
