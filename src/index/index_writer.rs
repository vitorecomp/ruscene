//! Writing documents into a [`Directory`], Lucene's `IndexWriter`.
//!
//! On [`commit`](IndexWriter::commit) the buffered documents are flushed as a
//! new segment: its field infos (`.fnm`), postings (`.pst`), norms (`.nrm`),
//! stored fields (`.stf`) and segment info (`.si`) are written, and a fresh
//! `segments_N` commit point lists every live segment.
//! [`IndexWriter::force_merge`] rewrites the whole index as a single segment.

use std::collections::BTreeSet;

use crate::codecs::{
    POSTINGS_CODEC, POSTINGS_VERSION, norms, postings, stored_fields, write_footer,
    write_index_header,
};
use crate::document::Document;
use crate::error::Result;
use crate::store::{ChecksumIndexOutput, DataOutput, Directory, IOContext, IndexOutput};
use crate::util::constants::{ID_LENGTH, Version};
use crate::util::string_helper::random_id;

use super::field_infos::{FIELD_INFOS_CODEC, FIELD_INFOS_VERSION};
use super::index_config::IndexWriterConfig;
use super::merge::merge_segments;
use super::segment_info::{SEGMENT_INFO_CODEC, SEGMENT_INFO_VERSION};
use super::segment_infos::{SegmentInfos, read_latest};
use super::{IndexReader, SegmentData, SegmentInfo, SegmentWriter};

/// Adds documents to an index and makes them searchable on commit.
pub struct IndexWriter {
    /// The configuration this writer was created with.
    pub config: IndexWriterConfig,
    /// The directory the index is written to.
    pub directory: Box<dyn Directory>,
    buffer: SegmentWriter,
}

impl IndexWriter {
    /// Creates a writer that stores its index in `directory`.
    pub fn new(config: IndexWriterConfig, directory: Box<dyn Directory>) -> Self {
        IndexWriter {
            config,
            directory,
            buffer: SegmentWriter::new(),
        }
    }

    /// Buffers a document for indexing.
    pub fn add_document(&mut self, document: Document) -> Result<()> {
        self.buffer.add_document(&document)
    }

    /// The number of documents buffered but not yet committed.
    pub fn buffered_documents(&self) -> i32 {
        self.buffer.doc_count()
    }

    /// Flushes buffered changes and makes them visible to readers.
    ///
    /// When there is nothing buffered this is a no-op, except that an empty
    /// commit is written if the index does not have one yet.
    pub fn commit(&mut self) -> Result<()> {
        if self.buffer.is_empty() {
            if read_latest(&*self.directory)?.is_none() {
                let mut infos = SegmentInfos::new();
                infos.set_id(random_id());
                infos.write_commit(&*self.directory)?;
            }
            return Ok(());
        }

        let mut infos = read_latest(&*self.directory)?.unwrap_or_default();
        let counter = infos.counter();
        let name = format!("_{counter}");

        let data = self.buffer.take()?;
        let segment = self.write_segment(&name, &data)?;

        infos.add(segment)?;
        infos.set_counter(counter + 1);
        infos.set_generation(infos.generation() + 1);
        infos.set_version(infos.version() + 1);
        infos.set_id(random_id());
        infos.write_commit(&*self.directory)
    }

    /// Merges every segment into a single one, discarding the originals.
    ///
    /// Buffered documents are committed first. If the index already has at most
    /// one segment this is a no-op.
    pub fn force_merge(&mut self) -> Result<()> {
        self.commit()?;

        let previous = read_latest(&*self.directory)?.unwrap_or_default();
        if previous.size() <= 1 {
            return Ok(());
        }

        let reader = IndexReader::open(self.directory.clone_box())?;
        let data = merge_segments(&reader)?;

        let old_files: Vec<String> = previous
            .segments()
            .iter()
            .flat_map(|segment| segment.files().iter().cloned())
            .collect();
        let old_commits = super::segment_infos::find_all_segments_files(&*self.directory)?;

        let counter = previous.counter();
        let name = format!("_{counter}");
        let segment = self.write_segment(&name, &data)?;

        let mut infos = SegmentInfos::new();
        infos.set_version(previous.version() + 1);
        infos.set_counter(counter + 1);
        infos.set_generation(previous.generation() + 1);
        infos.set_id(random_id());
        infos.add(segment)?;
        infos.write_commit(&*self.directory)?;

        // Only now that the new commit is durable may the old files go away.
        for file in old_files {
            self.directory.delete_file(&file)?;
        }
        for file in old_commits {
            self.directory.delete_file(&file)?;
        }
        Ok(())
    }

    /// Commits outstanding changes and releases the directory.
    pub fn close(&mut self) -> Result<()> {
        self.commit()?;
        self.directory.close()
    }

    /// Writes one segment's files and returns its info.
    fn write_segment(&self, name: &str, data: &SegmentData) -> Result<SegmentInfo> {
        let id: [u8; ID_LENGTH] = random_id();
        let mut segment = SegmentInfo::new(name.to_string(), data.max_doc, id);
        segment.set_version(Version::LATEST);

        let mut files = BTreeSet::new();

        let field_infos_file = format!("{name}.fnm");
        write_index_file(
            &*self.directory,
            &field_infos_file,
            FIELD_INFOS_CODEC,
            FIELD_INFOS_VERSION,
            &id,
            |out| data.field_infos.write(out),
        )?;
        files.insert(field_infos_file);

        let postings_file = format!("{name}.pst");
        write_index_file(
            &*self.directory,
            &postings_file,
            POSTINGS_CODEC,
            POSTINGS_VERSION,
            &id,
            |out| postings::write(out, &data.postings),
        )?;
        files.insert(postings_file);

        let norms_file = format!("{name}.nrm");
        write_index_file(
            &*self.directory,
            &norms_file,
            norms::NORMS_CODEC,
            norms::NORMS_VERSION,
            &id,
            |out| norms::write(out, &data.norms),
        )?;
        files.insert(norms_file);

        let stored_file = format!("{name}.stf");
        write_index_file(
            &*self.directory,
            &stored_file,
            stored_fields::STORED_FIELDS_CODEC,
            stored_fields::STORED_FIELDS_VERSION,
            &id,
            |out| stored_fields::write(out, &data.stored),
        )?;
        files.insert(stored_file);

        let segment_info_file = format!("{name}.si");
        files.insert(segment_info_file.clone());
        segment.set_files(files);
        write_index_file(
            &*self.directory,
            &segment_info_file,
            SEGMENT_INFO_CODEC,
            SEGMENT_INFO_VERSION,
            &id,
            |out| segment.write(out),
        )?;

        Ok(segment)
    }
}

/// Writes `body` behind a codec header and CRC footer into `name`.
fn write_index_file(
    directory: &dyn Directory,
    name: &str,
    codec: &str,
    version: i32,
    id: &[u8; ID_LENGTH],
    body: impl FnOnce(&mut dyn DataOutput) -> Result<()>,
) -> Result<()> {
    let mut output = ChecksumIndexOutput::new(directory.create_output(name, IOContext::DEFAULT)?);
    write_index_header(&mut output, codec, version, id, "")?;
    body(&mut output)?;
    write_footer(&mut output)?;
    output.close()
}
