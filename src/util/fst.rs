//! Finite-state transducers, a port of Lucene's `org.apache.lucene.util.fst`.
//!
//! An FST maps keys (byte sequences) to *outputs* while sharing common prefixes
//! **and suffixes**, so a large sorted key set stays compact. Lucene builds its
//! term dictionaries, `spell` and `suggest` structures on top of it.
//!
//! [`outputs`] holds the output algebra ([`Outputs`] plus the two concrete
//! outputs Lucene uses); the transducer itself builds on it.

pub mod core;
pub mod outputs;

pub use core::{Fst, FstCompiler};
pub use outputs::{ByteSequenceOutputs, Outputs, PositiveIntOutputs};
