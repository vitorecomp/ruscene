//! Codecs: the on-disk file formats and their framing.
//!
//! Mirrors Lucene's `org.apache.lucene.codecs` package. [`codec_util`] wraps
//! every codec file in a versioned header and a CRC32 footer; the format modules
//! ([`postings`], [`stored_fields`], [`norms`], [`term_vectors`]) encode a
//! segment's inverted index, stored fields, norms and term vectors.

pub mod codec;
pub mod codec_util;
pub mod live_docs;
pub mod norms;
pub mod postings;
pub mod stored_fields;
pub mod term_vectors;

pub use codec::Codec;
pub use codec_util::{
    CODEC_MAGIC, FOOTER_LENGTH, FOOTER_MAGIC, check_footer, check_header, check_index_header,
    footer_length, read_footer, read_index_header, retrieve_checksum, write_footer, write_header,
    write_index_header,
};
pub use postings::{
    FieldPostings, POSTINGS_CODEC, POSTINGS_VERSION, Posting, PostingsReader, TermInfo,
};
pub use term_vectors::{TERM_VECTORS_CODEC, TERM_VECTORS_VERSION, TermVector, TermVectorTerm};
