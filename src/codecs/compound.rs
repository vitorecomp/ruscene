//! Compound index files, Lucene's `CompoundFormat` (`.cfs` / `.cfe`).
//!
//! A compound file bundles a segment's many small files into one `.cfs` data
//! file plus a `.cfe` directory. The `.cfe` records each sub-file's name,
//! offset and length within the `.cfs`; a [`CompoundDirectory`] then serves any
//! sub-file as a slice of the data file, so a reader can open a segment with a
//! single pair of files.
//!
//! ```text
//! .cfs --> IndexHeader, sub-file bytes...
//! .cfe --> IndexHeader, VInt count, (name, offset, length)*, Footer
//! ```

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::store::{Directory, IOContext, IndexInput, IndexOutput};
use crate::util::constants::ID_LENGTH;

use super::codec_util::{check_header, write_footer, write_index_header};

/// Codec name written into every compound header.
pub const COMPOUND_CODEC: &str = "RusceneCompound";

/// On-disk version of the compound file layout.
pub const COMPOUND_VERSION: i32 = 1;

/// The data file name for `segment`.
pub fn compound_data_file_name(segment: &str) -> String {
    format!("{segment}.cfs")
}

/// The entries file name for `segment`.
pub fn compound_entries_file_name(segment: &str) -> String {
    format!("{segment}.cfe")
}

/// Bundles `files` from `directory` into a new `.cfs`/`.cfe` pair.
///
/// Every name in `files` must exist in `directory`. Returns the two created
/// file names, in `.cfs`, `.cfe` order.
pub fn write_compound_file(
    directory: &dyn Directory,
    segment: &str,
    id: &[u8],
    suffix: &str,
    files: &[String],
) -> Result<Vec<String>> {
    let data_name = compound_data_file_name(segment);
    let entries_name = compound_entries_file_name(segment);

    let mut data = directory.create_output(&data_name, IOContext::DEFAULT)?;
    write_index_header(&mut *data, COMPOUND_CODEC, COMPOUND_VERSION, id, suffix)?;

    let mut entries: Vec<(String, u64, u64)> = Vec::with_capacity(files.len());
    for name in files {
        let mut input = directory.open_input(name, IOContext::DEFAULT)?;
        let length = input.length();
        let offset = data.file_pointer();
        copy_bytes(&mut *input, &mut *data, length)?;
        entries.push((name.clone(), offset, length));
    }
    data.close()?;

    let mut meta = directory.create_output(&entries_name, IOContext::DEFAULT)?;
    write_index_header(&mut *meta, COMPOUND_CODEC, COMPOUND_VERSION, id, suffix)?;
    meta.write_vint(entries.len() as i32)?;
    for (name, offset, length) in &entries {
        meta.write_string(name)?;
        meta.write_long(*offset as i64)?;
        meta.write_long(*length as i64)?;
    }
    write_footer(&mut *meta)?;
    meta.close()?;

    Ok(vec![data_name, entries_name])
}

/// Reads the entry table from an opened `.cfe` file.
pub fn read_compound_entries(input: &mut dyn IndexInput) -> Result<BTreeMap<String, (u64, u64)>> {
    input.seek(0)?;
    check_header(input, COMPOUND_CODEC, COMPOUND_VERSION, COMPOUND_VERSION)?;

    // The index header's object id and suffix are informational here.
    let mut id = [0u8; ID_LENGTH];
    input.read_bytes(&mut id)?;
    let suffix_length = input.read_byte()? as usize;
    let mut suffix = vec![0u8; suffix_length];
    input.read_bytes(&mut suffix)?;

    let count = input.read_vint()?;
    if count < 0 {
        return Err(Error::corrupt(format!(
            "negative compound entry count: {count}"
        )));
    }
    let mut entries = BTreeMap::new();
    for _ in 0..count {
        let name = input.read_string()?;
        let offset = input.read_long()? as u64;
        let length = input.read_long()? as u64;
        entries.insert(name, (offset, length));
    }
    Ok(entries)
}

/// Copies exactly `remaining` bytes from `input` to `output`.
fn copy_bytes(
    input: &mut dyn IndexInput,
    output: &mut dyn IndexOutput,
    mut remaining: u64,
) -> Result<()> {
    let mut buffer = vec![0u8; 16 * 1024];
    while remaining > 0 {
        let chunk = remaining.min(buffer.len() as u64) as usize;
        input.read_bytes(&mut buffer[..chunk])?;
        output.write_bytes(&buffer[..chunk])?;
        remaining -= chunk as u64;
    }
    Ok(())
}

/// A read-only [`Directory`] view over a segment's compound files.
///
/// Sub-files recorded in the `.cfe` are served as slices of the `.cfs`; any
/// other name is delegated to the wrapped directory.
#[derive(Debug)]
pub struct CompoundDirectory {
    directory: Box<dyn Directory>,
    segment: String,
    entries: BTreeMap<String, (u64, u64)>,
}

impl CompoundDirectory {
    /// Opens the compound files for `segment` inside `directory`.
    pub fn open(directory: Box<dyn Directory>, segment: &str) -> Result<Self> {
        let entries_name = compound_entries_file_name(segment);
        let mut input = directory.open_input(&entries_name, IOContext::DEFAULT)?;
        let entries = read_compound_entries(&mut *input)?;
        Ok(CompoundDirectory {
            directory,
            segment: segment.to_string(),
            entries,
        })
    }

