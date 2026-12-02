//! Opening and reading an index, Lucene's `IndexReader`.
//!
//! The reader opens the latest `segments_N` commit, loads every segment's field
//! infos, stored fields, norms, doc values and postings term dictionary, and
//! exposes document- and term-level lookups over a global document id space.

use std::collections::{BTreeMap, BTreeSet};

use crate::codecs::{
    BLOCK_TREE_VERSION, BlockTreeFieldOptions, BlockTreeTermsReader, CompoundDirectory, DOC_CODEC,
    DocValuesColumn, FOOTER_LENGTH, FieldPostingsOptions, Lucene104PostingsEnum,
    Lucene104PostingsReader, PAY_CODEC, POINTS_META_CODEC, POINTS_VERSION, POS_CODEC, PointsReader,
    Posting, TIM_CODEC, TIP_CODEC, TMD_CODEC, TermVector, VECTOR_INDEX_CODEC, VECTOR_INDEX_VERSION,
    VECTOR_VALUES_CODEC, VECTOR_VALUES_VERSION, VectorIndexReader, VectorValuesReader,
    check_footer, check_index_header, compound_entries_file_name, live_docs, lucene90_doc_values,
    lucene90_stored_fields, lucene90_term_vectors, lucene104_postings, norms, retrieve_checksum,
};
use crate::error::{Error, Result};
use crate::store::{
    ByteArrayDataInput, ChecksumIndexInput, DataInput, Directory, IOContext, IndexInput,
};
use crate::util::bkd::{BKDConfig, IntersectVisitor};
use crate::util::float16::{f16_bits_to_f32, f32_to_f16_bits};
use crate::util::numeric::{sortable_bytes_to_int, sortable_bytes_to_long};
use crate::util::string_helper::long_to_base36;

use super::field_infos::{FIELD_INFOS_CODEC, FIELD_INFOS_VERSION};
use super::segment_infos::read_latest;
use super::{FieldInfo, FieldInfos, Relation, SegmentInfo, SegmentInfos, VectorEncoding};

/// Reads a block-tree `.tmd` payload and skips the postings terms header and
/// the block-size vint that Lucene writes right after the `.tmd` header.
///
/// The returned bytes start at the block-tree field count, which is what
/// [`BlockTreeTermsReader::open`] expects.
fn read_block_tree_meta(directory: &dyn Directory, name: &str, id: &[u8]) -> Result<Vec<u8>> {
    let payload = read_framed_payload(directory, name, id, TMD_CODEC, BLOCK_TREE_VERSION)?;
    let mut input = ByteArrayDataInput::from_slice(&payload);
    check_index_header(
        &mut input,
        lucene104_postings::TERMS_CODEC,
        lucene104_postings::POSTINGS_VERSION,
        lucene104_postings::POSTINGS_VERSION,
        id,
        "",
    )?;
    let _block_size = input.read_vint()?;
    Ok(payload[input.position()..].to_vec())
}

/// Reads a codec file's payload bytes, verifying its header and CRC footer.
fn read_framed_payload(
    directory: &dyn Directory,
    name: &str,
    id: &[u8],
    codec: &str,
    version: i32,
) -> Result<Vec<u8>> {
    let mut input = ChecksumIndexInput::new(directory.open_input(name, IOContext::DEFAULT)?);
    check_index_header(&mut input, codec, version, version, id, "")?;
    let remaining = input
        .length()
        .checked_sub(input.file_pointer())
        .and_then(|bytes| bytes.checked_sub(FOOTER_LENGTH))
        .ok_or_else(|| Error::corrupt(format!("{name} is shorter than its footer")))?;
    let mut payload = vec![0u8; remaining as usize];
    input.read_bytes(&mut payload)?;
    check_footer(&mut input)?;
    Ok(payload)
}

/// Reads a whole file, header and footer included.
///
/// Points metadata records absolute file pointers, so the `.kdd` and `.kdi`
/// files must be kept whole for those pointers to resolve.
fn read_whole_file(directory: &dyn Directory, name: &str) -> Result<Vec<u8>> {
    let mut input = directory.open_input(name, IOContext::DEFAULT)?;
    let length = input.length();
    let mut bytes = vec![0u8; length as usize];
    input.read_bytes(&mut bytes)?;
    Ok(bytes)
}

/// Reads a doc values data file whole, verifying its header and CRC footer.
///
/// Unlike [`read_framed_payload`], the returned buffer keeps the index header
/// because the `.dvm` entries hold absolute file pointers into `.dvd` / `.dvp`.
fn read_doc_values_payload(
    directory: &dyn Directory,
    name: &str,
    codec: &str,
    id: &[u8],
) -> Result<Vec<u8>> {
    let mut input = directory.open_input(name, IOContext::DEFAULT)?;
    check_index_header(
        &mut *input,
        codec,
        lucene90_doc_values::DOC_VALUES_VERSION,
        lucene90_doc_values::DOC_VALUES_VERSION,
        id,
        "",
    )?;
    retrieve_checksum(&mut *input)?;
    let length = input.length() as usize;
    input.seek(0)?;
    let mut bytes = vec![0u8; length];
    input.read_bytes(&mut bytes)?;
    Ok(bytes)
}

/// Reads a codec file whole, verifying its index header and CRC footer.
///
/// Unlike [`read_framed_payload`], the header bytes are kept, because a stored
/// fields chunk pointer is absolute from the start of its file.
fn read_verified_file(
    directory: &dyn Directory,
    name: &str,
    codec: &str,
    version: i32,
    id: &[u8],
) -> Result<Vec<u8>> {
    // First pass: check the header and the checksum over header plus body.
    let mut checksum = ChecksumIndexInput::new(directory.open_input(name, IOContext::DEFAULT)?);
    check_index_header(&mut checksum, codec, version, version, id, "")?;
    let length = checksum.length() as usize;
    let header = checksum.file_pointer() as usize;
    let remaining = length
        .checked_sub(FOOTER_LENGTH as usize)
        .and_then(|body| body.checked_sub(header))
        .ok_or_else(|| Error::corrupt(format!("{name} is shorter than its footer")))?;
    let mut scratch = vec![0u8; remaining];
    checksum.read_bytes(&mut scratch)?;
    check_footer(&mut checksum)?;

    // Second pass: return every byte, header included.
    let mut input = directory.open_input(name, IOContext::DEFAULT)?;
    let mut bytes = vec![0u8; length];
    input.read_bytes(&mut bytes)?;
    Ok(bytes)
}

