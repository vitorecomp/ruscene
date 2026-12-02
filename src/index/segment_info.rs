//! Per-segment metadata, Lucene's `SegmentInfo` and `.si` file.
//!
//! A [`SegmentInfo`] describes one segment: its name, document count, whether
//! its files are packed into a compound file, the files it owns, the Lucene
//! [`Version`] that wrote it and the minimum version that contributed documents,
//! its diagnostics and codec attributes, and a random id.
//!
//! The on-disk layout matches `Lucene99SegmentInfoFormat` (whose header codec is
//! `Lucene90SegmentInfo`):
//!
//! ```text
//! .si --> IndexHeader(codec, version, id)
//!         Version(major, minor, bugfix)
//!         HasMinVersion(byte), [MinVersion(major, minor, bugfix)]
//!         DocCount(int32)
//!         IsCompoundFile(int8), HasBlocks(int8)
//!         Diagnostics(map), Files(set), Attributes(map)
//!         NumSortFields(vint), SortField...
//!         Footer
//! ```
//!
//! The deletion generation is *not* part of the `.si` payload: Lucene keeps it
//! in the per-commit entry inside `segments_N`. [`SegmentInfo`] still carries it
//! as the aggregate the writer and reader pass around.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::util::constants::{ID_LENGTH, Version};
use crate::util::string_helper::{long_to_base36, random_id};

/// Codec name written into every segment-info file header.
pub const SEGMENT_INFO_CODEC: &str = "Lucene90SegmentInfo";

/// On-disk version of the segment-info layout.
pub const SEGMENT_INFO_VERSION: i32 = 0;

/// `SegmentInfo.YES`.
const YES: u8 = 1;
/// `SegmentInfo.NO`.
const NO: u8 = 0xFF;

/// Metadata for a single index segment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentInfo {
    name: String,
    max_doc: i32,
    use_compound_file: bool,
    has_blocks: bool,
    files: BTreeSet<String>,
    diagnostics: BTreeMap<String, String>,
    attributes: BTreeMap<String, String>,
    id: [u8; ID_LENGTH],
    sci_id: [u8; ID_LENGTH],
    version: Version,
    min_version: Option<Version>,
    del_gen: i64,
    del_count: i32,
}

