//! Per-segment metadata, Lucene's `SegmentInfo`.
//!
//! A [`SegmentInfo`] describes one segment: its name, document count, whether
//! its files are packed into a compound file, the files it owns, the Lucene
//! [`Version`] that wrote it, a random id, and arbitrary codec attributes.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::Result;
use crate::store::{DataInput, DataOutput};
use crate::util::constants::{ID_LENGTH, Version};
use crate::util::string_helper::long_to_base36;

/// Codec name written into every segment-info file header.
pub const SEGMENT_INFO_CODEC: &str = "RusceneSegmentInfo";

/// On-disk version of the segment-info layout.
pub const SEGMENT_INFO_VERSION: i32 = 2;

/// Metadata for a single index segment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentInfo {
    name: String,
    max_doc: i32,
    use_compound_file: bool,
    files: BTreeSet<String>,
    attributes: BTreeMap<String, String>,
    id: [u8; ID_LENGTH],
    version: Version,
    del_gen: i64,
}

impl SegmentInfo {
    /// Creates metadata for a segment.
    ///
    /// `max_doc` is the number of documents, and `id` a random identifier that
    /// changes whenever the segment is replaced.
    pub fn new(name: impl Into<String>, max_doc: i32, id: [u8; ID_LENGTH]) -> Self {
        SegmentInfo {
            name: name.into(),
            max_doc,
            use_compound_file: false,
            files: BTreeSet::new(),
            attributes: BTreeMap::new(),
            id,
            version: Version::LATEST,
            del_gen: -1,
        }
    }

    /// The deletion generation: `-1` when nothing has been deleted.
    pub fn del_gen(&self) -> i64 {
        self.del_gen
    }

    /// Sets the deletion generation.
    pub fn set_del_gen(&mut self, del_gen: i64) {
        self.del_gen = del_gen;
    }

    /// The live docs file name, or `None` if no documents have been deleted.
    ///
    /// Follows `IndexFileNames.fileNameFromGeneration`: generation `0` omits the
    /// suffix (`<name>.liv`) and later generations use the base-36 value
    /// (`<name>_<gen36>.liv`), exactly as Lucene names the file.
    pub fn live_docs_file(&self) -> Option<String> {
        match self.del_gen {
            -1 => None,
            0 => Some(format!("{}.liv", self.name)),
            generation => Some(format!("{}_{}.liv", self.name, long_to_base36(generation))),
        }
    }

    /// The segment's name, used as the prefix of every file it owns.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The number of documents in the segment.
    pub fn max_doc(&self) -> i32 {
        self.max_doc
    }

    /// Sets the number of documents in the segment.
    pub fn set_max_doc(&mut self, max_doc: i32) {
        self.max_doc = max_doc;
    }

    /// Whether the segment's files live in a compound `.cfs` file.
    pub fn use_compound_file(&self) -> bool {
        self.use_compound_file
    }

    /// Chooses whether the segment's files are written to a compound file.
    pub fn set_use_compound_file(&mut self, use_compound_file: bool) {
        self.use_compound_file = use_compound_file;
    }

    /// The segment's random identifier.
    pub fn id(&self) -> &[u8; ID_LENGTH] {
        &self.id
    }

    /// Replaces the segment's identifier.
    pub fn set_id(&mut self, id: [u8; ID_LENGTH]) {
        self.id = id;
    }

    /// The version of Lucene that wrote (or last remapped) the segment.
    pub fn version(&self) -> Version {
        self.version
    }

    /// Sets the version that wrote the segment.
    pub fn set_version(&mut self, version: Version) {
        self.version = version;
    }

    /// The set of files the segment owns, as sorted names.
    pub fn files(&self) -> &BTreeSet<String> {
        &self.files
    }

    /// Replaces the set of files the segment owns.
    pub fn set_files(&mut self, files: BTreeSet<String>) {
        self.files = files;
    }

    /// The segment's codec attributes.
    pub fn attributes(&self) -> &BTreeMap<String, String> {
        &self.attributes
    }

    /// Looks up a codec attribute, or `None`.
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }

    /// Adds or replaces a codec attribute.
    pub fn put_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(key.into(), value.into());
    }

    /// Writes this segment's metadata, framing excluded.
    pub fn write(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_string(&self.name)?;
        out.write_int(self.max_doc)?;
        out.write_byte(self.use_compound_file as u8)?;
        out.write_bytes(&self.id)?;
        out.write_int(self.version.encode())?;
        out.write_long(self.del_gen)?;
        out.write_set_of_strings(&self.files)?;
        out.write_map_of_strings(&self.attributes)
    }

    /// Reads metadata written by [`SegmentInfo::write`].
    pub fn read(input: &mut dyn DataInput) -> Result<SegmentInfo> {
        let name = input.read_string()?;
        let max_doc = input.read_int()?;
        let use_compound_file = input.read_byte()? != 0;
        let mut id = [0u8; ID_LENGTH];
        input.read_bytes(&mut id)?;
        let version = Version::decode(input.read_int()?);
        let del_gen = input.read_long()?;
        let files = input.read_set_of_strings()?;
        let attributes = input.read_map_of_strings()?;

        Ok(SegmentInfo {
            name,
            max_doc,
            use_compound_file,
            files,
            attributes,
            id,
            version,
            del_gen,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    #[test]
    fn roundtrip_preserves_everything() {
        let mut info = SegmentInfo::new("_0", 42, [9u8; ID_LENGTH]);
        info.set_use_compound_file(true);
        info.set_version(Version::new(9, 11, 2));
        info.set_files(
            ["_0.cfs".to_string(), "_0.si".to_string()]
                .into_iter()
                .collect(),
        );
        info.put_attribute("codec", "Lucene90");

        let mut out = ByteArrayDataOutput::new();
        info.write(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let read = SegmentInfo::read(&mut input).unwrap();
        assert_eq!(read, info);
    }

    #[test]
    fn defaults_are_sensible() {
        let info = SegmentInfo::new("_1", 0, [0u8; ID_LENGTH]);
        assert!(!info.use_compound_file());
        assert!(info.files().is_empty());
        assert_eq!(info.version(), Version::LATEST);
        assert!(info.attribute("missing").is_none());
    }
}