/// Reads a codec file whole like [`read_verified_file`], or returns an empty
/// buffer when the file does not exist.
///
/// Lucene only creates `.pos`/`.pay` when the segment has positions/payloads,
/// so their absence is expected.
fn read_optional_verified_file(
    directory: &dyn Directory,
    name: &str,
    codec: &str,
    version: i32,
    id: &[u8],
) -> Result<Vec<u8>> {
    if !directory.file_exists(name) {
        return Ok(Vec::new());
    }
    read_verified_file(directory, name, codec, version, id)
}

/// Adapts one segment's tree walk to the reader's global document space.
///
/// Deleted documents are dropped, live ones are shifted by the segment's
/// document base, so a caller sees the same ids it would get from
/// [`IndexReader::live_docs`].
struct SegmentIntersectVisitor<'a, V: IntersectVisitor> {
    inner: &'a mut V,
    live: &'a [bool],
    base: i32,
}

impl<V: IntersectVisitor> IntersectVisitor for SegmentIntersectVisitor<'_, V> {
    fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation {
        self.inner.compare(min, max)
    }

    fn visit_doc(&mut self, doc: i32) {
        if self.live.get(doc as usize).copied().unwrap_or(false) {
            self.inner.visit_doc(self.base + doc);
        }
    }

    fn visit_point(&mut self, doc: i32, packed_value: &[u8]) {
        if self.live.get(doc as usize).copied().unwrap_or(false) {
            self.inner.visit_point(self.base + doc, packed_value);
        }
    }
}

/// One open segment, with its metadata and decoded file structures.
struct SegmentReader {
    info: SegmentInfo,
    field_infos: FieldInfos,
    postings: Lucene104PostingsReader,
    terms: BlockTreeTermsReader,
    stored: Vec<Vec<(String, String)>>,
    norms: BTreeMap<i32, Vec<u8>>,
    term_vectors: BTreeMap<i32, Vec<TermVector>>,
    doc_values: BTreeMap<i32, DocValuesColumn>,
    points: Option<PointsReader>,
    vectors: Option<VectorValuesReader>,
    graph: Option<VectorIndexReader>,
    live: Vec<bool>,
    doc_base: i32,
}

