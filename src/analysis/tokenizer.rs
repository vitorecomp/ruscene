//! Tokens and the tokenizer contract, mirroring Lucene's `analysis` token
//! stream in a simplified, owned form.
//!
//! Lucene streams tokens through `TokenStream`/`TokenStreamComponents`. This
//! port starts with a plain `Vec<Token>` produced by an analyzer; a streaming
//! interface can be layered on later without changing the on-disk terms.

/// One analyzed term, with its position and character offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// The normalized term text.
    pub term: String,
    /// The position of this term within the field (0-based).
    pub position: i32,
    /// Byte offset of the term's first character in the source text.
    pub start_offset: usize,
    /// Byte offset one past the term's last character.
    pub end_offset: usize,
}
