//! The commit point: the list of live segments, Lucene's `SegmentInfos`.
//!
//! Every commit writes a new `segments_N` file describing which segments make
//! up the index, plus a handful of counters and arbitrary user data. It is the
//! single source of truth a reader consults when opening an index.
//!
//! The on-disk layout matches `SegmentInfos` (codec `segments`, format version
//! `VERSION_10_6` = 11):
//!
//! ```text
//! segments_N --> IndexHeader("segments", version, id, base36(generation))
//!                LuceneVersion(vints), IndexCreatedVersionMajor(vint)
//!                Version(int64), Counter(vlong), SegCount(int32),
//!                [MinSegmentVersion(vints)]
//!                per segment: Name, ID, Codec, DelGen, DelCount,
//!                             FieldInfosGen, DocValuesGen, SoftDelCount,
//!                             SciID, FieldInfosFiles, DvUpdates, Overlays
//!                CommitUserData(map)
//!                Footer
//! ```
//!
//! Each segment's `SegmentInfo` payload (document count, files, attributes, …)
//! lives in its own `<name>.si` file, which [`SegmentInfos::read`] loads while
//! parsing the commit, exactly as Lucene's `parseSegmentInfos` does.

use std::collections::BTreeMap;

use crate::codecs::Lucene104Codec;
use crate::codecs::codec_util::{check_index_header, check_index_header_suffix};
use crate::codecs::{check_footer, check_header, write_footer, write_index_header};
use crate::error::{Error, Result};
use crate::index::segment_info::{SEGMENT_INFO_CODEC, SEGMENT_INFO_VERSION, SegmentInfo};
use crate::store::{
    ChecksumIndexInput, ChecksumIndexOutput, DataInput, DataOutput, Directory, IOContext,
    IndexOutput,
};
use crate::util::constants::{ID_LENGTH, Version};
use crate::util::string_helper::long_to_base36;

/// Codec name written into every `segments_N` header.
pub const SEGMENTS_CODEC: &str = "segments";

/// On-disk version of the segments file layout.
///
/// Matches `SegmentInfos.VERSION_10_6` (the current format in Lucene 10.6).
pub const SEGMENTS_VERSION: i32 = 11;

/// Lucene major version that created the index.
const INDEX_CREATED_VERSION_MAJOR: i32 = 10;

/// The canonical file name for commit generation `generation`.
pub fn segments_file_name(generation: i64) -> String {
    format!("segments_{generation}")
}

/// Finds the highest-generation `segments_N` file in `directory`, if any.
pub fn find_latest_segments_file(directory: &dyn Directory) -> Result<Option<String>> {
    let mut latest: Option<(i64, String)> = None;
    for name in directory.list_all()? {
        if let Some(rest) = name.strip_prefix("segments_")
            && let Ok(generation) = rest.parse::<i64>()
            && latest.as_ref().is_none_or(|(best, _)| generation > *best)
        {
            latest = Some((generation, name));
        }
    }
    Ok(latest.map(|(_, name)| name))
}

/// Reads the latest commit in `directory`, if the index has one.
pub fn read_latest(directory: &dyn Directory) -> Result<Option<SegmentInfos>> {
    match find_latest_segments_file(directory)? {
        Some(name) => Ok(Some(SegmentInfos::read(directory, &name)?)),
        None => Ok(None),
    }
}

/// Every `segments_N` file name in `directory`.
pub fn find_all_segments_files(directory: &dyn Directory) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for name in directory.list_all()? {
        if let Some(rest) = name.strip_prefix("segments_")
            && rest.parse::<i64>().is_ok()
        {
            names.push(name);
        }
    }
    Ok(names)
}

/// Every `segments_N` file name in `directory`, oldest generation first.
///
/// Directory listings are lexicographic, so `segments_10` would precede
/// `segments_9`; this sorts by the parsed generation instead.
pub fn sorted_segments_files(directory: &dyn Directory) -> Result<Vec<String>> {
    let mut files: Vec<(i64, String)> = find_all_segments_files(directory)?
        .into_iter()
        .map(|name| {
            let generation = name
                .strip_prefix("segments_")
                .and_then(|rest| rest.parse::<i64>().ok())
                .unwrap_or(0);
            (generation, name)
        })
        .collect();
    files.sort_by_key(|(generation, _)| *generation);
    Ok(files.into_iter().map(|(_, name)| name).collect())
}