    /// The recorded sub-files, mapped to `(offset, length)` in the `.cfs`.
    pub fn entries(&self) -> &BTreeMap<String, (u64, u64)> {
        &self.entries
    }

    /// Whether `name` is bundled inside the compound file.
    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// The `.cfs` data file name.
    pub fn data_file_name(&self) -> String {
        compound_data_file_name(&self.segment)
    }

    /// The wrapped base directory.
    pub fn base(&self) -> &dyn Directory {
        &*self.directory
    }
}

impl Directory for CompoundDirectory {
    fn clone_box(&self) -> Box<dyn Directory> {
        Box::new(CompoundDirectory {
            directory: self.directory.clone_box(),
            segment: self.segment.clone(),
            entries: self.entries.clone(),
        })
    }

    fn create_output(&self, _name: &str, _context: IOContext) -> Result<Box<dyn IndexOutput>> {
        Err(Error::Other(
            "cannot write to a read-only compound directory".to_string(),
        ))
    }

    fn create_temp_output(
        &self,
        _prefix: &str,
        _suffix: &str,
        _context: IOContext,
    ) -> Result<Box<dyn IndexOutput>> {
        Err(Error::Other(
            "cannot write to a read-only compound directory".to_string(),
        ))
    }

    fn open_input(&self, name: &str, context: IOContext) -> Result<Box<dyn IndexInput>> {
        match self.entries.get(name) {
            Some(&(offset, length)) => {
                let data = self.directory.open_input(&self.data_file_name(), context)?;
                data.slice(name, offset, length)
            }
            None => self.directory.open_input(name, context),
        }
    }

    fn file_length(&self, name: &str) -> Result<u64> {
        match self.entries.get(name) {
            Some(&(_, length)) => Ok(length),
            None => self.directory.file_length(name),
        }
    }

    fn delete_file(&self, _name: &str) -> Result<()> {
        Err(Error::Other(
            "cannot delete from a read-only compound directory".to_string(),
        ))
    }

    fn file_exists(&self, name: &str) -> bool {
        self.entries.contains_key(name) || self.directory.file_exists(name)
    }

    fn list_all(&self) -> Result<Vec<String>> {
        let mut names: BTreeSet<String> = self.directory.list_all()?.into_iter().collect();
        names.extend(self.entries.keys().cloned());
        Ok(names.into_iter().collect())
    }

    fn rename(&self, _source: &str, _dest: &str) -> Result<()> {
        Err(Error::Other(
            "cannot rename in a read-only compound directory".to_string(),
        ))
    }

    fn sync(&self, _names: &[String]) -> Result<()> {
        Ok(())
    }

    fn sync_meta_data(&self) -> Result<()> {
        Ok(())
    }

    fn close(&self) -> Result<()> {
        self.directory.close()
    }
}

#[cfg(test)]
mod tests {
    use crate::store::RamDirectory;

    use super::*;

    fn write_file(directory: &RamDirectory, name: &str, bytes: &[u8]) {
        let mut out = directory
            .create_output(name, IOContext::DEFAULT)
            .expect("create output");
        out.write_bytes(bytes).expect("write");
        out.close().expect("close");
    }

    #[test]
    fn compound_roundtrip_serves_sub_files() {
        let directory = RamDirectory::new();
        write_file(&directory, "a.dat", b"hello world");
        write_file(&directory, "b.dat", b"tables");

        let id = [3u8; ID_LENGTH];
        let files = vec!["a.dat".to_string(), "b.dat".to_string()];
        let created =
            write_compound_file(&directory, "seg", &id, "", &files).expect("write compound");
        assert_eq!(created, vec!["seg.cfs".to_string(), "seg.cfe".to_string()]);
        assert!(directory.file_exists("seg.cfs"));
        assert!(directory.file_exists("seg.cfe"));

        let compound =
            CompoundDirectory::open(Box::new(directory.clone()), "seg").expect("open compound");
        assert!(compound.contains("a.dat"));
        assert!(compound.contains("b.dat"));
        assert!(!compound.contains("missing"));
        assert_eq!(compound.file_length("a.dat").unwrap(), 11);

        let mut input = compound.open_input("a.dat", IOContext::DEFAULT).unwrap();
        assert_eq!(input.length(), 11);
        let mut bytes = vec![0u8; 11];
        input.read_bytes(&mut bytes).unwrap();
        assert_eq!(&bytes, b"hello world");

        let mut input = compound.open_input("b.dat", IOContext::DEFAULT).unwrap();
        let mut bytes = vec![0u8; 6];
        input.read_bytes(&mut bytes).unwrap();
        assert_eq!(&bytes, b"tables");

        // Names outside the compound fall through to the base directory.
        assert!(compound.file_exists("seg.cfs"));
    }

    #[test]
    fn listing_includes_compound_and_base_files() {
        let directory = RamDirectory::new();
        write_file(&directory, "a.dat", b"x");
        let id = [9u8; ID_LENGTH];
        write_compound_file(&directory, "s", &id, "", &["a.dat".to_string()]).unwrap();

        let compound = CompoundDirectory::open(Box::new(directory), "s").unwrap();
        let listed = compound.list_all().unwrap();
        assert!(listed.contains(&"a.dat".to_string()));
        assert!(listed.contains(&"s.cfs".to_string()));
        assert!(listed.contains(&"s.cfe".to_string()));
    }
}
