//! The commit point: the list of live segments, Lucene's `SegmentInfos`.
//!
//! Every commit writes a new `segments_N` file describing which segments make
//! up the index, plus a handful of counters and arbitrary user data. It is the
//! single source of truth a reader consults when opening an index.

use std::collections::BTreeMap;

use crate::codecs::{check_footer, check_header, write_footer, write_header};
use crate::error::{Error, Result};
use crate::store::{
    ChecksumIndexInput, ChecksumIndexOutput, DataInput, DataOutput, Directory, IOContext,
    IndexOutput,
};
use crate::util::constants::ID_LENGTH;

use super::SegmentInfo;

/// Codec name written into every `segments_N` header.
pub const SEGMENTS_CODEC: &str = "RusceneSegments";

/// On-disk version of the segments file layout.
pub const SEGMENTS_VERSION: i32 = 1;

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
        out.write_long(self.version)?;
        out.write_long(self.counter)?;
        out.write_long(self.generation)?;
        out.write_vint(self.segments.len() as i32)?;
        for segment in &self.segments {
            segment.write(out)?;
        }
        out.write_map_of_strings(&self.user_data)
    }

    /// Reads a payload written by [`SegmentInfos::write_payload`].
    fn read_payload(input: &mut dyn DataInput) -> Result<SegmentInfos> {
        let version = input.read_long()?;
        let counter = input.read_long()?;
        let generation = input.read_long()?;
        let count = input.read_vint()?;
        if count < 0 {
            return Err(Error::corrupt(format!("negative segment count: {count}")));
        }
        let mut segments = Vec::with_capacity(count as usize);
        for _ in 0..count {
            segments.push(SegmentInfo::read(input)?);
        }
        let user_data = input.read_map_of_strings()?;

        Ok(SegmentInfos {
            version,
            counter,
            generation,
            id: [0u8; ID_LENGTH],
            segments,
            user_data,
        })
    }

    /// Writes the commit to `directory` under `name`, with header and footer.
    pub fn write(&self, directory: &dyn Directory, name: &str) -> Result<()> {
        let mut output =
            ChecksumIndexOutput::new(directory.create_output(name, IOContext::DEFAULT)?);
        write_header(&mut output, SEGMENTS_CODEC, SEGMENTS_VERSION)?;
        output.write_bytes(&self.id)?;
        self.write_payload(&mut output)?;
        write_footer(&mut output)?;
        output.close()
    }

    /// Reads the commit written by [`SegmentInfos::write`].
    pub fn read(directory: &dyn Directory, name: &str) -> Result<SegmentInfos> {
        let mut input = ChecksumIndexInput::new(directory.open_input(name, IOContext::DEFAULT)?);
        check_header(
            &mut input,
            SEGMENTS_CODEC,
            SEGMENTS_VERSION,
            SEGMENTS_VERSION,
        )?;
        let mut id = [0u8; ID_LENGTH];
        input.read_bytes(&mut id)?;
        let mut infos = SegmentInfos::read_payload(&mut input)?;
        infos.id = id;
        check_footer(&mut input)?;
        Ok(infos)
    }

    /// Writes the commit to the canonical `segments_{generation}` file.
    pub fn write_commit(&self, directory: &dyn Directory) -> Result<()> {
        self.write(directory, &segments_file_name(self.generation))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::store::RamDirectory;

    use super::*;

    fn sample() -> SegmentInfos {
        let mut infos = SegmentInfos::new();
        infos.set_version(7);
        infos.set_counter(3);
        infos.set_generation(2);
        infos.set_id([0x42u8; ID_LENGTH]);
        infos.put_user_data("author", "vitor");

        let mut first = SegmentInfo::new("_0", 10, [1u8; ID_LENGTH]);
        first.set_files(["_0.cfs".to_string()].into_iter().collect::<BTreeSet<_>>());
        infos.add(first).unwrap();

        let mut second = SegmentInfo::new("_1", 20, [2u8; ID_LENGTH]);
        second.set_use_compound_file(true);
        infos.add(second).unwrap();

        infos
    }

    #[test]
    fn framed_roundtrip_preserves_everything() {
        let directory = RamDirectory::new();
        let infos = sample();
        infos.write(&directory, "segments_2").unwrap();

        let read = SegmentInfos::read(&directory, "segments_2").unwrap();
        assert_eq!(read, infos);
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
        let infos = SegmentInfos::new();
        infos.write(&directory, "segments_1").unwrap();
        let read = SegmentInfos::read(&directory, "segments_1").unwrap();
        assert!(read.is_empty());
        assert_eq!(read, infos);
    }
}
