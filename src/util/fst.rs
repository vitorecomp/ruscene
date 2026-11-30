//! Finite-state transducers, a port of Lucene's `org.apache.lucene.util.fst`.
//!
//! An FST maps keys (byte sequences) to *outputs* while sharing common prefixes
//! **and suffixes**, so a large sorted key set stays compact. Lucene builds its
//! term dictionaries, `spell` and `suggest` structures on top of it.
//!
//! [`outputs`] holds the output algebra ([`Outputs`] plus the two concrete
//! outputs Lucene uses); [`core`] builds and reads the transducer, and
//! [`enumerate`] walks its keys in sorted order.

pub mod core;
pub mod enumerate;
pub mod outputs;

pub use core::{Fst, FstCompiler};
pub use enumerate::FstEnum;
pub use outputs::{ByteSequenceOutputs, Outputs, PositiveIntOutputs};
