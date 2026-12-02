//! Writing documents into a [`Directory`], Lucene's `IndexWriter`.
//!
//! On [`commit`](IndexWriter::commit) the buffered documents are flushed as a
//! new segment: its field infos (`.fnm`), postings (`.pst`), norms
//! (`.nvd`/`.nvm`), doc values (`.dvd`/`.dvm`/`.dvp`), stored fields
//! (`.fdt`/`.fdx`/`.fdm`), term vectors (`.tvd`/`.tvx`/`.tvm`)
//! and segment info (`.si`) are written, and a fresh `segments_N` commit point
//! lists every live segment. Deletions buffered with
//! [`delete_documents`](IndexWriter::delete_documents) are applied as a live
//! docs (`.liv`) bitmap, and [`force_merge`](IndexWriter::force_merge) rewrites
//! the whole index as a single segment.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::codecs::{
    live_docs, lucene90_doc_values, lucene90_stored_fields, lucene90_term_vectors,
    lucene103_blocktree, lucene104_postings, norms, points, vector_index, vector_values,
    write_compound_file, write_footer, write_index_header,
};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::store::{ChecksumIndexOutput, DataOutput, Directory, IOContext, IndexOutput, Lock};
use crate::util::constants::{ID_LENGTH, Version};
use crate::util::string_helper::{long_to_base36, random_id};

use super::deletion_policy::{IndexDeletionPolicy, KeepOnlyLastCommitDeletionPolicy};
use super::field_infos::{FIELD_INFOS_CODEC, FIELD_INFOS_VERSION};
use super::index_config::{IndexWriterConfig, OpenMode};
use super::merge::merge_segments;
use super::merge_policy::MergePolicy;
use super::segment_info::{SEGMENT_INFO_CODEC, SEGMENT_INFO_VERSION};
use super::segment_infos::{SegmentInfos, read_latest};
use super::{FieldInfo, IndexOptions, IndexReader, SegmentData, SegmentInfo, SegmentWriter};

/// The conventional name of the exclusive lock an [`IndexWriter`] holds.
pub const WRITE_LOCK_NAME: &str = "write.lock";

/// One deletion buffered until the next commit.
///
/// A deletion only applies to documents that existed when it was recorded, both
/// in already-committed segments and in the buffer. `buffered_docs` is the
/// buffer's document count at that moment, so documents buffered afterwards (for
/// example the replacement of [`IndexWriter::update_documents`]) survive even if
/// they match the term — Lucene's generation rule.
struct PendingDelete {
    field: String,
    term: String,
    buffered_docs: i32,
}

/// Adds documents to an index and makes them searchable on commit.
pub struct IndexWriter {
    /// The configuration this writer was created with.
    pub config: IndexWriterConfig,
    /// The directory the index is written to.
    pub directory: Box<dyn Directory>,
    buffer: SegmentWriter,
    pending_deletes: Vec<PendingDelete>,
    pending_indices: Vec<SegmentData>,
    commit_data: BTreeMap<String, String>,
    merge_policy: Box<dyn MergePolicy>,
    merging: bool,
    delete_all: bool,
    lock: Option<Box<dyn Lock>>,
}

impl IndexWriter {
    /// Creates a writer that stores its index in `directory`, without locking.
    ///
    /// Use [`IndexWriter::create`] to obtain the `write.lock` first.
    pub fn new(config: IndexWriterConfig, directory: Box<dyn Directory>) -> Self {
        let buffer = SegmentWriter::with_analyzer(config.analyzer.clone());
        let merge_policy = config.merge_policy.clone();
        IndexWriter {
            config,
            directory,
            buffer,
            pending_deletes: Vec::new(),
            pending_indices: Vec::new(),
            commit_data: BTreeMap::new(),
            merge_policy,
            merging: false,
            delete_all: false,
            lock: None,
        }
    }

    /// Creates a writer that obtains the `write.lock` against other writers.
    ///
    /// Fails when another writer already holds the lock. The lock is released
    /// by [`close`](IndexWriter::close), [`rollback`](IndexWriter::rollback) or
    /// dropping the writer.
    pub fn create(config: IndexWriterConfig, directory: Box<dyn Directory>) -> Result<IndexWriter> {
        let lock = directory.obtain_lock(WRITE_LOCK_NAME)?;

        // `OpenMode` is resolved under the write lock, as Lucene does.
        let exists = read_latest(&*directory)?.is_some();
        match config.open_mode {
            OpenMode::Create if exists => delete_index_files(&*directory)?,
            OpenMode::Append if !exists => {
                return Err(Error::illegal_argument(
                    "OpenMode::Append requires an existing index".to_string(),
                ));
            }
            OpenMode::Create | OpenMode::Append | OpenMode::CreateOrAppend => {}
        }

        let mut writer = IndexWriter::new(config, directory);
        writer.lock = Some(lock);
        Ok(writer)
    }