impl SegmentReader {
    fn open(directory: &dyn Directory, info: &SegmentInfo, doc_base: i32) -> Result<SegmentReader> {
        let name = info.name();
        let id = info.id();

        let field_infos = {
            let mut input = ChecksumIndexInput::new(
                directory.open_input(&format!("{name}.fnm"), IOContext::DEFAULT)?,
            );
            check_index_header(
                &mut input,
                FIELD_INFOS_CODEC,
                FIELD_INFOS_VERSION,
                FIELD_INFOS_VERSION,
                id,
                "",
            )?;
            let infos = FieldInfos::read(&mut input)?;
            check_footer(&mut input)?;
            infos
        };

        let stored = {
            let fields: Vec<(i32, &str)> = field_infos
                .as_slice()
                .iter()
                .map(|info| (info.number(), info.name()))
                .collect();
            let fdt = read_verified_file(
                directory,
                &format!("{name}.fdt"),
                lucene90_stored_fields::STORED_FIELDS_FORMAT_NAME,
                lucene90_stored_fields::STORED_FIELDS_VERSION,
                id,
            )?;
            let fdx = read_verified_file(
                directory,
                &format!("{name}.fdx"),
                lucene90_stored_fields::STORED_FIELDS_INDEX_CODEC,
                lucene90_stored_fields::STORED_FIELDS_INDEX_VERSION,
                id,
            )?;
            let fdm = read_verified_file(
                directory,
                &format!("{name}.fdm"),
                lucene90_stored_fields::STORED_FIELDS_META_CODEC,
                lucene90_stored_fields::STORED_FIELDS_VERSION,
                id,
            )?;
            lucene90_stored_fields::read(&fdt, &fdx, &fdm, &fields)?
        };

        let norms = {
            let mut meta = ChecksumIndexInput::new(
                directory.open_input(&format!("{name}.nvm"), IOContext::DEFAULT)?,
            );
            check_index_header(
                &mut meta,
                norms::NORMS_METADATA_CODEC,
                norms::NORMS_VERSION,
                norms::NORMS_VERSION,
                id,
                "",
            )?;

            // The metadata addresses are absolute pointers into the `.nvd`, so
            // the whole data file is read into memory and indexed by offset.
            let mut data_input =
                directory.open_input(&format!("{name}.nvd"), IOContext::DEFAULT)?;
            check_index_header(
                &mut *data_input,
                norms::NORMS_DATA_CODEC,
                norms::NORMS_VERSION,
                norms::NORMS_VERSION,
                id,
                "",
            )?;
            retrieve_checksum(&mut *data_input)?;
            let mut data = vec![0u8; data_input.length() as usize];
            data_input.seek(0)?;
            data_input.read_bytes(&mut data)?;

            let values = norms::read(&data, &mut meta, info.max_doc() as usize)?;
            check_footer(&mut meta)?;
            values
        };

        let postings = {
            let doc = read_verified_file(
                directory,
                &format!("{name}.doc"),
                DOC_CODEC,
                lucene104_postings::POSTINGS_VERSION,
                id,
            )?;
            let pos = read_optional_verified_file(
                directory,
                &format!("{name}.pos"),
                POS_CODEC,
                lucene104_postings::POSTINGS_VERSION,
                id,
            )?;
            let pay = read_optional_verified_file(
                directory,
                &format!("{name}.pay"),
                PAY_CODEC,
                lucene104_postings::POSTINGS_VERSION,
                id,
            )?;
            let fields = field_infos
                .as_slice()
                .iter()
                .filter(|info| info.is_indexed())
                .map(|info| {
                    (
                        info.number(),
                        FieldPostingsOptions {
                            index_options: info.index_options(),
                            has_payloads: info.has_payloads(),
                        },
                    )
                })
                .collect();
            Lucene104PostingsReader::new(doc, pos, pay, fields)
        };

        let terms = {
            let tim = read_framed_payload(
                directory,
                &format!("{name}.tim"),
                id,
                TIM_CODEC,
                BLOCK_TREE_VERSION,
            )?;
            let tip = read_framed_payload(
                directory,
                &format!("{name}.tip"),
                id,
                TIP_CODEC,
                BLOCK_TREE_VERSION,
            )?;
            let tmd = read_block_tree_meta(directory, &format!("{name}.tmd"), id)?;
            let options = field_infos
                .as_slice()
                .iter()
                .filter(|info| info.is_indexed())
                .map(|info| {
                    (
                        info.number(),
                        BlockTreeFieldOptions {
                            index_options: info.index_options(),
                            has_payloads: info.has_payloads(),
                        },
                    )
                })
                .collect();
            let tim_header = crate::codecs::codec_util::index_header_length(TIM_CODEC, "");
            let tip_header = crate::codecs::codec_util::index_header_length(TIP_CODEC, "");
            BlockTreeTermsReader::open(tim, tim_header, tip, tip_header, &tmd, options)?
        };

        let term_vectors = if field_infos
            .as_slice()
            .iter()
            .any(FieldInfo::has_term_vectors)
        {
            // The `.tvd` chunk pointers and `.tvx` offsets are absolute file
            // pointers, so all three files are read whole (headers included).
            let tvd = read_verified_file(
                directory,
                &format!("{name}.tvd"),
                lucene90_term_vectors::TERM_VECTORS_FORMAT_NAME,
                lucene90_term_vectors::TERM_VECTORS_VERSION,
                id,
            )?;
            let tvx = read_verified_file(
                directory,
                &format!("{name}.tvx"),
                lucene90_term_vectors::TERM_VECTORS_INDEX_CODEC,
                lucene90_term_vectors::TERM_VECTORS_INDEX_VERSION,
                id,
            )?;
            let tvm = read_verified_file(
                directory,
                &format!("{name}.tvm"),
                lucene90_term_vectors::TERM_VECTORS_META_CODEC,
                lucene90_term_vectors::TERM_VECTORS_VERSION,
                id,
            )?;
            lucene90_term_vectors::read(&tvd, &tvx, &tvm)?
        } else {
            BTreeMap::new()
        };

        let doc_values = if field_infos
            .as_slice()
            .iter()
            .any(|info| info.doc_values_type() != crate::index::DocValuesType::None)
        {
            // The doc values metadata holds absolute `.dvd` / `.dvp` pointers, so
            // both data files are read whole and indexed by offset.
            let mut meta = ChecksumIndexInput::new(
                directory.open_input(&format!("{name}.dvm"), IOContext::DEFAULT)?,
            );
            check_index_header(
                &mut meta,
                lucene90_doc_values::DOC_VALUES_METADATA_CODEC,
                lucene90_doc_values::DOC_VALUES_VERSION,
                lucene90_doc_values::DOC_VALUES_VERSION,
                id,
                "",
            )?;
            let data = read_doc_values_payload(
                directory,
                &format!("{name}.dvd"),
                lucene90_doc_values::DOC_VALUES_DATA_CODEC,
                id,
            )?;
            let disi = read_doc_values_payload(
                directory,
                &format!("{name}.dvp"),
                lucene90_doc_values::DOC_VALUES_DISI_CODEC,
                id,
            )?;
            let columns =
                lucene90_doc_values::read(&data, &disi, &mut meta, info.max_doc() as usize)?;
            check_footer(&mut meta)?;
            columns
        } else {
            BTreeMap::new()
        };

        let points = if directory.file_exists(&format!("{name}.kdm")) {
            let kdm = read_framed_payload(
                directory,
                &format!("{name}.kdm"),
                id,
                POINTS_META_CODEC,
                POINTS_VERSION,
            )?;
            let kdi = read_whole_file(directory, &format!("{name}.kdi"))?;
            let kdd = read_whole_file(directory, &format!("{name}.kdd"))?;
            Some(PointsReader::open(&kdi, &kdd, &kdm)?)
        } else {
            None
        };

        let vectors = if directory.file_exists(&format!("{name}.vem")) {
            let vem = read_framed_payload(
                directory,
                &format!("{name}.vem"),
                id,
                VECTOR_VALUES_CODEC,
                VECTOR_VALUES_VERSION,
            )?;
            let vec = read_framed_payload(
                directory,
                &format!("{name}.vec"),
                id,
                VECTOR_VALUES_CODEC,
                VECTOR_VALUES_VERSION,
            )?;
            Some(VectorValuesReader::open(&vem, &vec)?)
        } else {
            None
        };

        let graph = if directory.file_exists(&format!("{name}.vex")) {
            let vex = read_framed_payload(
                directory,
                &format!("{name}.vex"),
                id,
                VECTOR_INDEX_CODEC,
                VECTOR_INDEX_VERSION,
            )?;
            Some(VectorIndexReader::open(&vex)?)
        } else {
            None
        };

        let live = match info.live_docs_file() {
            Some(file) => {
                let mut input =
                    ChecksumIndexInput::new(directory.open_input(&file, IOContext::DEFAULT)?);
                check_index_header(
                    &mut input,
                    live_docs::LIVE_DOCS_CODEC,
                    live_docs::LIVE_DOCS_VERSION,
                    live_docs::LIVE_DOCS_VERSION,
                    id,
                    &long_to_base36(info.del_gen()),
                )?;
                let live = live_docs::read(&mut input, info.max_doc() as usize)?;
                check_footer(&mut input)?;
                if live.len() != info.max_doc() as usize {
                    return Err(crate::error::Error::corrupt(format!(
                        "live docs length {} does not match maxDoc {}",
                        live.len(),
                        info.max_doc()
                    )));
                }
                live
            }
            None => vec![true; info.max_doc() as usize],
        };

        Ok(SegmentReader {
            info: info.clone(),
            field_infos,
            postings,
            terms,
            stored,
            norms,
            term_vectors,
            doc_values,
            points,
            vectors,
            graph,
            live,
            doc_base,
        })
    }

    fn max_doc(&self) -> i32 {
        self.info.max_doc()
    }

    fn is_live(&self, local: usize) -> bool {
        self.live.get(local).copied().unwrap_or(false)
    }

    fn num_live(&self) -> i32 {
        self.live.iter().filter(|&&alive| alive).count() as i32
    }

    fn contains(&self, doc_id: i32) -> bool {
        doc_id >= self.doc_base && doc_id < self.doc_base + self.max_doc()
    }
}

/// A read-only view over a committed index.
pub struct IndexReader {
    directory: Box<dyn Directory>,
    segment_infos: SegmentInfos,
    segments: Vec<SegmentReader>,
}

impl IndexReader {
    /// Opens the newest commit in `directory`.
    ///
    /// A directory without a commit is opened as an empty index.
    pub fn open(directory: Box<dyn Directory>) -> Result<IndexReader> {
        let segment_infos = read_latest(&*directory)?.unwrap_or_default();
        let mut segments = Vec::new();
        let mut doc_base = 0;
        for info in segment_infos.segments() {
            // A segment may be stored as a compound file; serve its sub-files
            // from the `.cfs` transparently.
            let segment_directory: Box<dyn Directory> =
                if directory.file_exists(&compound_entries_file_name(info.name())) {
                    Box::new(CompoundDirectory::open(directory.clone_box(), info.name())?)
                } else {
                    directory.clone_box()
                };
            segments.push(SegmentReader::open(&*segment_directory, info, doc_base)?);
            doc_base += info.max_doc();
        }
        Ok(IndexReader {
            directory,
            segment_infos,
            segments,
        })
    }

