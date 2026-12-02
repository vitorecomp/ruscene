//! The [`Codec`] abstraction.
//!
//! Mirrors `org.apache.lucene.codecs.Codec`: a named collection of the file
//! formats that make up an index. Each format writes its own codec name into the
//! header of the files it owns (through [`super::codec_util`]); the [`Codec`]
//! is the registry that ties those names to a single index format version.
//!
//! [`Lucene104Codec`] is the first concrete codec. It carries the per-format
//! codec names the indexed files write into their headers, and its own name
//! (`Lucene104`) is the one `segments_N` records for each segment, so the files
//! it writes are recognisable byte-for-byte by a Lucene 10.6 reader.

use std::fmt;

/// A named collection of the file formats that make up an index.
///
/// Lucene's `Codec` is the extension point that decides how postings, doc
/// values, stored fields and the rest are encoded on disk. [`name`](Codec::name)
/// is what gets written into index headers; the per-format accessors return the
/// codec name each format writes into its own file headers.
pub trait Codec: fmt::Debug + Send + Sync {
    /// A short, stable name written into index and file headers, Lucene's
    /// `Codec.getName`.
    fn name(&self) -> &str;

    /// The codec name written into a live docs (`.liv`) header.
    fn live_docs_codec(&self) -> &str;

    /// The codec name written into a norms data (`.nvd`) header.
    fn norms_data_codec(&self) -> &str;

    /// The codec name written into a norms metadata (`.nvm`) header.
    fn norms_metadata_codec(&self) -> &str;

    /// The codec name written into a doc values data (`.dvd`) header.
    fn doc_values_data_codec(&self) -> &str;

    /// The codec name written into a doc values metadata (`.dvm`) header.
    fn doc_values_metadata_codec(&self) -> &str;

    /// The codec name written into a doc values presence (`.dvp`) header.
    fn doc_values_disi_codec(&self) -> &str;

    /// The format name written into a stored fields data (`.fdt`) header.
    fn stored_fields_format_codec(&self) -> &str;

    /// The codec name written into a stored fields index (`.fdx`) header.
    fn stored_fields_index_codec(&self) -> &str;

    /// The codec name written into a stored fields metadata (`.fdm`) header.
    fn stored_fields_meta_codec(&self) -> &str;

    /// The format name written into a term vectors data (`.tvd`) header.
    fn term_vectors_format_codec(&self) -> &str;

    /// The codec name written into a term vectors index (`.tvx`) header.
    fn term_vectors_index_codec(&self) -> &str;

    /// The codec name written into a term vectors metadata (`.tvm`) header.
    fn term_vectors_meta_codec(&self) -> &str;

    /// The codec name written into a field infos (`.fnm`) header.
    fn field_infos_codec(&self) -> &str;
}

/// Lucene's `Lucene104Codec`, the default codec for Lucene 10.4+ indexes.
///
/// The name is what `segments_N` records for a segment, and the per-format
/// accessors return the codec name each format writes into its own file headers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lucene104Codec;

impl Lucene104Codec {
    /// The codec name (`Codec.getName`).
    pub const NAME: &'static str = "Lucene104";

    /// Creates the codec.
    pub fn new() -> Self {
        Lucene104Codec
    }
}

impl Codec for Lucene104Codec {
    fn name(&self) -> &str {
        Self::NAME
    }

    fn live_docs_codec(&self) -> &str {
        super::live_docs::LIVE_DOCS_CODEC
    }

    fn norms_data_codec(&self) -> &str {
        super::norms::NORMS_DATA_CODEC
    }

    fn norms_metadata_codec(&self) -> &str {
        super::norms::NORMS_METADATA_CODEC
    }

    fn doc_values_data_codec(&self) -> &str {
        super::lucene90_doc_values::DOC_VALUES_DATA_CODEC
    }

    fn doc_values_metadata_codec(&self) -> &str {
        super::lucene90_doc_values::DOC_VALUES_METADATA_CODEC
    }

    fn doc_values_disi_codec(&self) -> &str {
        super::lucene90_doc_values::DOC_VALUES_DISI_CODEC
    }

    fn stored_fields_format_codec(&self) -> &str {
        super::lucene90_stored_fields::STORED_FIELDS_FORMAT_NAME
    }

    fn stored_fields_index_codec(&self) -> &str {
        super::lucene90_stored_fields::STORED_FIELDS_INDEX_CODEC
    }

    fn stored_fields_meta_codec(&self) -> &str {
        super::lucene90_stored_fields::STORED_FIELDS_META_CODEC
    }

    fn term_vectors_format_codec(&self) -> &str {
        super::lucene90_term_vectors::TERM_VECTORS_FORMAT_NAME
    }

    fn term_vectors_index_codec(&self) -> &str {
        super::lucene90_term_vectors::TERM_VECTORS_INDEX_CODEC
    }

    fn term_vectors_meta_codec(&self) -> &str {
        super::lucene90_term_vectors::TERM_VECTORS_META_CODEC
    }

    fn field_infos_codec(&self) -> &str {
        crate::index::field_infos::FIELD_INFOS_CODEC
    }
}

/// Looks up a codec by its [`name`](Codec::name), Lucene's `Codec.forName`.
///
/// Returns `None` for an unknown name, exactly as the registry does when a file
/// names a codec the current build does not provide.
pub fn by_name(name: &str) -> Option<Box<dyn Codec>> {
    match name {
        Lucene104Codec::NAME => Some(Box::new(Lucene104Codec)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lucene104_codec_names_match_lucene() {
        let codec = Lucene104Codec;
        assert_eq!(codec.name(), "Lucene104");
        // The per-format header names are the ones Lucene's formats write.
        assert_eq!(codec.live_docs_codec(), "Lucene90LiveDocs");
        assert_eq!(codec.norms_data_codec(), "Lucene90NormsData");
        assert_eq!(codec.norms_metadata_codec(), "Lucene90NormsMetadata");
        assert_eq!(codec.doc_values_data_codec(), "Lucene90DocValuesData");
        assert_eq!(
            codec.doc_values_metadata_codec(),
            "Lucene90DocValuesMetadata"
        );
        assert_eq!(codec.doc_values_disi_codec(), "Lucene90DocValuesDISI");
        assert_eq!(
            codec.stored_fields_format_codec(),
            "Lucene90StoredFieldsFastData"
        );
        assert_eq!(codec.stored_fields_index_codec(), "Lucene90FieldsIndexIdx");
        assert_eq!(codec.stored_fields_meta_codec(), "Lucene90FieldsIndexMeta");
        assert_eq!(codec.term_vectors_format_codec(), "Lucene90TermVectorsData");
        assert_eq!(
            codec.term_vectors_index_codec(),
            "Lucene90TermVectorsIndexIdx"
        );
        assert_eq!(
            codec.term_vectors_meta_codec(),
            "Lucene90TermVectorsIndexMeta"
        );
        assert_eq!(codec.field_infos_codec(), "Lucene94FieldInfos");
    }

    #[test]
    fn registry_resolves_known_names() {
        assert!(by_name("Lucene104").is_some());
        assert!(by_name("RusceneLiveDocs").is_none());
        assert!(by_name("Lucene").is_none());
    }
}