/// The set of segments that make up a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentInfos {
    version: i64,
    counter: i64,
    generation: i64,
    id: [u8; ID_LENGTH],
    index_created_version_major: i32,
    segments: Vec<SegmentInfo>,
    user_data: BTreeMap<String, String>,
}

impl Default for SegmentInfos {
    fn default() -> Self {
        SegmentInfos::new()
    }
}

impl SegmentInfos {
    /// Creates an empty commit with version and counter `0`.
    pub fn new() -> Self {
        SegmentInfos {
            version: 0,
            counter: 0,
            generation: 0,
            id: [0u8; ID_LENGTH],
            index_created_version_major: INDEX_CREATED_VERSION_MAJOR,
            segments: Vec::new(),
            user_data: BTreeMap::new(),
        }
    }

    /// The index version this commit belongs to.
    pub fn version(&self) -> i64 {
        self.version
    }

    /// Sets the index version.
    pub fn set_version(&mut self, version: i64) {
        self.version = version;
    }

    /// The next segment counter to hand out.
    pub fn counter(&self) -> i64 {
        self.counter
    }

    /// Sets the segment counter.
    pub fn set_counter(&mut self, counter: i64) {
        self.counter = counter;
    }

    /// The generation of this commit (the `N` in `segments_N`).
    pub fn generation(&self) -> i64 {
        self.generation
    }

    /// Sets the commit generation.
    pub fn set_generation(&mut self, generation: i64) {
        self.generation = generation;
    }

    /// The Lucene major version that created the index.
    pub fn index_created_version_major(&self) -> i32 {
        self.index_created_version_major
    }

    /// Sets the Lucene major version that created the index.
    pub fn set_index_created_version_major(&mut self, major: i32) {
        self.index_created_version_major = major;
    }

    /// The commit's random identifier.
    pub fn id(&self) -> &[u8; ID_LENGTH] {
        &self.id
    }

    /// Sets the commit's random identifier.
    pub fn set_id(&mut self, id: [u8; ID_LENGTH]) {
        self.id = id;
    }

    /// The segments in this commit, in insertion order.
    pub fn segments(&self) -> &[SegmentInfo] {
        &self.segments
    }

    /// Appends a segment.
    pub fn add(&mut self, segment: SegmentInfo) -> Result<()> {
        if self
            .segments
            .iter()
            .any(|existing| existing.name() == segment.name())
        {
            return Err(Error::illegal_argument(format!(
                "duplicate segment name \"{}\"",
                segment.name()
            )));
        }
        self.segments.push(segment);
        Ok(())
    }

    /// The number of segments.
    pub fn size(&self) -> usize {
        self.segments.len()
    }

    /// Whether there are no segments.
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// The user data attached to this commit.
    pub fn user_data(&self) -> &BTreeMap<String, String> {
        &self.user_data
    }

    /// Adds or replaces a user data entry.
    pub fn put_user_data(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.user_data.insert(key.into(), value.into());
    }

    /// Writes the payload (everything between the header and the footer).
    fn write_payload(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vint(Version::LATEST.major)?;
        out.write_vint(Version::LATEST.minor)?;
        out.write_vint(Version::LATEST.bug)?;
        out.write_vint(self.index_created_version_major)?;

        out.write_be_long(self.version)?;
        out.write_vlong(self.counter)?;
        out.write_be_int(self.segments.len() as i32)?;

        if let Some(min_version) = self
            .segments
            .iter()
            .map(SegmentInfo::version)
            .min_by_key(|version| version.encode())
        {
            out.write_vint(min_version.major)?;
            out.write_vint(min_version.minor)?;
            out.write_vint(min_version.bug)?;
        }

        for segment in &self.segments {
            out.write_string(segment.name())?;
            out.write_bytes(segment.id())?;
            out.write_string(Lucene104Codec::NAME)?;
            out.write_be_long(segment.del_gen())?;
            out.write_be_int(segment.del_count())?;
            // No field-infos or doc-values updates: Lucene's "never" generations.
            out.write_be_long(-1)?;
            out.write_be_long(-1)?;
            out.write_be_int(0)?;
            out.write_byte(1)?;
            out.write_bytes(segment.sci_id())?;
            out.write_set_of_strings(&Default::default())?;
            out.write_be_int(0)?;
            out.write_be_int(0)?;
        }
        out.write_map_of_strings(&self.user_data)
    }

