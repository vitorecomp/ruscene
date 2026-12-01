//! Ruscene is a Rust implementation of [Apache Lucene].
//!
//! The crate is organised to mirror Lucene's package layout so that the Rust
//! and Java sources can be read side by side:
//!
//! - [`util`]  – low level value types and numeric primitives
//! - [`store`] – the [`store::Directory`] abstraction and its IO primitives
//! - [`analysis`] – tokenizers and analyzers
//! - [`document`] – the in-memory document/field model
//! - [`facet`] – facet fields and counts over a result set
//! - [`geo`] – geo-spatial geometry and coordinate encoding
//! - [`codecs`] – on-disk file formats and their codec framing
//! - [`index`] – index writing and reading
//! - [`search`] – queries, scoring and ranked results
//! - [`suggest`] – weighted-completion suggesters built on FSTs
//!
//! [Apache Lucene]: https://lucene.apache.org/

pub mod analysis;
pub mod codecs;
pub mod document;
pub mod error;
pub mod facet;
pub mod geo;
pub mod index;
pub mod search;
pub mod store;
pub mod suggest;
pub mod util;

pub use error::{Error, Result};