    /// Releases the writer lock, if it holds one.
    fn release_lock(&mut self) -> Result<()> {
        if let Some(lock) = self.lock.take() {
            lock.close()?;
        }
        Ok(())
    }

    /// Replaces the merge policy consulted after each commit.
    pub fn set_merge_policy(&mut self, merge_policy: impl MergePolicy + 'static) {
        self.merge_policy = Box::new(merge_policy);
    }

    /// Sets the user data written into the next commit.
    ///
    /// Mirrors Lucene's `IndexWriter.setLiveCommitData`: the entries are stored
    /// in `segments_N` and can be read back through
    /// [`IndexReader::user_data`](super::IndexReader::user_data).
    pub fn set_commit_data(&mut self, data: BTreeMap<String, String>) {
        self.commit_data = data;
    }

    /// Adds or replaces one user data entry for the next commit.
    pub fn put_commit_data(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.commit_data.insert(key.into(), value.into());
    }

    /// The user data queued for the next commit.
    pub fn commit_data(&self) -> &BTreeMap<String, String> {
        &self.commit_data
    }

    /// Buffers a document for indexing.
    pub fn add_document(&mut self, document: Document) -> Result<()> {
        self.buffer.add_document(&document)
    }

    /// Buffers every document in `documents` for indexing, in order.
    ///
    /// Lucene's `IndexWriter.addDocuments`.
    pub fn add_documents<I>(&mut self, documents: I) -> Result<()>
    where
        I: IntoIterator<Item = Document>,
    {
        for document in documents {
            self.add_document(document)?;
        }
        Ok(())
    }

    /// Buffers deletion of every document containing `term` in `field`.
    ///
    /// Deletions take effect at the next [`commit`](IndexWriter::commit), and
    /// apply to already-committed segments as well as to documents already in
    /// the buffer. Documents buffered *after* this call are left alone, so an
    /// [`update_document`](IndexWriter::update_document) replacement that matches
    /// the term survives.
    pub fn delete_documents(&mut self, field: &str, term: &str) {
        self.pending_deletes.push(PendingDelete {
            field: field.to_string(),
            term: term.to_string(),
            buffered_docs: self.buffer.doc_count(),
        });
    }

    /// Deletes every document in the index.
    ///
    /// Buffered documents and pending deletions are discarded, and the next
    /// [`commit`](IndexWriter::commit) writes an index with no documents.
    /// Documents added afterwards are committed normally.
    pub fn delete_all(&mut self) {
        self.buffer = SegmentWriter::with_analyzer(self.config.analyzer.clone());
        self.pending_deletes.clear();
        self.delete_all = true;
    }

    /// Deletes every document containing `term` in `field`, then indexes
    /// `document` as its replacement.
    pub fn update_document(&mut self, field: &str, term: &str, document: Document) -> Result<()> {
        self.delete_documents(field, term);
        self.add_document(document)
    }

    /// Deletes every document containing `term` in `field`, then indexes each
    /// document in `documents` as a replacement.
    ///
    /// Lucene's `IndexWriter.updateDocuments`: the deletion and the additions
    /// become visible together at the next commit.
    pub fn update_documents<I>(&mut self, field: &str, term: &str, documents: I) -> Result<()>
    where
        I: IntoIterator<Item = Document>,
    {
        self.delete_documents(field, term);
        self.add_documents(documents)
    }

    /// The number of documents buffered but not yet committed.
    pub fn buffered_documents(&self) -> i32 {
        self.buffer.doc_count()
    }