    /// Reads a payload written by [`SegmentInfos::write_payload`], then loads
    /// each segment's `.si` file to fill in its document count and attributes.
    fn read_payload(input: &mut dyn DataInput, directory: &dyn Directory) -> Result<SegmentInfos> {
        let lucene_version =
            Version::new(input.read_vint()?, input.read_vint()?, input.read_vint()?);
        let index_created_version_major = input.read_vint()?;
        if lucene_version.major < index_created_version_major {
            return Err(Error::corrupt(format!(
                "creation version {index_created_version_major}.x can't be greater than the \
                 version that wrote the segment infos: {lucene_version:?}"
            )));
        }

        let version = input.read_be_long()?;
        let counter = input.read_vlong()?;
        let count = input.read_be_int()?;
        if count < 0 {
            return Err(Error::corrupt(format!("negative segment count: {count}")));
        }
        if count > 0 {
            // The minimum segment version; ruscene recomputes it when writing.
            let _ = Version::new(input.read_vint()?, input.read_vint()?, input.read_vint()?);
        }

        let mut segments = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let name = input.read_string()?;
            let mut id = [0u8; ID_LENGTH];
            input.read_bytes(&mut id)?;
            let _codec = input.read_string()?;

            let mut segment = SegmentInfo::read_si(directory, &name, &id)?;

            segment.set_del_gen(input.read_be_long()?);
            let del_count = input.read_be_int()?;
            if del_count < 0 || del_count > segment.max_doc() {
                return Err(Error::corrupt(format!(
                    "invalid deletion count: {del_count} vs maxDoc={}",
                    segment.max_doc()
                )));
            }
            segment.set_del_count(del_count);
            let _field_infos_gen = input.read_be_long()?;
            let _doc_values_gen = input.read_be_long()?;
            let soft_del_count = input.read_be_int()?;
            if soft_del_count < 0 || soft_del_count + del_count > segment.max_doc() {
                return Err(Error::corrupt(format!(
                    "invalid deletion count: {soft_del_count} vs maxDoc={}",
                    segment.max_doc()
                )));
            }
            match input.read_byte()? {
                1 => {
                    let mut sci_id = [0u8; ID_LENGTH];
                    input.read_bytes(&mut sci_id)?;
                    segment.set_sci_id(sci_id);
                }
                0 => {}
                other => {
                    return Err(Error::corrupt(format!(
                        "invalid SegmentCommitInfo ID marker: {other}"
                    )));
                }
            }
            let _field_infos_files = input.read_set_of_strings()?;
            let dv_updates = input.read_be_int()?;
            for _ in 0..dv_updates {
                let _field = input.read_be_int()?;
                let _files = input.read_set_of_strings()?;
            }
            let overlays = input.read_be_int()?;
            for _ in 0..overlays {
                let _field = input.read_be_int()?;
                let _base_gen = input.read_be_long()?;
                let deltas = input.read_be_int()?;
                for _ in 0..deltas {
                    let _ = input.read_be_long()?;
                }
            }
            segments.push(segment);
        }
        let user_data = input.read_map_of_strings()?;

