//! Codecs: the on-disk file formats and their framing.
//!
//! Mirrors Lucene's `org.apache.lucene.codecs` package. The entry points here
//! are [`codec_util`], which wraps every codec file in a versioned header and a
//! CRC32 footer, and the [`Codec`] trait, which names a family of formats.

pub mod codec;
pub mod codec_util;

pub use codec::Codec;
pub use codec_util::{
    CODEC_MAGIC, FOOTER_LENGTH, FOOTER_MAGIC, check_footer, check_header, check_index_header,
    footer_length, read_footer, read_index_header, retrieve_checksum, write_footer, write_header,
    write_index_header,
};