    /// Flushes buffered changes and makes them visible to readers.
    ///
    /// When there is nothing buffered, no deletions pending and no pending
    /// delete-all this is a no-op, except that an empty commit is written if the
    /// index does not have one yet.
    pub fn commit(&mut self) -> Result<()> {
        let pending_deletes = std::mem::take(&mut self.pending_deletes);
        let delete_all = std::mem::take(&mut self.delete_all);

        if self.buffer.is_empty()
            && pending_deletes.is_empty()
            && !delete_all
            && self.pending_indices.is_empty()
        {
            if read_latest(&*self.directory)?.is_none() {
                let mut infos = SegmentInfos::new();
                infos.set_id(random_id());
                for (key, value) in &self.commit_data {
                    infos.put_user_data(key.clone(), value.clone());
                }
                infos.write_commit(&*self.directory)?;
            }
            return Ok(());
        }

        let infos = read_latest(&*self.directory)?.unwrap_or_default();
        let counter = infos.counter();

        // Apply pending deletes to the already-committed segments first, using
        // a reader that still sees the previous commit.
        let mut committed_segments = Vec::new();
        if delete_all {
            // `delete_all` drops every committed segment, leaving only the
            // buffered documents added after the call.
        } else if !pending_deletes.is_empty() && !infos.is_empty() {
            let reader = IndexReader::open(self.directory.clone_box())?;
            let ranges = reader.segment_ranges();

            let mut matched = HashSet::new();
            for delete in &pending_deletes {
                matched.extend(reader.postings(&delete.field, &delete.term)?);
            }

            for (index, old) in infos.segments().iter().enumerate() {
                let (_, base, max_doc) = ranges[index];
                let mut live = reader.segment_live_docs(index).unwrap_or(&[]).to_vec();
                live.resize(max_doc as usize, true);

                let mut changed = false;
                for &doc in &matched {
                    if doc >= base && doc < base + max_doc {
                        let local = (doc - base) as usize;
                        if live[local] {
                            live[local] = false;
                            changed = true;
                        }
                    }
                }

                if changed {
                    committed_segments.push(self.rewrite_with_deletes(old, &live)?);
                } else {
                    committed_segments.push(old.clone());
                }
            }
        } else {
            committed_segments.extend(infos.segments().iter().cloned());
        }

        // Flush buffered documents as a new segment, applying deletes to it too,
        // then append any indexes added with `add_indexes`.
        let mut next_name = counter;
        let mut new_segments = Vec::new();
        if !self.buffer.is_empty() {
            let name = format!("_{next_name}");
            next_name += 1;
            let data = self.buffer.take()?;
            let live = if pending_deletes.is_empty() {
                None
            } else {
                live_docs_for_data(&data, &pending_deletes)
            };
            new_segments.push(self.write_segment(&name, &data, live.as_deref())?);
        }
        for data in std::mem::take(&mut self.pending_indices) {
            let name = format!("_{next_name}");
            next_name += 1;
            new_segments.push(self.write_segment(&name, &data, None)?);
        }

        let mut new_infos = SegmentInfos::new();
        new_infos.set_version(infos.version() + 1);
        new_infos.set_counter(next_name);
        new_infos.set_generation(infos.generation() + 1);
        new_infos.set_id(random_id());
        carry_over_user_data(&mut new_infos, &infos, &self.commit_data);
        for segment in committed_segments {
            new_infos.add(segment)?;
        }
        for segment in new_segments {
            new_infos.add(segment)?;
        }
        new_infos.write_commit(&*self.directory)?;

        // Older commits are now superseded; the default policy drops them.
        self.prune_commits(&KeepOnlyLastCommitDeletionPolicy)?;

        // Let the merge policy decide whether to rewrite the segments now.
        if !self.merging {
            self.maybe_merge()?;
        }
        Ok(())
    }

    /// Adds every live document of another index to this one.
    ///
    /// Mirrors Lucene's `IndexWriter.addIndexes`: the other index's segments are
    /// merged into a single segment that is appended at the next commit, so the
    /// documents become searchable only once this writer commits. Deleted
    /// documents in the source are dropped. An empty source contributes nothing.
    pub fn add_index(&mut self, directory: &dyn Directory) -> Result<()> {
        let reader = IndexReader::open(directory.clone_box())?;
        if reader.max_doc() == 0 {
            return Ok(());
        }
        self.pending_indices.push(merge_segments(&reader)?);
        Ok(())
    }

    /// Adds every live document of each index in `directories`, in order.
    ///
    /// See [`add_index`](IndexWriter::add_index).
    pub fn add_indexes(&mut self, directories: &[&dyn Directory]) -> Result<()> {
        for directory in directories {
            self.add_index(*directory)?;
        }
        Ok(())
    }

    /// Asks the merge policy whether a merge is due, and performs it if so.
    ///
    /// Returns whether a merge happened. Because this port's only merge
    /// rewrites the whole index, any non-empty group from the policy triggers a
    /// full merge.
    pub fn maybe_merge(&mut self) -> Result<bool> {
        let infos = read_latest(&*self.directory)?.unwrap_or_default();
        if !self.merge_policy.wants_merge(infos.segments()) {
            return Ok(false);
        }
        self.force_merge()?;
        Ok(true)
    }