    /// The commit this reader is pinned to.
    pub fn segment_infos(&self) -> &SegmentInfos {
        &self.segment_infos
    }

    /// The user data attached to the commit this reader opened.
    pub fn user_data(&self) -> &BTreeMap<String, String> {
        self.segment_infos.user_data()
    }

    /// The number of segments.
    pub fn num_segments(&self) -> usize {
        self.segments.len()
    }

    /// The total number of documents in the index, including deleted ones.
    pub fn max_doc(&self) -> i32 {
        self.segments.iter().map(SegmentReader::max_doc).sum()
    }

    /// The number of live (not deleted) documents in the index.
    pub fn num_docs(&self) -> i32 {
        self.segments.iter().map(SegmentReader::num_live).sum()
    }

    /// Whether a document has been deleted.
    pub fn is_deleted(&self, doc_id: i32) -> bool {
        match self.segment_for(doc_id) {
            Some(segment) => !segment.is_live((doc_id - segment.doc_base) as usize),
            None => true,
        }
    }

    /// A global live-docs bitmap, one entry per document up to [`max_doc`].
    ///
    /// [`max_doc`]: IndexReader::max_doc
    pub fn live_docs(&self) -> Vec<bool> {
        let mut live = Vec::with_capacity(self.max_doc() as usize);
        for segment in &self.segments {
            live.extend_from_slice(&segment.live);
        }
        live
    }

    /// `(segment name, first global doc id, document count)` for each segment.
    pub fn segment_ranges(&self) -> Vec<(String, i32, i32)> {
        self.segments
            .iter()
            .map(|segment| {
                (
                    segment.info.name().to_string(),
                    segment.doc_base,
                    segment.info.max_doc(),
                )
            })
            .collect()
    }

    /// The live-docs bitmap of segment `index`, if it exists.
    pub fn segment_live_docs(&self, index: usize) -> Option<&[bool]> {
        self.segments
            .get(index)
            .map(|segment| segment.live.as_slice())
    }

    /// The field infos of the first segment, if any.
    pub fn field_infos(&self) -> Option<&FieldInfos> {
        self.segments.first().map(|segment| &segment.field_infos)
    }

    /// Looks up a field's info in the first segment that defines it.
    pub fn field_info(&self, name: &str) -> Option<&FieldInfo> {
        self.segments
            .iter()
            .find_map(|segment| segment.field_infos.field_info(name))
    }

    /// Every field name present in the index, sorted.
    pub fn field_names(&self) -> Vec<String> {
        let mut names = BTreeSet::new();
        for segment in &self.segments {
            for info in segment.field_infos.as_slice() {
                names.insert(info.name().to_string());
            }
        }
        names.into_iter().collect()
    }

    /// The BKD configuration of a points field, if the index has one.
    pub fn points_config(&self, field: &str) -> Option<BKDConfig> {
        for segment in &self.segments {
            let Some(points) = &segment.points else {
                continue;
            };
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            if let Some(reader) = points.reader(info.number()) {
                return Some(reader.config());
            }
        }
        None
    }

    /// Visits every point of `field` inside the inclusive packed range
    /// `[min, max]`, passing global document ids to `visitor`.
    ///
    /// `min` and `max` are packed points `num_dims * bytes_per_dim` bytes long
    /// (see [`points_config`](IndexReader::points_config)). Deleted documents
    /// are skipped, and the visitor returns `false` to stop.
    pub fn points_intersect(
        &self,
        field: &str,
        min: &[u8],
        max: &[u8],
        visitor: &mut impl FnMut(i32, &[u8]) -> bool,
    ) {
        for segment in &self.segments {
            let Some(points) = &segment.points else {
                continue;
            };
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let base = segment.doc_base;
            points.intersect(info.number(), min, max, &mut |local, value| {
                if segment.is_live(local as usize) {
                    visitor(base + local, value)
                } else {
                    true
                }
            });
        }
    }

    /// Walks every points tree of `field` with a cell-aware visitor.
    ///
    /// Mirrors Lucene's `LeafReader.getPointValues(field).intersect(visitor)`:
    /// the visitor sees one cell at a time and decides whether to prune it,
    /// accept every document under it, or inspect its points. Deleted documents
    /// are skipped and document ids are translated to the global space, so the
    /// visitor can compare them directly against
    /// [`live_docs`](IndexReader::live_docs).
    pub fn points_intersect_visitor(&self, field: &str, visitor: &mut impl IntersectVisitor) {
        for segment in &self.segments {
            let Some(points) = &segment.points else {
                continue;
            };
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let mut adapter = SegmentIntersectVisitor {
                inner: visitor,
                live: &segment.live,
                base: segment.doc_base,
            };
            points.intersect_visitor(info.number(), &mut adapter);
        }
    }

    /// Every `(global doc, packed value)` point of `field`, sorted by document.
    pub fn points(&self, field: &str) -> Vec<(i32, Vec<u8>)> {
        let Some(config) = self.points_config(field) else {
            return Vec::new();
        };
        let bytes = config.bytes_per_point();
        let min = vec![0u8; bytes];
        let max = vec![0xFFu8; bytes];
        let mut points = Vec::new();
        self.points_intersect(field, &min, &max, &mut |doc, value| {
            points.push((doc, value.to_vec()));
            true
        });
        points.sort_by_key(|(doc, _)| *doc);
        points
    }

    /// Every document's dense vector for `field`, indexed by global document
    /// id, or `None` when `field` is not a vector field.
    ///
    /// A document that has no vector for the field (or is deleted) holds
    /// `None`.
    pub fn vector_values(&self, field: &str) -> Option<Vec<Option<Vec<f32>>>> {
        let mut found = false;
        let mut values: Vec<Option<Vec<f32>>> = vec![None; self.max_doc() as usize];
        for segment in &self.segments {
            let Some(reader) = &segment.vectors else {
                continue;
            };
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let number = info.number();
            if reader.dims(number).is_none() {
                continue;
            }
            found = true;
            let base = segment.doc_base;
            for local in 0..segment.max_doc() {
                if !segment.is_live(local as usize) {
                    continue;
                }
                if let Some(vector) = reader.vector(number, local) {
                    values[(base + local) as usize] = Some(vector);
                }
            }
        }
        found.then_some(values)
    }