        Ok(SegmentInfos {
            version,
            counter,
            generation: 0,
            id: [0u8; ID_LENGTH],
            index_created_version_major,
            segments,
            user_data,
        })
    }

    /// Writes the commit to `directory` under `name`, with header and footer.
    pub fn write(&self, directory: &dyn Directory, name: &str) -> Result<()> {
        let mut output =
            ChecksumIndexOutput::new(directory.create_output(name, IOContext::DEFAULT)?);
        write_index_header(
            &mut output,
            SEGMENTS_CODEC,
            SEGMENTS_VERSION,
            &self.id,
            &long_to_base36(self.generation),
        )?;
        self.write_payload(&mut output)?;
        write_footer(&mut output)?;
        output.close()
    }

    /// Reads the commit written by [`SegmentInfos::write`].
    pub fn read(directory: &dyn Directory, name: &str) -> Result<SegmentInfos> {
        let generation = name
            .strip_prefix("segments_")
            .and_then(|rest| rest.parse::<i64>().ok())
            .unwrap_or(0);
        let mut input = ChecksumIndexInput::new(directory.open_input(name, IOContext::DEFAULT)?);
        check_header(
            &mut input,
            SEGMENTS_CODEC,
            SEGMENTS_VERSION,
            SEGMENTS_VERSION,
        )?;
        let mut id = [0u8; ID_LENGTH];
        input.read_bytes(&mut id)?;
        check_index_header_suffix(&mut input, &long_to_base36(generation))?;

        let mut infos = SegmentInfos::read_payload(&mut input, directory)?;
        infos.id = id;
        infos.generation = generation;
        check_footer(&mut input)?;
        Ok(infos)
    }

    /// Writes the commit to the canonical `segments_{generation}` file.
    pub fn write_commit(&self, directory: &dyn Directory) -> Result<()> {
        self.write(directory, &segments_file_name(self.generation))
    }
}

