//! The [`Codec`] abstraction.
//!
//! Mirrors `org.apache.lucene.codecs.Codec`. Only the identity part is modelled
//! for now: the per-format accessors (postings, doc values, stored fields, ...)
//! arrive together with the first concrete codec.

use std::fmt;

/// A named collection of the file formats that make up an index.
///
/// Lucene's `Codec` is the extension point that decides how postings, doc
/// values, stored fields and the rest are encoded on disk. At this stage only
/// the name matters, because that name is what gets written into every file
/// header by [`super::codec_util`].
pub trait Codec: fmt::Debug + Send + Sync {
    /// A short, stable name written into index and file headers.
    fn name(&self) -> &str;
}