    /// The `k` documents nearest `query` in `field`, in ascending document order.
    pub fn knn_search(
        &self,
        field: &str,
        query: &[f32],
        k: usize,
        ef: usize,
    ) -> Result<Vec<(i32, f32)>> {
        self.knn_search_filtered(field, query, k, ef, None)
    }

    /// The `k` documents nearest a **byte** `query` in `field`, Lucene's
    /// `KnnByteVectorQuery`.
    ///
    /// The samples of `query` are converted to the internal `f32` value each
    /// `i8` represents, then scored with the field's byte arithmetic; see
    /// [`knn_search_filtered`](Self::knn_search_filtered) for the search
    /// contract.
    pub fn knn_byte_search(
        &self,
        field: &str,
        query: &[i8],
        k: usize,
        ef: usize,
    ) -> Result<Vec<(i32, f32)>> {
        self.knn_byte_search_filtered(field, query, k, ef, None)
    }

    /// The `k` documents nearest a **byte** `query` in `field` that are in
    /// `allowed`.
    pub fn knn_byte_search_filtered(
        &self,
        field: &str,
        query: &[i8],
        k: usize,
        ef: usize,
        allowed: Option<&BTreeSet<i32>>,
    ) -> Result<Vec<(i32, f32)>> {
        let query: Vec<f32> = query.iter().map(|&sample| f32::from(sample)).collect();
        self.knn_search_filtered(field, &query, k, ef, allowed)
    }

    /// The `k` documents nearest a **half-precision** `query` in `field`.
    ///
    /// Each sample of `query` is narrowed to a half and widened back, so the
    /// comparison uses the same half precision the field stores; see
    /// [`knn_search_filtered`](Self::knn_search_filtered) for the search
    /// contract.
    pub fn knn_float16_search(
        &self,
        field: &str,
        query: &[f32],
        k: usize,
        ef: usize,
    ) -> Result<Vec<(i32, f32)>> {
        self.knn_float16_search_filtered(field, query, k, ef, None)
    }

    /// The `k` documents nearest a **half-precision** `query` in `field` that
    /// are in `allowed`.
    pub fn knn_float16_search_filtered(
        &self,
        field: &str,
        query: &[f32],
        k: usize,
        ef: usize,
        allowed: Option<&BTreeSet<i32>>,
    ) -> Result<Vec<(i32, f32)>> {
        let query: Vec<f32> = query
            .iter()
            .map(|&sample| f16_bits_to_f32(f32_to_f16_bits(sample)))
            .collect();
        self.knn_search_filtered(field, &query, k, ef, allowed)
    }

