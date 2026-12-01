//! Index writing and reading.
//!
//! Mirrors Lucene's `org.apache.lucene.index` package.

pub mod deletion_policy;
pub mod field_info;
pub mod field_infos;
pub mod index_config;
pub mod index_reader;
pub mod index_writer;
pub mod merge;
pub mod merge_policy;
pub mod point_values;
pub mod segment_info;
pub mod segment_infos;
pub mod segment_writer;
pub mod vector_encoding;
pub mod vector_similarity;

pub use deletion_policy::{
    IndexDeletionPolicy, KeepLastNCommitsDeletionPolicy, KeepOnlyLastCommitDeletionPolicy,
    SnapshotDeletionPolicy, list_commits,
};
pub use field_info::{DocValuesType, FieldInfo, IndexOptions};
pub use field_infos::{
    FIELD_INFOS_CODEC, FIELD_INFOS_VERSION, FieldInfos, FieldInfosBuilder, FieldNumbers,
};
pub use index_config::{IndexWriterConfig, OpenMode};
pub use index_reader::IndexReader;
pub use index_writer::{IndexWriter, WRITE_LOCK_NAME};
pub use merge::merge_segments;
pub use merge_policy::{LogMergePolicy, MergePolicy, NoMergePolicy, TieredMergePolicy};
pub use point_values::Relation;
pub use segment_info::{SEGMENT_INFO_CODEC, SEGMENT_INFO_VERSION, SegmentInfo};
pub use segment_infos::{
    SEGMENTS_CODEC, SEGMENTS_VERSION, SegmentInfos, find_all_segments_files,
    find_latest_segments_file, read_latest, segments_file_name, sorted_segments_files,
};
pub use segment_writer::{SegmentData, SegmentWriter};
pub use vector_encoding::VectorEncoding;
pub use vector_similarity::VectorSimilarityFunction;
