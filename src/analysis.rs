//! Text analysis: turning field text into indexed terms.
//!
//! Mirrors Lucene's `org.apache.lucene.analysis` package.

pub mod analyzer;
pub mod standard_analyzer;
pub mod tokenizer;

pub use analyzer::{Analyzer, KeywordAnalyzer, PerFieldAnalyzerWrapper, WhitespaceAnalyzer};
pub use standard_analyzer::StandardAnalyzer;
pub use tokenizer::Token;
