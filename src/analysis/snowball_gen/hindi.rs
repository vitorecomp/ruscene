//! The Snowball Hindi stemmer, Lucene's
//! `org.tartarus.snowball.ext.HindiStemmer`.
//!
//! Generated from Lucene's `HindiStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::hindi`. The `Among`
//! tables are transcribed verbatim; the rule methods keep the generated
//! control flow.
#![allow(
    clippy::needless_return,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::collapsible_match,
    clippy::single_match,
    clippy::match_same_arms,
    clippy::too_many_lines,
    unused_assignments,
    unused_mut,
    unused_labels
)]

use super::{Among, Program};

const A_0: &[Among] = &[
    Among::new("आँ", -1, -1),
    Among::new("ाँ", -1, -1),
    Among::new("इयाँ", 1, -1),
    Among::new("आइयाँ", 2, -1),
    Among::new("ाइयाँ", 2, -1),
    Among::new("ियाँ", 1, -1),
    Among::new("आं", -1, -1),
    Among::new("उआं", 6, -1),
    Among::new("ुआं", 6, -1),
    Among::new("ईं", -1, -1),
    Among::new("आईं", 9, -1),
    Among::new("ाईं", 9, -1),
    Among::new("एं", -1, -1),
    Among::new("आएं", 12, -1),
    Among::new("उएं", 12, -1),
    Among::new("ाएं", 12, -1),
    Among::with_method("ताएं", 15, -1, r_consonant),
    Among::new("अताएं", 16, -1),
    Among::with_method("नाएं", 15, -1, r_consonant),
    Among::new("अनाएं", 18, -1),
    Among::new("ुएं", 12, -1),
    Among::new("ओं", -1, -1),
    Among::new("आओं", 21, -1),
    Among::new("उओं", 21, -1),
    Among::new("ाओं", 21, -1),
    Among::with_method("ताओं", 24, -1, r_consonant),
    Among::new("अताओं", 25, -1),
    Among::with_method("नाओं", 24, -1, r_consonant),
    Among::new("अनाओं", 27, -1),
    Among::new("ुओं", 21, -1),
    Among::new("ां", -1, -1),
    Among::new("इयां", 30, -1),
    Among::new("आइयां", 31, -1),
    Among::new("ाइयां", 31, -1),
    Among::new("ियां", 30, -1),
    Among::new("ीं", -1, -1),
    Among::with_method("तीं", 35, -1, r_consonant),
    Among::new("अतीं", 36, -1),
    Among::new("आतीं", 36, -1),
    Among::new("ातीं", 36, -1),
    Among::new("ें", -1, -1),
    Among::new("ों", -1, -1),
    Among::new("इयों", 41, -1),
    Among::new("आइयों", 42, -1),
    Among::new("ाइयों", 42, -1),
    Among::new("ियों", 41, -1),
    Among::new("अ", -1, -1),
    Among::new("आ", -1, -1),
    Among::new("इ", -1, -1),
    Among::new("ई", -1, -1),
    Among::new("आई", 49, -1),
    Among::new("ाई", 49, -1),
    Among::new("उ", -1, -1),
    Among::new("ऊ", -1, -1),
    Among::new("ए", -1, -1),
    Among::new("आए", 54, -1),
    Among::new("इए", 54, -1),
    Among::new("आइए", 56, -1),
    Among::new("ाइए", 56, -1),
    Among::new("ाए", 54, -1),
    Among::new("िए", 54, -1),
    Among::new("ओ", -1, -1),
    Among::new("आओ", 61, -1),
    Among::new("ाओ", 61, -1),
    Among::with_method("कर", -1, -1, r_consonant),
    Among::new("अकर", 64, -1),
    Among::new("आकर", 64, -1),
    Among::new("ाकर", 64, -1),
    Among::new("ा", -1, -1),
    Among::new("ऊंगा", 68, -1),
    Among::new("आऊंगा", 69, -1),
    Among::new("ाऊंगा", 69, -1),
    Among::new("ूंगा", 68, -1),
    Among::new("एगा", 68, -1),
    Among::new("आएगा", 73, -1),
    Among::new("ाएगा", 73, -1),
    Among::new("ेगा", 68, -1),
    Among::with_method("ता", 68, -1, r_consonant),
    Among::new("अता", 77, -1),
    Among::new("आता", 77, -1),
    Among::new("ाता", 77, -1),
    Among::with_method("ना", 68, -1, r_consonant),
    Among::new("अना", 81, -1),
    Among::new("आना", 81, -1),
    Among::new("ाना", 81, -1),
    Among::new("आया", 68, -1),
    Among::new("ाया", 68, -1),
    Among::new("ि", -1, -1),
    Among::new("ी", -1, -1),
    Among::new("ऊंगी", 88, -1),
    Among::new("आऊंगी", 89, -1),
    Among::new("ाऊंगी", 89, -1),
    Among::new("एंगी", 88, -1),
    Among::new("आएंगी", 92, -1),
    Among::new("ाएंगी", 92, -1),
    Among::new("ूंगी", 88, -1),
    Among::new("ेंगी", 88, -1),
    Among::new("एगी", 88, -1),
    Among::new("आएगी", 97, -1),
    Among::new("ाएगी", 97, -1),
    Among::new("ओगी", 88, -1),
    Among::new("आओगी", 100, -1),
    Among::new("ाओगी", 100, -1),
    Among::new("ेगी", 88, -1),
    Among::new("ोगी", 88, -1),
    Among::with_method("ती", 88, -1, r_consonant),
    Among::new("अती", 105, -1),
    Among::new("आती", 105, -1),
    Among::new("ाती", 105, -1),
    Among::with_method("नी", 88, -1, r_consonant),
    Among::new("अनी", 109, -1),
    Among::new("ु", -1, -1),
    Among::new("ू", -1, -1),
    Among::new("े", -1, -1),
    Among::new("एंगे", 113, -1),
    Among::new("आएंगे", 114, -1),
    Among::new("ाएंगे", 114, -1),
    Among::new("ेंगे", 113, -1),
    Among::new("ओगे", 113, -1),
    Among::new("आओगे", 118, -1),
    Among::new("ाओगे", 118, -1),
    Among::new("ोगे", 113, -1),
    Among::with_method("ते", 113, -1, r_consonant),
    Among::new("अते", 122, -1),
    Among::new("आते", 122, -1),
    Among::new("ाते", 122, -1),
    Among::with_method("ने", 113, -1, r_consonant),
    Among::new("अने", 126, -1),
    Among::new("आने", 126, -1),
    Among::new("ाने", 126, -1),
    Among::new("ो", -1, -1),
    Among::new("्", -1, -1),
];