impl SegmentInfo {
    /// Creates metadata for a segment.
    ///
    /// `max_doc` is the number of documents, and `id` a random identifier that
    /// changes whenever the segment is replaced.
    pub fn new(name: impl Into<String>, max_doc: i32, id: [u8; ID_LENGTH]) -> Self {
        let version = Version::LATEST;
        SegmentInfo {
            name: name.into(),
            max_doc,
            use_compound_file: false,
            has_blocks: false,
            files: BTreeSet::new(),
            diagnostics: BTreeMap::new(),
            attributes: BTreeMap::new(),
            id,
            sci_id: random_id(),
            version,
            min_version: Some(version),
            del_gen: -1,
            del_count: 0,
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

    /// The number of documents deleted from the segment.
    pub fn del_count(&self) -> i32 {
        self.del_count
    }

    /// Sets the number of deleted documents.
    pub fn set_del_count(&mut self, del_count: i32) {
        self.del_count = del_count;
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

    /// Replaces the segment's name.
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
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

    /// Whether the segment's documents were written as a block, guaranteeing
    /// consecutive document ids within each block.
    pub fn has_blocks(&self) -> bool {
        self.has_blocks
    }

    /// Sets whether the segment holds blocks of consecutive documents.
    pub fn set_has_blocks(&mut self, has_blocks: bool) {
        self.has_blocks = has_blocks;
    }

    /// The segment's random identifier.
    pub fn id(&self) -> &[u8; ID_LENGTH] {
        &self.id
    }

    /// Replaces the segment's identifier.
    pub fn set_id(&mut self, id: [u8; ID_LENGTH]) {
        self.id = id;
    }

    /// The per-commit identifier, `SegmentCommitInfo.getId`.
    pub fn sci_id(&self) -> &[u8; ID_LENGTH] {
        &self.sci_id
    }

    /// Replaces the per-commit identifier.
    pub fn set_sci_id(&mut self, sci_id: [u8; ID_LENGTH]) {
        self.sci_id = sci_id;
    }

    /// The version of Lucene that wrote (or last remapped) the segment.
    pub fn version(&self) -> Version {
        self.version
    }

    /// Sets the version that wrote the segment.
    pub fn set_version(&mut self, version: Version) {
        self.version = version;
    }

    /// The oldest version that contributed documents to the segment, if known.
    pub fn min_version(&self) -> Option<Version> {
        self.min_version
    }

    /// Sets the minimum contributing version.
    pub fn set_min_version(&mut self, min_version: Option<Version>) {
        self.min_version = min_version;
    }

    /// The set of files the segment owns, as sorted names.
    pub fn files(&self) -> &BTreeSet<String> {
        &self.files
    }

    /// Replaces the set of files the segment owns.
    pub fn set_files(&mut self, files: BTreeSet<String>) {
        self.files = files;
    }

    /// The writer-supplied diagnostics.
    pub fn diagnostics(&self) -> &BTreeMap<String, String> {
        &self.diagnostics
    }

    /// Adds or replaces a diagnostic entry.
    pub fn put_diagnostic(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.diagnostics.insert(key.into(), value.into());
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

    /// Writes this segment's `.si` payload (everything between the header and
    /// the footer).
    pub fn write(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_int(self.version.major)?;
        out.write_int(self.version.minor)?;
        out.write_int(self.version.bug)?;
        match self.min_version {
            Some(min_version) => {
                out.write_byte(YES)?;
                out.write_int(min_version.major)?;
                out.write_int(min_version.minor)?;
                out.write_int(min_version.bug)?;
            }
            None => out.write_byte(0)?,
        }
        out.write_int(self.max_doc)?;
        out.write_byte(if self.use_compound_file { YES } else { NO })?;
        out.write_byte(if self.has_blocks { YES } else { NO })?;
        out.write_map_of_strings(&self.diagnostics)?;
        out.write_set_of_strings(&self.files)?;
        out.write_map_of_strings(&self.attributes)?;
        // No index sort: Lucene writes a zero sort-field count.
        out.write_vint(0)
    }

    /// Reads a `.si` payload written by [`SegmentInfo::write`].
    ///
    /// The segment name and id live outside this payload (in the file header and
    /// in the `segments_N` entry); the caller fills them in afterwards.
    pub fn read(input: &mut dyn DataInput) -> Result<SegmentInfo> {
        let version = Version::new(input.read_int()?, input.read_int()?, input.read_int()?);
        let min_version = match input.read_byte()? {
            0 => None,
            1 => Some(Version::new(
                input.read_int()?,
                input.read_int()?,
                input.read_int()?,
            )),
            other => {
                return Err(Error::corrupt(format!("illegal boolean value {other}")));
            }
        };

        let max_doc = input.read_int()?;
        if max_doc < 0 {
            return Err(Error::corrupt(format!("invalid docCount: {max_doc}")));
        }
        let use_compound_file = input.read_byte()? == YES;
        let has_blocks = input.read_byte()? == YES;
        let diagnostics = input.read_map_of_strings()?;
        let files = input.read_set_of_strings()?;
        let attributes = input.read_map_of_strings()?;

        let num_sort_fields = input.read_vint()?;
        if num_sort_fields != 0 {
            return Err(Error::corrupt(format!(
                "index sort is not supported (numSortFields={num_sort_fields})"
            )));
        }

        Ok(SegmentInfo {
            name: String::new(),
            max_doc,
            use_compound_file,
            has_blocks,
            files,
            diagnostics,
            attributes,
            id: [0u8; ID_LENGTH],
            sci_id: [0u8; ID_LENGTH],
            version,
            min_version,
            del_gen: -1,
            del_count: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    /// The `.si` payload Lucene 10.6.0 writes for a segment named `_0` with id
    /// `0x10..0x1f`, three documents, no compound file, no blocks, one file and
    /// empty diagnostics/attributes. (The framing header is written separately.)
    const SI_GOLDEN: &str = "0a0000000600000000000000\
010a0000000600000000000000\
03000000\
ffff\
00\
01\
055f302e7369\
00\
00";

    #[test]
    fn body_matches_lucene() {
        let mut info = SegmentInfo::new("_0", 3, [0x10u8; ID_LENGTH]);
        for (i, byte) in info.id.iter_mut().enumerate() {
            *byte = 0x10 + i as u8;
        }
        info.set_version(Version::new(10, 6, 0));
        info.set_min_version(Some(Version::new(10, 6, 0)));
        info.set_files(["_0.si".to_string()].into_iter().collect());

        let mut out = ByteArrayDataOutput::new();
        info.write(&mut out).unwrap();
        assert_eq!(hex(out.into_bytes()), SI_GOLDEN);
    }

    #[test]
    fn roundtrip_preserves_the_payload() {
        let mut info = SegmentInfo::new("_0", 42, [9u8; ID_LENGTH]);
        info.set_use_compound_file(true);
        info.set_has_blocks(true);
        info.set_version(Version::new(10, 6, 0));
        info.set_min_version(Some(Version::new(10, 4, 0)));
        info.set_files(
            ["_0.cfs".to_string(), "_0.si".to_string()]
                .into_iter()
                .collect(),
        );
        info.put_attribute("codec", "Lucene104");
        info.put_diagnostic("source", "flush");

        let mut out = ByteArrayDataOutput::new();
        info.write(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let read = SegmentInfo::read(&mut input).unwrap();
        assert_eq!(read.version(), info.version());
        assert_eq!(read.min_version(), info.min_version());
        assert_eq!(read.max_doc(), info.max_doc());
        assert!(read.use_compound_file());
        assert!(read.has_blocks());
        assert_eq!(read.files(), info.files());
        assert_eq!(read.attributes(), info.attributes());
        assert_eq!(read.diagnostics(), info.diagnostics());
    }

    #[test]
    fn a_missing_min_version_reads_back_as_none() {
        let mut info = SegmentInfo::new("_1", 1, [0u8; ID_LENGTH]);
        info.set_min_version(None);
        let mut out = ByteArrayDataOutput::new();
        info.write(&mut out).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(SegmentInfo::read(&mut input).unwrap().min_version(), None);
    }

    #[test]
    fn defaults_are_sensible() {
        let info = SegmentInfo::new("_1", 0, [0u8; ID_LENGTH]);
        assert!(!info.use_compound_file());
        assert!(!info.has_blocks());
        assert!(info.files().is_empty());
        assert_eq!(info.version(), Version::LATEST);
        assert!(info.attribute("missing").is_none());
        assert_eq!(info.min_version(), Some(Version::LATEST));
    }

    fn hex(bytes: Vec<u8>) -> String {
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }
}