    /// Deletes older commits according to `policy`, returning the names removed.
    ///
    /// Mirrors Lucene running its `IndexDeletionPolicy` at commit time; the
    /// newest commit is never removed unless the policy asks for it.
    pub fn prune_commits(&self, policy: &dyn IndexDeletionPolicy) -> Result<Vec<String>> {
        let commits = super::segment_infos::sorted_segments_files(&*self.directory)?;
        let to_delete = policy.select_for_deletion(&commits);
        for name in &to_delete {
            self.directory.delete_file(name)?;
        }
        Ok(to_delete)
    }

    /// Merges every segment into a single one, discarding the originals.
    ///
    /// Buffered documents are committed first. If the index already has at most
    /// one segment this is a no-op. Deleted documents are dropped.
    pub fn force_merge(&mut self) -> Result<()> {
        // Guard against a merge policy re-triggering a merge through `commit`.
        let was_merging = self.merging;
        self.merging = true;
        let result = self.force_merge_inner();
        self.merging = was_merging;
        result
    }

    fn force_merge_inner(&mut self) -> Result<()> {
        self.commit()?;

        let previous = read_latest(&*self.directory)?.unwrap_or_default();
        let reader = IndexReader::open(self.directory.clone_box())?;
        if previous.size() <= 1 && reader.num_docs() == reader.max_doc() {
            return Ok(());
        }
        let data = merge_segments(&reader)?;

        let old_files: Vec<String> = previous
            .segments()
            .iter()
            .flat_map(|segment| segment.files().iter().cloned())
            .collect();
        let old_commits = super::segment_infos::find_all_segments_files(&*self.directory)?;

        let counter = previous.counter();
        let name = format!("_{counter}");
        let segment = self.write_segment(&name, &data, None)?;

        let mut infos = SegmentInfos::new();
        infos.set_version(previous.version() + 1);
        infos.set_counter(counter + 1);
        infos.set_generation(previous.generation() + 1);
        infos.set_id(random_id());
        carry_over_user_data(&mut infos, &previous, &self.commit_data);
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

    /// Commits outstanding changes, releases the lock and the directory.
    pub fn close(&mut self) -> Result<()> {
        self.commit()?;
        self.release_lock()?;
        self.directory.close()
    }

    /// Whether there are buffered documents, pending deletions, added indexes or
    /// a pending delete-all.
    pub fn has_pending_changes(&self) -> bool {
        !self.buffer.is_empty()
            || !self.pending_deletes.is_empty()
            || !self.pending_indices.is_empty()
            || self.delete_all
    }

    /// Discards buffered documents and pending deletions without committing.
    ///
    /// This also releases the writer lock, as Lucene's `rollback` does.
    pub fn rollback(&mut self) {
        self.buffer = SegmentWriter::with_analyzer(self.config.analyzer.clone());
        self.pending_deletes.clear();
        self.pending_indices.clear();
        self.delete_all = false;
        let _ = self.release_lock();
    }

    /// Rewrites a segment's live docs and `.si` after new deletions.
    fn rewrite_with_deletes(&self, old: &SegmentInfo, live: &[bool]) -> Result<SegmentInfo> {
        let mut segment = old.clone();
        segment.set_del_gen(old.del_gen() + 1);
        segment.set_del_count(live.iter().filter(|live| !**live).count() as i32);

        let live_file = segment
            .live_docs_file()
            .expect("del gen was just incremented to a non-negative value");
        self.write_live_docs(&live_file, old.id(), live, segment.del_gen())?;

        let mut files = old.files().clone();
        files.insert(live_file);
        segment.set_files(files);

        let segment_info_file = format!("{}.si", old.name());
        write_index_file(
            &*self.directory,
            &segment_info_file,
            SEGMENT_INFO_CODEC,
            SEGMENT_INFO_VERSION,
            old.id(),
            |out| segment.write(out),
        )?;

        Ok(segment)
    }

    /// Writes one segment's files and returns its info.
    fn write_segment(
        &self,
        name: &str,
        data: &SegmentData,
        live: Option<&[bool]>,
    ) -> Result<SegmentInfo> {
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

        files.extend(write_postings_and_terms(&*self.directory, name, &id, data)?);

        let norms_data_file = format!("{name}.nvd");
        let norms_meta_file = format!("{name}.nvm");
        write_norms(
            &*self.directory,
            &norms_data_file,
            &norms_meta_file,
            &id,
            data.max_doc as usize,
            &data.norms,
        )?;
        files.insert(norms_data_file);
        files.insert(norms_meta_file);

        if !data.term_vectors.is_empty() {
            files.extend(write_term_vectors(&*self.directory, name, &id, data)?);
        }

        if !data.doc_values.is_empty() {
            files.extend(write_doc_values(&*self.directory, name, &id, data)?);
        }

        if !data.points.is_empty() {
            let written = points::write_all(&data.points)?;
            let data_file = format!("{name}.kdd");
            write_index_file(
                &*self.directory,
                &data_file,
                points::POINTS_DATA_CODEC,
                points::POINTS_VERSION,
                &id,
                |out| out.write_bytes(&written.kdd),
            )?;
            files.insert(data_file);

            let index_file = format!("{name}.kdi");
            write_index_file(
                &*self.directory,
                &index_file,
                points::POINTS_INDEX_CODEC,
                points::POINTS_VERSION,
                &id,
                |out| out.write_bytes(&written.kdi),
            )?;
            files.insert(index_file);

            let meta_file = format!("{name}.kdm");
            write_index_file(
                &*self.directory,
                &meta_file,
                points::POINTS_META_CODEC,
                points::POINTS_VERSION,
                &id,
                |out| out.write_bytes(&written.kdm),
            )?;
            files.insert(meta_file);
        }

        if !data.vectors.is_empty() {
            let written = vector_values::write_all(&data.vectors)?;
            let vec_file = format!("{name}.vec");
            write_index_file(
                &*self.directory,
                &vec_file,
                vector_values::VECTOR_VALUES_CODEC,
                vector_values::VECTOR_VALUES_VERSION,
                &id,
                |out| out.write_bytes(&written.vec),
            )?;
            files.insert(vec_file);

            let vem_file = format!("{name}.vem");
            write_index_file(
                &*self.directory,
                &vem_file,
                vector_values::VECTOR_VALUES_CODEC,
                vector_values::VECTOR_VALUES_VERSION,
                &id,
                |out| out.write_bytes(&written.vem),
            )?;
            files.insert(vem_file);

            // Build the HNSW graph for each vector field so nearest-neighbour
            // queries can be answered approximately at search time.
            let graphs: Vec<vector_index::FieldVectorGraph> = data
                .vectors
                .iter()
                .map(|field| {
                    vector_index::build_graph(
                        field,
                        vector_index::DEFAULT_MAX_CONNECTIONS,
                        vector_index::DEFAULT_BEAM_WIDTH,
                    )
                })
                .collect();
            let graph_payload = vector_index::write_all(&graphs)?;
            let vex_file = format!("{name}.vex");
            write_index_file(
                &*self.directory,
                &vex_file,
                vector_index::VECTOR_INDEX_CODEC,
                vector_index::VECTOR_INDEX_VERSION,
                &id,
                |out| out.write_bytes(&graph_payload),
            )?;
            files.insert(vex_file);
        }

        files.extend(write_stored_fields(&*self.directory, name, &id, data)?);

        if let Some(live) = live {
            segment.set_del_gen(0);
            segment.set_del_count(live.iter().filter(|live| !**live).count() as i32);
        }

        // A segment's files are packed into a compound one, but the live docs
        // and the segment info are written afterwards and stay outside it: like
        // Lucene, a compound file never contains `.liv` or `.si`.
        if self.config.use_compound_file {
            let written: Vec<String> = files.iter().cloned().collect();
            let created = write_compound_file(&*self.directory, name, &id, "", &written)?;
            for file in &written {
                self.directory.delete_file(file)?;
            }
            files = created.into_iter().collect();
            segment.set_use_compound_file(true);
        }

        if let Some(live) = live {
            let live_file = segment.live_docs_file().expect("del gen 0 has a file name");
            self.write_live_docs(&live_file, &id, live, segment.del_gen())?;
            files.insert(live_file);
        }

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

    fn write_live_docs(
        &self,
        name: &str,
        id: &[u8; ID_LENGTH],
        live: &[bool],
        del_gen: i64,
    ) -> Result<()> {
        // The generation goes into the index-header suffix in base 36, matching
        // `IndexFileNames.fileNameFromGeneration` / `Lucene90LiveDocsFormat`.
        let mut output =
            ChecksumIndexOutput::new(self.directory.create_output(name, IOContext::DEFAULT)?);
        write_index_header(
            &mut output,
            live_docs::LIVE_DOCS_CODEC,
            live_docs::LIVE_DOCS_VERSION,
            id,
            &long_to_base36(del_gen),
        )?;
        live_docs::write(&mut output, live)?;
        write_footer(&mut output)?;
        output.close()
    }
}

impl Drop for IndexWriter {
    fn drop(&mut self) {
        // Best effort: release the lock if `close` or `rollback` was skipped.
        let _ = self.release_lock();
    }
}

/// Copies committed user data onto a new commit, then overlays `updates`.
fn carry_over_user_data(
    target: &mut SegmentInfos,
    existing: &SegmentInfos,
    updates: &BTreeMap<String, String>,
) {
    for (key, value) in existing.user_data() {
        target.put_user_data(key.clone(), value.clone());
    }
    for (key, value) in updates {
        target.put_user_data(key.clone(), value.clone());
    }
}

/// Computes the live docs for a buffered segment after applying `deletes`.
///
/// Returns `None` when no document is deleted.
fn live_docs_for_data(data: &SegmentData, deletes: &[PendingDelete]) -> Option<Vec<bool>> {
    let mut live = vec![true; data.max_doc as usize];
    let mut deleted = false;
    for delete in deletes {
        let Some(info) = data.field_infos.field_info(&delete.field) else {
            continue;
        };
        let number = info.number();
        let Some(field_postings) = data
            .postings
            .iter()
            .find(|field_postings| field_postings.field_number == number)
        else {
            continue;
        };
        let Some(postings) = field_postings.terms.get(&delete.term) else {
            continue;
        };
        for posting in postings {
            // Only documents buffered before the deletion was recorded match it.
            if posting.doc < delete.buffered_docs {
                live[posting.doc as usize] = false;
                deleted = true;
            }
        }
    }

    if !deleted {
        return None;
    }
    Some(live)
}

/// Writes `body` behind a codec header and CRC footer into `name`.
/// Deletes every index file, keeping the write lock, for `OpenMode::Create`.
fn delete_index_files(directory: &dyn Directory) -> Result<()> {
    for name in directory.list_all()? {
        let is_index_file = name.starts_with('_') || name.starts_with("segments_");
        if is_index_file && name != WRITE_LOCK_NAME {
            directory.delete_file(&name)?;
        }
    }
    Ok(())
}

/// Writes a segment's Lucene104 postings (`.doc`/`.pos`/`.pay`/`.psm`) and its
/// Lucene103 block-tree terms dictionary (`.tim`/`.tip`/`.tmd`), returning the
/// names of the files created.
///
/// The postings writer produces the bodies and each term's body-relative
/// pointers; the block-tree writer turns those (offset by the postings file
/// header lengths) into the term dictionary, and every file is framed with its
/// Lucene index header.
fn write_postings_and_terms(
    directory: &dyn Directory,
    name: &str,
    id: &[u8; ID_LENGTH],
    data: &SegmentData,
) -> Result<BTreeSet<String>> {
    let index_header_length = crate::codecs::codec_util::index_header_length;
    let mut files = BTreeSet::new();

    let doc_header = index_header_length(lucene104_postings::DOC_CODEC, "");
    let pos_header = index_header_length(lucene104_postings::POS_CODEC, "");
    let pay_header = index_header_length(lucene104_postings::PAY_CODEC, "");
    let tim_header = index_header_length(lucene103_blocktree::TIM_CODEC, "");
    let tip_header = index_header_length(lucene103_blocktree::TIP_CODEC, "");
    let tmd_header = index_header_length(lucene103_blocktree::TMD_CODEC, "");

    let has_positions = data.postings.iter().any(|field| field.has_positions);
    let has_payloads = data.postings.iter().any(|field| field.has_payloads);

    let written = lucene104_postings::write_all(
        &data.postings,
        [doc_header, pos_header, pay_header],
        &data.norms,
    )?;

    let mut field_terms = Vec::with_capacity(data.postings.len());
    for field in &data.postings {
        let Some(field_written) = written.terms.get(&field.field_number) else {
            continue;
        };
        if field_written.is_empty() {
            continue;
        }
        let info = data.field_infos.field_info_by_number(field.field_number);
        let index_options = info.map_or(IndexOptions::Docs, FieldInfo::index_options);
        let has_field_payloads = info.is_some_and(FieldInfo::has_payloads);
        let terms = field_written
            .iter()
            .map(|(term, metadata)| lucene103_blocktree::Term {
                bytes: term.as_bytes().to_vec(),
                state: lucene103_blocktree::TermState {
                    doc_start_fp: doc_header + metadata.doc_start_fp,
                    pos_start_fp: pos_header + metadata.pos_start_fp,
                    pay_start_fp: pay_header + metadata.pay_start_fp,
                    doc_freq: metadata.doc_freq,
                    total_term_freq: metadata.total_term_freq,
                    singleton_doc_id: metadata.singleton_doc_id,
                    last_pos_block_offset: metadata.last_pos_block_offset,
                },
            })
            .collect();
        field_terms.push(lucene103_blocktree::FieldTerms {
            field_number: field.field_number,
            index_options,
            has_payloads: has_field_payloads,
            terms,
            doc_count: docs_seen(field),
            min_term: field_written.keys().next().unwrap().as_bytes().to_vec(),
            max_term: field_written
                .keys()
                .next_back()
                .unwrap()
                .as_bytes()
                .to_vec(),
        });
    }
    let terms =
        lucene103_blocktree::write_terms(&field_terms, [tim_header, tip_header, tmd_header])?;

    let doc_file = format!("{name}.doc");
    write_index_file(
        directory,
        &doc_file,
        lucene104_postings::DOC_CODEC,
        lucene104_postings::POSTINGS_VERSION,
        id,
        |out| out.write_bytes(&written.doc),
    )?;
    files.insert(doc_file);

    if has_positions {
        let pos_file = format!("{name}.pos");
        write_index_file(
            directory,
            &pos_file,
            lucene104_postings::POS_CODEC,
            lucene104_postings::POSTINGS_VERSION,
            id,
            |out| out.write_bytes(&written.pos),
        )?;
        files.insert(pos_file);
    }
    if has_payloads {
        let pay_file = format!("{name}.pay");
        write_index_file(
            directory,
            &pay_file,
            lucene104_postings::PAY_CODEC,
            lucene104_postings::POSTINGS_VERSION,
            id,
            |out| out.write_bytes(&written.pay),
        )?;
        files.insert(pay_file);
    }

    let meta_file = format!("{name}.psm");
    write_index_file(
        directory,
        &meta_file,
        lucene104_postings::META_CODEC,
        lucene104_postings::POSTINGS_VERSION,
        id,
        |out| out.write_bytes(&written.meta),
    )?;
    files.insert(meta_file);

    let tim_file = format!("{name}.tim");
    write_index_file(
        directory,
        &tim_file,
        lucene103_blocktree::TIM_CODEC,
        lucene103_blocktree::TERMS_VERSION,
        id,
        |out| out.write_bytes(&terms.tim),
    )?;
    files.insert(tim_file);

    let tip_file = format!("{name}.tip");
    write_index_file(
        directory,
        &tip_file,
        lucene103_blocktree::TIP_CODEC,
        lucene103_blocktree::TERMS_VERSION,
        id,
        |out| out.write_bytes(&terms.tip),
    )?;
    files.insert(tip_file);

    // The `.tmd` carries the postings terms header and the block-size vint
    // between its own header and the block-tree field metadata.
    let tmd_file = format!("{name}.tmd");
    {
        let mut output =
            ChecksumIndexOutput::new(directory.create_output(&tmd_file, IOContext::DEFAULT)?);
        write_index_header(
            &mut output,
            lucene103_blocktree::TMD_CODEC,
            lucene103_blocktree::TERMS_VERSION,
            id,
            "",
        )?;
        write_index_header(
            &mut output,
            lucene104_postings::TERMS_CODEC,
            lucene104_postings::POSTINGS_VERSION,
            id,
            "",
        )?;
        output.write_vint(lucene104_postings::POSTINGS_BLOCK_SIZE as i32)?;
        output.write_bytes(&terms.tmd)?;
        write_footer(&mut output)?;
        output.close()?;
    }
    files.insert(tmd_file);

    Ok(files)
}

/// The number of documents that contain at least one term of `field`.
fn docs_seen(field: &crate::codecs::FieldPostings) -> i32 {
    let mut docs = BTreeSet::new();
    for postings in field.terms.values() {
        for posting in postings {
            docs.insert(posting.doc);
        }
    }
    docs.len() as i32
}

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

/// Writes a segment's norms as Lucene's `.nvd` (data) / `.nvm` (metadata) pair.
///
/// The metadata entries hold absolute `.nvd` file pointers, so both files are
/// opened and written together, exactly as `Lucene90NormsConsumer` does.
fn write_norms(
    directory: &dyn Directory,
    data_name: &str,
    meta_name: &str,
    id: &[u8; ID_LENGTH],
    max_doc: usize,
    norms: &BTreeMap<i32, Vec<u8>>,
) -> Result<()> {
    let mut data =
        ChecksumIndexOutput::new(directory.create_output(data_name, IOContext::DEFAULT)?);
    write_index_header(
        &mut data,
        norms::NORMS_DATA_CODEC,
        norms::NORMS_VERSION,
        id,
        "",
    )?;

    let mut meta =
        ChecksumIndexOutput::new(directory.create_output(meta_name, IOContext::DEFAULT)?);
    write_index_header(
        &mut meta,
        norms::NORMS_METADATA_CODEC,
        norms::NORMS_VERSION,
        id,
        "",
    )?;

    norms::write(&mut data, &mut meta, max_doc, norms)?;
    write_footer(&mut meta)?;
    write_footer(&mut data)?;
    meta.close()?;
    data.close()
}

/// Writes a segment's doc values as Lucene's `.dvd` / `.dvm` / `.dvp` trio.
///
/// The metadata entries hold absolute `.dvd` / `.dvp` file pointers, so all
/// three files are built together, exactly as `Lucene90DocValuesConsumer` does.
/// Returns the names of the files that were written.
fn write_doc_values(
    directory: &dyn Directory,
    name: &str,
    id: &[u8; ID_LENGTH],
    data: &SegmentData,
) -> Result<Vec<String>> {
    let dvd_file = format!("{name}.dvd");
    let dvm_file = format!("{name}.dvm");
    let dvp_file = format!("{name}.dvp");

    // Lucene writes the entries in its per-field hash order, not by field
    // number, so the `.dvm` bytes match only if the order does too.
    let fields: Vec<(i32, &str)> = data
        .field_infos
        .as_slice()
        .iter()
        .map(|info| (info.number(), info.name()))
        .collect();
    let order: Vec<i32> = lucene90_doc_values::lucene_field_order(&fields)
        .into_iter()
        .filter(|number| data.doc_values.contains_key(number))
        .collect();
    let files =
        lucene90_doc_values::write_all(id, data.max_doc as usize, &data.doc_values, &order)?;
    // Each header is already part of the buffer, so append the footer and close.
    for (file_name, bytes) in [
        (&dvd_file, &files.dvd),
        (&dvm_file, &files.dvm),
        (&dvp_file, &files.dvp),
    ] {
        let mut output =
            ChecksumIndexOutput::new(directory.create_output(file_name, IOContext::DEFAULT)?);
        output.write_bytes(bytes)?;
        write_footer(&mut output)?;
        output.close()?;
    }
    Ok(vec![dvd_file, dvm_file, dvp_file])
}

/// Writes a segment's stored fields as Lucene's `.fdt` / `.fdx` / `.fdm` trio.
///
/// The `.fdt` / `.fdx` pointers are absolute file pointers, so all three files
/// are built together, exactly as `Lucene90CompressingStoredFieldsWriter` does.
/// Returns the names of the files that were written.
fn write_stored_fields(
    directory: &dyn Directory,
    name: &str,
    id: &[u8; ID_LENGTH],
    data: &SegmentData,
) -> Result<Vec<String>> {
    let fdt_file = format!("{name}.fdt");
    let fdx_file = format!("{name}.fdx");
    let fdm_file = format!("{name}.fdm");

    let fields: Vec<(i32, &str)> = data
        .field_infos
        .as_slice()
        .iter()
        .map(|info| (info.number(), info.name()))
        .collect();
    let files = lucene90_stored_fields::write_all(id, &data.stored, &fields)?;
    // Each header is already part of the buffer, so append the footer and close.
    for (file_name, bytes) in [
        (&fdt_file, &files.fdt),
        (&fdx_file, &files.fdx),
        (&fdm_file, &files.fdm),
    ] {
        let mut output =
            ChecksumIndexOutput::new(directory.create_output(file_name, IOContext::DEFAULT)?);
        output.write_bytes(bytes)?;
        write_footer(&mut output)?;
        output.close()?;
    }
    Ok(vec![fdt_file, fdx_file, fdm_file])
}

/// Writes a segment's term vectors as Lucene's `.tvd` / `.tvx` / `.tvm` trio.
///
/// The `.tvd` / `.tvx` pointers are absolute file pointers, so all three files
/// are built together, exactly as `Lucene90CompressingTermVectorsWriter` does.
/// Returns the names of the files that were written.
fn write_term_vectors(
    directory: &dyn Directory,
    name: &str,
    id: &[u8; ID_LENGTH],
    data: &SegmentData,
) -> Result<Vec<String>> {
    let tvd_file = format!("{name}.tvd");
    let tvx_file = format!("{name}.tvx");
    let tvm_file = format!("{name}.tvm");

    let files = lucene90_term_vectors::write_all(id, &data.term_vectors)?;
    // Each header is already part of the buffer, so append the footer and close.
    for (file_name, bytes) in [
        (&tvd_file, &files.tvd),
        (&tvx_file, &files.tvx),
        (&tvm_file, &files.tvm),
    ] {
        let mut output =
            ChecksumIndexOutput::new(directory.create_output(file_name, IOContext::DEFAULT)?);
        output.write_bytes(bytes)?;
        write_footer(&mut output)?;
        output.close()?;
    }
    Ok(vec![tvd_file, tvx_file, tvm_file])
}