const G_CONSONANT: &[u8] = &[255, 255, 255, 255, 159, 0, 0, 0, 248, 7];

/// The Snowball Hindi stemmer, Lucene's
/// `org.tartarus.snowball.ext.HindiStemmer`.
#[derive(Clone, Debug)]
pub struct HindiStemmer {
    program: Program,
}

impl HindiStemmer {
    /// Creates the stemmer, as `new HindiStemmer()`.
    pub fn new() -> Self {
        HindiStemmer {
            program: Program::new(),
        }
    }

    /// Loads `word`, as `SnowballStemmer.setCurrent`.
    pub fn set_current(&mut self, word: &str) {
        self.program.set_current(word);
    }

    /// The stemmed word, as `SnowballStemmer.getCurrent`.
    pub fn get_current(&self) -> String {
        self.program.current_string()
    }

    /// Stems the current word, as `SnowballStemmer.stem`.
    pub fn stem(&mut self) -> bool {
        if self.program.cursor() >= self.program.limit() {
            return false;
        }
        self.program.inc_cursor();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        self.program.set_ket();
        if self.program.find_among_b(A_0) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.program.set_cursor(self.program.limit_backward());
        return true;
    }

    /// Loads `term`, stems it, and returns the stem, as `SnowballFilter` does.
    pub fn stem_str(term: &str) -> String {
        let mut stemmer = Self::new();
        stemmer.set_current(term);
        stemmer.stem();
        stemmer.get_current()
    }
}

impl Default for HindiStemmer {
    fn default() -> Self {
        HindiStemmer::new()
    }
}

/// Lucene's `r_CONSONANT`, used as an `Among` callback.
fn r_consonant(program: &mut Program) -> bool {
    return program.in_grouping_b(G_CONSONANT, 2325, 2399);
}
