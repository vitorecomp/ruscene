//! Codecs: the on-disk file formats and their framing.
//!
//! Mirrors Lucene's `org.apache.lucene.codecs` package. [`codec_util`] wraps
//! every codec file in a versioned header and a CRC32 footer; the format modules
//! ([`postings`], [`lucene90_stored_fields`], [`norms`], [`lucene90_term_vectors`],
//! [`lucene90_doc_values`], [`terms_dict`]) encode a segment's inverted index,
//! stored fields, norms, term vectors, columnar doc values and its FST-backed
//! term dictionary.
//!
//! Formats ported to Lucene's exact byte layout advertise their codec through
//! [`codec::Lucene104Codec`]: [`live_docs`] (`.liv`), [`norms`]
//! (`.nvd`/`.nvm`), both built on the [`indexed_disi`] doc-set encoding,
//! [`lucene90_doc_values`] (`.dvd`/`.dvm`/`.dvp`), which shares
//! [`doc_values::DocValuesColumn`] as its in-memory model, and
//! [`lucene90_stored_fields`] (`.fdt`/`.fdx`/`.fdm`), which compresses the
//! stored fields with [`crate::util::lz4`], and [`lucene90_term_vectors`]
//! (`.tvd`/`.tvx`/`.tvm`), which stores each document's term vectors the same
//! way.

pub mod codec;
pub mod codec_util;
pub mod compound;
pub mod doc_values;
pub mod indexed_disi;
pub mod live_docs;
pub mod lucene103_blocktree;
pub mod lucene104_postings;
pub mod lucene90_doc_values;
pub mod lucene90_stored_fields;
pub mod lucene90_term_vectors;
pub mod norms;
pub mod points;
pub mod postings;
pub mod terms_dict;
pub mod vector_index;
pub mod vector_values;

pub use codec::{Codec, Lucene104Codec, by_name as codec_by_name};
pub use codec_util::{
    CODEC_MAGIC, FOOTER_LENGTH, FOOTER_MAGIC, check_footer, check_header, check_index_header,
    footer_length, read_footer, read_index_header, retrieve_checksum, write_footer, write_header,
    write_index_header,
};
pub use compound::{
    COMPOUND_CODEC, COMPOUND_VERSION, CompoundDirectory, compound_data_file_name,
    compound_entries_file_name, read_compound_entries, write_compound_file,
};
pub use doc_values::{DocValuesColumn, sorted_column, sorted_set_column};
pub use indexed_disi::{
    BLOCK_SIZE, DEFAULT_DENSE_RANK_POWER, decode_docs as decode_indexed_disi,
    write_bit_set as write_indexed_disi,
};
pub use lucene90_doc_values::{
    DOC_VALUES_DATA_CODEC, DOC_VALUES_DISI_CODEC, DOC_VALUES_METADATA_CODEC,
};
pub use lucene90_term_vectors::{TermVector, TermVectorTerm};
pub use lucene103_blocktree::{
    BlockTreeTermsEnum, BlockTreeTermsReader, FieldOptions as BlockTreeFieldOptions,
    TERMS_VERSION as BLOCK_TREE_VERSION, TIM_CODEC, TIP_CODEC, TMD_CODEC,
};
pub use lucene104_postings::{
    DOC_CODEC, FieldPostingsOptions, Lucene104PostingsEnum, Lucene104PostingsReader, META_CODEC,
    PAY_CODEC, POS_CODEC,
};
pub use norms::{NORMS_DATA_CODEC, NORMS_METADATA_CODEC, NORMS_VERSION};
pub use points::{
    FieldPoints, POINTS_DATA_CODEC, POINTS_INDEX_CODEC, POINTS_META_CODEC, POINTS_VERSION,
    PointsFiles, PointsReader,
};
pub use postings::{
    FieldPostings, POSTINGS_CODEC, POSTINGS_VERSION, Posting, PostingsEnum, PostingsFiles,
    PostingsReader, TermInfo,
};
pub use terms_dict::{
    FieldTerms, TERMS_CODEC, TERMS_VERSION, TermsDictReader, TermsEnum, TermsFiles, TermsWriter,
};
pub use vector_index::{
    FieldVectorGraph, VECTOR_INDEX_CODEC, VECTOR_INDEX_VERSION, VectorIndexNode, VectorIndexReader,
};
pub use vector_values::{
    FieldVectors, VECTOR_VALUES_CODEC, VECTOR_VALUES_VERSION, VectorValuesFiles, VectorValuesReader,
};