    /// The `k` documents nearest `query` in `field` that are in `allowed`.
    ///
    /// Each segment is searched through its HNSW graph when the segment has one,
    /// and by a flat scan of its vectors otherwise, so an index written without a
    /// graph still answers. `ef` is the search beam width (graph path only).
    ///
    /// When `allowed` is `Some`, only documents whose *global* id is in the set
    /// are scored — but the graph walk still travels through rejected nodes, so a
    /// filtered query does not fall back to a full scan. `None` admits every
    /// document.
    ///
    /// The result holds global document ids scored by the field's similarity
    /// function, truncated to the `k` best; a deleted document, a document not in
    /// `allowed`, or one with no vector for the field is never returned. A
    /// non-vector field yields an empty result, and a query whose length differs
    /// from the field's dimensions is an illegal argument.
    pub fn knn_search_filtered(
        &self,
        field: &str,
        query: &[f32],
        k: usize,
        ef: usize,
        allowed: Option<&BTreeSet<i32>>,
    ) -> Result<Vec<(i32, f32)>> {
        if k == 0 {
            return Ok(Vec::new());
        }
        let mut scored: Vec<(i32, f32)> = Vec::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let Some(similarity) = info.vector_similarity() else {
                continue;
            };
            let Some(dims) = info.vector_dimensions() else {
                continue;
            };
            let encoding = info.vector_encoding().unwrap_or(VectorEncoding::Float32);
            if query.len() != dims {
                return Err(Error::illegal_argument(format!(
                    "query vector has {} dimensions but field \"{field}\" has {dims}",
                    query.len()
                )));
            }
            let number = info.number();
            let vectors = segment.vectors.as_ref();
            let base = segment.doc_base;

            // A global document id is admissible when it is live and, if a
            // filter is present, allowed.
            let admits = |local: i32| -> bool {
                segment.is_live(local as usize)
                    && allowed.is_none_or(|allowed| allowed.contains(&(base + local)))
            };

            // The graph keys its nodes by segment-local document id; the
            // similarity score is negated to form a distance (lower is closer).
            if let Some(graph) = &segment.graph
                && graph.node_count(number).is_some_and(|count| count > 0)
            {
                let distance = |local: i32| -> f32 {
                    match vectors.and_then(|reader| reader.vector(number, local)) {
                        Some(vector) => -similarity.compare_values(encoding, &vector, query),
                        None => f32::INFINITY,
                    }
                };
                let accept = |local: i32| admits(local);
                for (local, distance) in graph.search_filtered(number, k, ef, &distance, &accept) {
                    scored.push((base + local, -distance));
                }
                continue;
            }

            // Flat fallback: score every admissible document's vector.
            for local in 0..segment.max_doc() {
                if !admits(local) {
                    continue;
                }
                if let Some(vector) = vectors.and_then(|reader| reader.vector(number, local)) {
                    scored.push((
                        base + local,
                        similarity.compare_values(encoding, &vector, query),
                    ));
                }
            }
        }

        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        scored.truncate(k);
        scored.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(scored)
    }

    /// Every document whose similarity to `query` in `field` is at least
    /// `result_similarity`, scored by that similarity, in ascending document
    /// order.
    ///
    /// Lucene's `FloatVectorSimilarityQuery` (and its byte and half-precision
    /// siblings). Unlike [`knn_search_filtered`](Self::knn_search_filtered) it
    /// takes no `k`: every document above the threshold is returned, so the
    /// result set is exhaustive. The scan is flat — each live vector of the
    /// field is scored — which is exact but ignores any HNSW graph.
    ///
    /// A non-vector field yields an empty result, and a query whose length
    /// differs from the field's dimensions is an illegal argument.
    pub fn vector_similarity_search(
        &self,
        field: &str,
        query: &[f32],
        result_similarity: f32,
        allowed: Option<&BTreeSet<i32>>,
    ) -> Result<Vec<(i32, f32)>> {
        let mut scored: Vec<(i32, f32)> = Vec::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let Some(similarity) = info.vector_similarity() else {
                continue;
            };
            let Some(dims) = info.vector_dimensions() else {
                continue;
            };
            let encoding = info.vector_encoding().unwrap_or(VectorEncoding::Float32);
            if query.len() != dims {
                return Err(Error::illegal_argument(format!(
                    "query vector has {} dimensions but field \"{field}\" has {dims}",
                    query.len()
                )));
            }
            let number = info.number();
            let vectors = segment.vectors.as_ref();
            let base = segment.doc_base;
            for local in 0..segment.max_doc() {
                if !segment.is_live(local as usize) {
                    continue;
                }
                if allowed.is_some_and(|allowed| !allowed.contains(&(base + local))) {
                    continue;
                }
                if let Some(vector) = vectors.and_then(|reader| reader.vector(number, local)) {
                    let score = similarity.compare_values(encoding, &vector, query);
                    if score >= result_similarity {
                        scored.push((base + local, score));
                    }
                }
            }
        }
        scored.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(scored)
    }

    /// Every distinct term indexed for `field`, sorted.
    pub fn terms(&self, field: &str) -> Vec<String> {
        let mut terms = BTreeSet::new();
        for segment in &self.segments {
            if let Some(info) = segment.field_infos.field_info(field)
                && let Some(mut iter) = segment.terms.terms_enum(info.number())
            {
                while let Ok(Some((term, _))) = iter.next() {
                    terms.insert(term);
                }
            }
        }
        terms.into_iter().collect()
    }

    /// The smallest term of `field` at or after `term` in byte order, across
    /// every segment, or `None` when no such term exists.
    pub fn seek_ceil(&self, field: &str, term: &str) -> Option<String> {
        let mut best: Option<String> = None;
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let Some(mut iter) = segment.terms.terms_enum(info.number()) else {
                continue;
            };
            if let Ok(Some((found, _))) = iter.seek_ceil(term)
                && best
                    .as_deref()
                    .is_none_or(|current| found.as_str() < current)
            {
                best = Some(found);
            }
        }
        best
    }

    /// The distinct terms of `field` that start with `prefix`, in byte order.
    ///
    /// Lucene's `PrefixQuery` expansion: seek the FST to `prefix`, then walk
    /// forward while the terms still share the prefix.
    pub fn terms_with_prefix(&self, field: &str, prefix: &str) -> Vec<String> {
        let mut terms = BTreeSet::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let Some(mut iter) = segment.terms.terms_enum(info.number()) else {
                continue;
            };
            let mut entry = match iter.seek_ceil(prefix) {
                Ok(entry) => entry,
                Err(_) => continue,
            };
            while let Some((term, _)) = entry {
                if !term.starts_with(prefix) {
                    break;
                }
                terms.insert(term);
                entry = match iter.next() {
                    Ok(entry) => entry,
                    Err(_) => break,
                };
            }
        }
        terms.into_iter().collect()
    }

    fn segment_for(&self, doc_id: i32) -> Option<&SegmentReader> {
        self.segments
            .iter()
            .find(|segment| segment.contains(doc_id))
    }

    /// The stored fields of a live document, in insertion order.
    pub fn document(&self, doc_id: i32) -> Option<&[(String, String)]> {
        let segment = self.segment_for(doc_id)?;
        let local = (doc_id - segment.doc_base) as usize;
        if !segment.is_live(local) {
            return None;
        }
        segment.stored.get(local).map(Vec::as_slice)
    }

    /// The value of the first stored field called `name` in a document.
    pub fn stored_field(&self, doc_id: i32, name: &str) -> Option<&str> {
        self.document(doc_id)?
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.as_str())
    }

    /// Global document ids that contain `term` in `field`, ascending.
    pub fn postings(&self, field: &str, term: &str) -> Result<Vec<i32>> {
        let mut docs = Vec::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let number = info.number();
            let Some(term_info) = segment.terms.term_info(number, term) else {
                continue;
            };
            for posting in &segment.postings.postings(number, &term_info)? {
                if segment.is_live(posting.doc as usize) {
                    docs.push(segment.doc_base + posting.doc);
                }
            }
        }
        docs.sort_unstable();
        Ok(docs)
    }

    /// Global document ids and frequencies for `term` in `field`, ascending.
    pub fn term_frequencies(&self, field: &str, term: &str) -> Result<Vec<(i32, i32)>> {
        let mut entries = Vec::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let number = info.number();
            let Some(term_info) = segment.terms.term_info(number, term) else {
                continue;
            };
            for posting in &segment.postings.postings(number, &term_info)? {
                if segment.is_live(posting.doc as usize) {
                    entries.push((segment.doc_base + posting.doc, posting.freq));
                }
            }
        }
        entries.sort_unstable_by_key(|&(doc, _)| doc);
        Ok(entries)
    }

    /// Global document ids, frequencies and positions for `term`, ascending.
    pub fn postings_detailed(&self, field: &str, term: &str) -> Result<Vec<(i32, i32, Vec<i32>)>> {
        let mut entries = Vec::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let number = info.number();
            let Some(term_info) = segment.terms.term_info(number, term) else {
                continue;
            };
            for posting in segment.postings.postings(number, &term_info)? {
                if segment.is_live(posting.doc as usize) {
                    entries.push((
                        segment.doc_base + posting.doc,
                        posting.freq,
                        posting.positions,
                    ));
                }
            }
        }
        entries.sort_unstable_by_key(|&(doc, _, _)| doc);
        Ok(entries)
    }

    /// Global postings for `term`, including per-position payloads, ascending
    /// by document id.
    ///
    /// Unlike [`postings_detailed`](IndexReader::postings_detailed), which
    /// drops payloads, this returns the whole [`Posting`] record with the
    /// document id rebased to the global doc space.
    pub fn postings_with_payloads(&self, field: &str, term: &str) -> Result<Vec<Posting>> {
        let mut entries = Vec::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let number = info.number();
            let Some(term_info) = segment.terms.term_info(number, term) else {
                continue;
            };
            for mut posting in segment.postings.postings(number, &term_info)? {
                if segment.is_live(posting.doc as usize) {
                    posting.doc += segment.doc_base;
                    entries.push(posting);
                }
            }
        }
        entries.sort_unstable_by_key(|posting| posting.doc);
        Ok(entries)
    }

    /// The number of documents that contain `term` in `field`.
    pub fn doc_freq(&self, field: &str, term: &str) -> i32 {
        let mut total = 0;
        for segment in &self.segments {
            if let Some(info) = segment.field_infos.field_info(field)
                && let Some(term_info) = segment.terms.term_info(info.number(), term)
            {
                total += term_info.doc_freq;
            }
        }
        total
    }

    /// The number of times `term` occurs in `field` across the collection,
    /// Lucene's `totalTermFreq`.
    ///
    /// Only live documents contribute, so a deleted document's occurrences are
    /// not counted (Lucene's value includes them).
    pub fn total_term_freq(&self, field: &str, term: &str) -> i64 {
        let mut total = 0;
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let number = info.number();
            let Some(term_info) = segment.terms.term_info(number, term) else {
                continue;
            };
            let Ok(postings) = segment.postings.postings(number, &term_info) else {
                continue;
            };
            for posting in postings {
                if segment.is_live(posting.doc as usize) {
                    total += i64::from(posting.freq);
                }
            }
        }
        total
    }

    /// The summed field length across all documents, used for average length.
    ///
    /// When a field has norms, their byte values are summed; otherwise each
    /// document is treated as length one.
    pub fn field_length_sum(&self, field: &str) -> i64 {
        let mut total = 0;
        for segment in &self.segments {
            if let Some(info) = segment.field_infos.field_info(field) {
                if let Some(bytes) = segment.norms.get(&info.number()) {
                    total += bytes.iter().map(|&byte| i64::from(byte)).sum::<i64>();
                } else {
                    total += i64::from(segment.max_doc());
                }
            }
        }
        total
    }

    /// The stored norm byte for a live document's field, if the field has norms.
    pub fn norms(&self, doc_id: i32, field: &str) -> Option<u8> {
        let segment = self.segment_for(doc_id)?;
        let number = segment.field_infos.field_info(field)?.number();
        let local = (doc_id - segment.doc_base) as usize;
        if !segment.is_live(local) {
            return None;
        }
        segment
            .norms
            .get(&number)
            .and_then(|bytes| bytes.get(local))
            .copied()
    }

    /// A live document's term vector for `field`, if the field has term vectors.
    pub fn term_vector(&self, doc_id: i32, field: &str) -> Option<&TermVector> {
        let segment = self.segment_for(doc_id)?;
        let local = (doc_id - segment.doc_base) as usize;
        if !segment.is_live(local) {
            return None;
        }
        let number = segment.field_infos.field_info(field)?.number();
        segment
            .term_vectors
            .get(&number)
            .and_then(|docs| docs.get(local))
    }

    /// The numeric doc value of a live document's field.
    pub fn numeric_doc_value(&self, doc_id: i32, field: &str) -> Option<i64> {
        match self.doc_value_column(doc_id, field)? {
            (DocValuesColumn::Numeric(values), local) => values.get(local).copied().flatten(),
            _ => None,
        }
    }

    /// The value used to sort a document by `field`, Lucene's numeric sort
    /// source.
    ///
    /// Numeric doc values take precedence. Otherwise, when `field` is a
    /// single-dimension points field, the minimum of the document's decoded
    /// packed points is returned: a 4-byte int via
    /// [`sortable_bytes_to_int`](crate::util::numeric::sortable_bytes_to_int) or
    /// an 8-byte long via
    /// [`sortable_bytes_to_long`](crate::util::numeric::sortable_bytes_to_long).
    /// Multi-dimension points fields, and widths other than 4 or 8 bytes, yield
    /// `None`, as Lucene does not support sorting them.
    pub fn numeric_sort_value(&self, doc_id: i32, field: &str) -> Option<i64> {
        self.numeric_sort_values_impl(field)
            .get(doc_id as usize)
            .copied()
            .flatten()
    }

    /// Every document's [`numeric_sort_value`](IndexReader::numeric_sort_value)
    /// for `field`, a dense vector indexed by global document id.
    ///
    /// The doc-values-over-points precedence and the single-dimension/width
    /// guards match [`numeric_sort_value`](IndexReader::numeric_sort_value); both
    /// methods are computed together so they cannot diverge.
    pub fn numeric_sort_values(&self, field: &str) -> Vec<Option<i64>> {
        self.numeric_sort_values_impl(field)
    }

    /// Builds the dense sort-value column shared by [`numeric_sort_value`] and
    /// [`numeric_sort_values`].
    ///
    /// A single points pass records each document's minimum point; a single
    /// doc-values pass then overwrites any document that also has numeric doc
    /// values.
    ///
    /// [`numeric_sort_value`]: IndexReader::numeric_sort_value
    /// [`numeric_sort_values`]: IndexReader::numeric_sort_values
    fn numeric_sort_values_impl(&self, field: &str) -> Vec<Option<i64>> {
        let mut values: Vec<Option<i64>> = vec![None; self.max_doc() as usize];
        if let Some(config) = self.points_config(field)
            && config.num_dims == 1
            && matches!(config.bytes_per_dim, 4 | 8)
        {
            for (doc, packed) in self.points(field) {
                let point = if config.bytes_per_dim == 4 {
                    i64::from(sortable_bytes_to_int(&packed))
                } else {
                    sortable_bytes_to_long(&packed)
                };
                let slot = &mut values[doc as usize];
                *slot = Some(match *slot {
                    Some(current) => current.min(point),
                    None => point,
                });
            }
        }
        for (doc, slot) in values.iter_mut().enumerate() {
            if let Some(value) = self.numeric_doc_value(doc as i32, field) {
                *slot = Some(value);
            }
        }
        values
    }

    /// The binary doc value of a live document's field.
    pub fn binary_doc_value(&self, doc_id: i32, field: &str) -> Option<&[u8]> {
        match self.doc_value_column(doc_id, field)? {
            (DocValuesColumn::Binary(values), local) => values.get(local).map(Vec::as_slice),
            _ => None,
        }
    }

    /// The sorted doc value of a live document's field, if it has one.
    pub fn sorted_doc_value(&self, doc_id: i32, field: &str) -> Option<&str> {
        match self.doc_value_column(doc_id, field)? {
            (
                DocValuesColumn::Sorted {
                    dictionary,
                    ordinals,
                },
                local,
            ) => {
                let ordinal = *ordinals.get(local)?;
                if ordinal < 0 {
                    None
                } else {
                    dictionary.get(ordinal as usize).map(String::as_str)
                }
            }
            _ => None,
        }
    }

    /// The sorted numeric doc values of a live document's field, ascending.
    pub fn sorted_numeric_doc_values(&self, doc_id: i32, field: &str) -> Vec<i64> {
        match self.doc_value_column(doc_id, field) {
            Some((DocValuesColumn::SortedNumeric(values), local)) => {
                values.get(local).cloned().unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// The sorted set doc values of a live document's field, ascending.
    pub fn sorted_set_doc_values(&self, doc_id: i32, field: &str) -> Vec<&str> {
        match self.doc_value_column(doc_id, field) {
            Some((
                DocValuesColumn::SortedSet {
                    dictionary,
                    ordinals,
                },
                local,
            )) => ordinals
                .get(local)
                .map(|ordinals| {
                    ordinals
                        .iter()
                        .filter_map(|&ordinal| usize::try_from(ordinal).ok())
                        .filter_map(|ordinal| dictionary.get(ordinal).map(String::as_str))
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The doc values column of a live document's field, with its local id.
    fn doc_value_column(&self, doc_id: i32, field: &str) -> Option<(&DocValuesColumn, usize)> {
        let segment = self.segment_for(doc_id)?;
        let local = (doc_id - segment.doc_base) as usize;
        if !segment.is_live(local) {
            return None;
        }
        let number = segment.field_infos.field_info(field)?.number();
        segment
            .doc_values
            .get(&number)
            .map(|column| (column, local))
    }

    /// Streams `term`'s postings across every segment, in ascending global
    /// document order and skipping deleted documents. Lucene's
    /// `MultiPostingsEnum` over a reader's leaves.
    pub fn postings_enum(&self, field: &str, term: &str) -> Result<Option<MergedPostingsEnum<'_>>> {
        let mut segments = Vec::new();
        for segment in &self.segments {
            let Some(info) = segment.field_infos.field_info(field) else {
                continue;
            };
            let number = info.number();
            let Some(term_info) = segment.terms.term_info(number, term) else {
                continue;
            };
            segments.push(SegmentCursor {
                cursor: segment.postings.postings_enum(number, &term_info)?,
                doc_base: segment.doc_base,
                live: &segment.live,
                current: None,
            });
        }
        if segments.is_empty() {
            return Ok(None);
        }
        let mut merged = MergedPostingsEnum {
            segments,
            current: None,
            doc: None,
            started: false,
        };
        merged.prime()?;
        Ok(Some(merged))
    }

    /// Releases the directory.
    pub fn close(&self) -> Result<()> {
        self.directory.close()
    }

    /// The generation of the commit this reader is pinned to.
    pub fn generation(&self) -> i64 {
        self.segment_infos.generation()
    }

    /// The index version this reader is pinned to.
    pub fn version(&self) -> i64 {
        self.segment_infos.version()
    }

    /// The commit's random identifier.
    pub fn index_id(&self) -> &[u8; crate::util::constants::ID_LENGTH] {
        self.segment_infos.id()
    }

    /// Whether any document has been deleted.
    pub fn has_deletions(&self) -> bool {
        self.num_docs() != self.max_doc()
    }

    /// Re-opens the index at its latest commit.
    ///
    /// Near-real-time readers can poll this to pick up commits made after they
    /// were opened.
    pub fn reopen(&self) -> Result<IndexReader> {
        IndexReader::open(self.directory.clone_box())
    }
}

/// A streaming cursor merging one term's postings across a reader's segments,
/// yielding documents in ascending global order and skipping deletions.
pub struct MergedPostingsEnum<'a> {
    segments: Vec<SegmentCursor<'a>>,
    current: Option<usize>,
    doc: Option<i32>,
    started: bool,
}

/// One segment's contribution to a [`MergedPostingsEnum`].
struct SegmentCursor<'a> {
    cursor: Lucene104PostingsEnum<'a>,
    doc_base: i32,
    live: &'a [bool],
    /// The segment's next live document as a global id, or `None` at its end.
    current: Option<i32>,
}

impl SegmentCursor<'_> {
    /// Advances this segment to its next live document.
    fn advance(&mut self) -> Result<()> {
        while let Some(local) = self.cursor.next_doc()? {
            if self.live.get(local as usize).copied().unwrap_or(false) {
                self.current = Some(self.doc_base + local);
                return Ok(());
            }
        }
        self.current = None;
        Ok(())
    }

    /// Advances this segment to its first live document `>= global_target`.
    fn advance_to(&mut self, mut global_target: i32) -> Result<()> {
        loop {
            match self.cursor.advance(global_target - self.doc_base)? {
                Some(local) if self.live.get(local as usize).copied().unwrap_or(false) => {
                    self.current = Some(self.doc_base + local);
                    return Ok(());
                }
                Some(local) => global_target = self.doc_base + local + 1,
                None => {
                    self.current = None;
                    return Ok(());
                }
            }
        }
    }
}

impl MergedPostingsEnum<'_> {
    /// Positions every segment on its first live document.
    fn prime(&mut self) -> Result<()> {
        for segment in &mut self.segments {
            segment.advance()?;
        }
        Ok(())
    }

    /// Selects the segment holding the smallest pending document.
    fn pick_min(&mut self) {
        let mut best: Option<(usize, i32)> = None;
        for (index, segment) in self.segments.iter().enumerate() {
            if let Some(doc) = segment.current
                && best.is_none_or(|(_, current)| doc < current)
            {
                best = Some((index, doc));
            }
        }
        self.current = best.map(|(index, _)| index);
        self.doc = best.map(|(_, doc)| doc);
    }

    /// The current global document id, or `None` before the first [`next_doc`]
    /// and once exhausted.
    ///
    /// [`next_doc`]: MergedPostingsEnum::next_doc
    pub fn doc_id(&self) -> Option<i32> {
        self.doc
    }

    /// The current document's term frequency, or `0` when exhausted.
    pub fn freq(&self) -> i32 {
        self.current
            .map_or(0, |index| self.segments[index].cursor.freq())
    }

    /// Advances to the next document, or `None` at the end.
    pub fn next_doc(&mut self) -> Result<Option<i32>> {
        // The segments are primed on their first live document, so the very
        // first call selects among them rather than advancing past them.
        if self.started {
            if let Some(index) = self.current {
                self.segments[index].advance()?;
            }
        } else {
            self.started = true;
        }
        self.pick_min();
        Ok(self.doc)
    }

    /// Advances to the first live document `>= target`, or `None` at the end.
    ///
    /// Only the segments still behind `target` are advanced; the rest keep their
    /// pending document, so the result is the smallest live document at or after
    /// `target`.
    pub fn advance(&mut self, target: i32) -> Result<Option<i32>> {
        for segment in &mut self.segments {
            if segment.current.is_some_and(|doc| doc < target) {
                segment.advance_to(target)?;
            }
        }
        self.started = true;
        self.pick_min();
        Ok(self.doc)
    }

    /// The next position of the current document, or `None` when exhausted.
    pub fn next_position(&mut self) -> Result<Option<i32>> {
        match self.current {
            Some(index) => self.segments[index].cursor.next_position(),
            None => Ok(None),
        }
    }
}