impl SegmentInfo {
    /// Reads a segment's `<name>.si` file and returns its metadata.
    fn read_si(directory: &dyn Directory, name: &str, id: &[u8; ID_LENGTH]) -> Result<SegmentInfo> {
        let file = format!("{name}.si");
        let mut input = ChecksumIndexInput::new(directory.open_input(&file, IOContext::DEFAULT)?);
        check_index_header(
            &mut input,
            SEGMENT_INFO_CODEC,
            SEGMENT_INFO_VERSION,
            SEGMENT_INFO_VERSION,
            id,
            "",
        )?;
        let mut segment = SegmentInfo::read(&mut input)?;
        check_footer(&mut input)?;
        segment.set_name(name);
        segment.set_id(*id);
        Ok(segment)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::store::RamDirectory;

    use super::*;

    fn sample() -> SegmentInfos {
        let mut infos = SegmentInfos::new();
        infos.set_version(4);
        infos.set_counter(1);
        infos.set_generation(1);
        infos.put_user_data("author", "vitor");

        let mut first = SegmentInfo::new("_0", 10, [1u8; ID_LENGTH]);
        first.set_version(Version::new(10, 6, 0));
        first.set_min_version(Some(Version::new(10, 6, 0)));
        first.set_files(["_0.cfs".to_string()].into_iter().collect::<BTreeSet<_>>());
        infos.add(first).unwrap();

        let mut second = SegmentInfo::new("_1", 20, [2u8; ID_LENGTH]);
        second.set_version(Version::new(10, 6, 0));
        second.set_min_version(Some(Version::new(10, 6, 0)));
        second.set_use_compound_file(true);
        infos.add(second).unwrap();

        infos
    }

    /// Writes every segment's `.si` file so the commit can be read back.
    fn write_segment_infos(directory: &RamDirectory, infos: &SegmentInfos) {
        for segment in infos.segments() {
            let file = format!("{}.si", segment.name());
            let mut output = ChecksumIndexOutput::new(
                directory.create_output(&file, IOContext::DEFAULT).unwrap(),
            );
            crate::codecs::write_index_header(
                &mut output,
                SEGMENT_INFO_CODEC,
                SEGMENT_INFO_VERSION,
                segment.id(),
                "",
            )
            .unwrap();
            segment.write(&mut output).unwrap();
            crate::codecs::write_footer(&mut output).unwrap();
            output.close().unwrap();
        }
    }

    #[test]
    fn framed_roundtrip_preserves_everything() {
        let directory = RamDirectory::new();
        let infos = sample();
        write_segment_infos(&directory, &infos);
        infos.write(&directory, "segments_1").unwrap();

        let read = SegmentInfos::read(&directory, "segments_1").unwrap();
        assert_eq!(read.version(), infos.version());
        assert_eq!(read.counter(), infos.counter());
        assert_eq!(read.generation(), 1);
        assert_eq!(read.user_data(), infos.user_data());
        assert_eq!(read.segments().len(), 2);
        assert_eq!(read.segments()[0].max_doc(), 10);
        assert_eq!(read.segments()[0].files(), infos.segments()[0].files());
        assert_eq!(read.segments()[1].name(), "_1");
        assert_eq!(read.segments()[1].sci_id(), infos.segments()[1].sci_id());
    }

    #[test]
    fn duplicate_segment_names_are_rejected() {
        let mut infos = SegmentInfos::new();
        infos
            .add(SegmentInfo::new("_0", 1, [0u8; ID_LENGTH]))
            .unwrap();
        assert!(
            infos
                .add(SegmentInfo::new("_0", 1, [0u8; ID_LENGTH]))
                .is_err()
        );
    }

    #[test]
    fn empty_commit_roundtrips() {
        let directory = RamDirectory::new();
        let mut infos = SegmentInfos::new();
        infos.set_generation(1);
        infos.write(&directory, "segments_1").unwrap();
        let read = SegmentInfos::read(&directory, "segments_1").unwrap();
        assert!(read.is_empty());
        assert_eq!(read.user_data(), infos.user_data());
    }

    /// The `segments_N` Lucene 10.6.0 writes for one segment, with the random
    /// commit id masked out (the segment and commit-info ids are fixed by the
    /// oracle, see `tools/index/SegmentInfoOracle.java`).
    const SEGMENTS_GOLDEN: &str = "3fd76c17087365676d656e74730000000b\
00000000000000000000000000000000\
0131\
0a0600\
0a\
0000000000000004\
01\
00000001\
0a0600\
025f30\
101112131415161718191a1b1c1d1e1f\
094c7563656e65313034\
ffffffffffffffff\
00000000\
ffffffffffffffff\
ffffffffffffffff\
00000000\
01\
202122232425262728292a2b2c2d2e2f\
00\
00000000\
00000000\
00\
c02893e80000000000000000562ea91c";

    #[test]
    fn commit_matches_lucene() {
        let directory = RamDirectory::new();
        let mut infos = SegmentInfos::new();
        infos.set_version(4);
        infos.set_counter(1);
        infos.set_generation(1);
        infos.set_id([0u8; ID_LENGTH]);

        let mut segment = SegmentInfo::new("_0", 3, [0x10u8; ID_LENGTH]);
        let mut id = [0u8; ID_LENGTH];
        for (i, byte) in id.iter_mut().enumerate() {
            *byte = 0x10 + i as u8;
        }
        segment.set_id(id);
        let mut sci_id = [0u8; ID_LENGTH];
        for (i, byte) in sci_id.iter_mut().enumerate() {
            *byte = 0x20 + i as u8;
        }
        segment.set_sci_id(sci_id);
        segment.set_version(Version::new(10, 6, 0));
        segment.set_min_version(Some(Version::new(10, 6, 0)));
        infos.add(segment).unwrap();

        infos.write(&directory, "segments_1").unwrap();
        let bytes = read_file(&directory, "segments_1");
        let golden = decode(SEGMENTS_GOLDEN);
        assert_eq!(bytes.len(), golden.len());
        // The commit id is random inside Lucene's writer, so the footer CRC
        // (which covers it) can't match a golden; compare the layout up to it.
        assert_eq!(
            hex(&bytes[..bytes.len() - 8]),
            hex(&golden[..golden.len() - 8])
        );
        assert_eq!(
            &bytes[bytes.len() - 16..bytes.len() - 8],
            &golden[golden.len() - 16..golden.len() - 8]
        );
    }

    fn read_file(directory: &RamDirectory, name: &str) -> Vec<u8> {
        let mut input = directory.open_input(name, IOContext::DEFAULT).unwrap();
        let mut bytes = vec![0u8; input.length() as usize];
        input.read_bytes(&mut bytes).unwrap();
        bytes
    }

    fn decode(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    fn hex(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }
}
