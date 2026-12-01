//! The Snowball Irish stemmer, Lucene's
//! `org.tartarus.snowball.ext.IrishStemmer`.
//!
//! Generated from Lucene's `IrishStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::irish`. The `Among`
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
    Among::new("b'", -1, 1),
    Among::new("bh", -1, 4),
    Among::new("bhf", 1, 2),
    Among::new("bp", -1, 8),
    Among::new("ch", -1, 5),
    Among::new("d'", -1, 1),
    Among::new("d'fh", 5, 2),
    Among::new("dh", -1, 6),
    Among::new("dt", -1, 9),
    Among::new("fh", -1, 2),
    Among::new("gc", -1, 5),
    Among::new("gh", -1, 7),
    Among::new("h-", -1, 1),
    Among::new("m'", -1, 1),
    Among::new("mb", -1, 4),
    Among::new("mh", -1, 10),
    Among::new("n-", -1, 1),
    Among::new("nd", -1, 6),
    Among::new("ng", -1, 7),
    Among::new("ph", -1, 8),
    Among::new("sh", -1, 3),
    Among::new("t-", -1, 1),
    Among::new("th", -1, 9),
    Among::new("ts", -1, 3),
];

const A_1: &[Among] = &[
    Among::new("íochta", -1, 1),
    Among::new("aíochta", 0, 1),
    Among::new("ire", -1, 2),
    Among::new("aire", 2, 2),
    Among::new("abh", -1, 1),
    Among::new("eabh", 4, 1),
    Among::new("ibh", -1, 1),
    Among::new("aibh", 6, 1),
    Among::new("amh", -1, 1),
    Among::new("eamh", 8, 1),
    Among::new("imh", -1, 1),
    Among::new("aimh", 10, 1),
    Among::new("íocht", -1, 1),
    Among::new("aíocht", 12, 1),
    Among::new("irí", -1, 2),
    Among::new("airí", 14, 2),
];

const A_2: &[Among] = &[
    Among::new("óideacha", -1, 6),
    Among::new("patacha", -1, 5),
    Among::new("achta", -1, 1),
    Among::new("arcachta", 2, 2),
    Among::new("eachta", 2, 1),
    Among::new("grafaíochta", -1, 4),
    Among::new("paite", -1, 5),
    Among::new("ach", -1, 1),
    Among::new("each", 7, 1),
    Among::new("óideach", 8, 6),
    Among::new("gineach", 8, 3),
    Among::new("patach", 7, 5),
    Among::new("grafaíoch", -1, 4),
    Among::new("pataigh", -1, 5),
    Among::new("óidigh", -1, 6),
    Among::new("achtúil", -1, 1),
    Among::new("eachtúil", 15, 1),
    Among::new("gineas", -1, 3),
    Among::new("ginis", -1, 3),
    Among::new("acht", -1, 1),
    Among::new("arcacht", 19, 2),
    Among::new("eacht", 19, 1),
    Among::new("grafaíocht", -1, 4),
    Among::new("arcachtaí", -1, 2),
    Among::new("grafaíochtaí", -1, 4),
];

const A_3: &[Among] = &[
    Among::new("imid", -1, 1),
    Among::new("aimid", 0, 1),
    Among::new("ímid", -1, 1),
    Among::new("aímid", 2, 1),
    Among::new("adh", -1, 2),
    Among::new("eadh", 4, 2),
    Among::new("faidh", -1, 1),
    Among::new("fidh", -1, 1),
    Among::new("áil", -1, 2),
    Among::new("ain", -1, 2),
    Among::new("tear", -1, 2),
    Among::new("tar", -1, 2),
];

const G_V: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 17, 4, 2,
];

/// The Snowball Irish stemmer, Lucene's
/// `org.tartarus.snowball.ext.IrishStemmer`.
#[derive(Clone, Debug)]
pub struct IrishStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    i_pv: isize,
}

impl IrishStemmer {
    /// Creates the stemmer, as `new IrishStemmer()`.
    pub fn new() -> Self {
        IrishStemmer {
            program: Program::new(),
            i_p2: 0,
            i_p1: 0,
            i_pv: 0,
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
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_initial_morph();
        self.program.set_cursor(v_1);
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_noun_sfx();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_deriv();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_verb_sfx();
        self.program.set_cursor(self.program.limit() - v_4);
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

    /// Lucene's `r_R1`.
    fn r_r1(&mut self) -> bool {
        return self.i_p1 <= self.program.cursor();
    }

    /// Lucene's `r_R2`.
    fn r_r2(&mut self) -> bool {
        return self.i_p2 <= self.program.cursor();
    }

    /// Lucene's `r_RV`.
    fn r_rv(&mut self) -> bool {
        return self.i_pv <= self.program.cursor();
    }

    /// Lucene's `r_deriv`.
    fn r_deriv(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("arc");
            }
            3 => {
                self.program.slice_from("gin");
            }
            4 => {
                self.program.slice_from("graf");
            }
            5 => {
                self.program.slice_from("paite");
            }
            6 => {
                self.program.slice_from("óid");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_initial_morph`.
    fn r_initial_morph(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_0);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("f");
            }
            3 => {
                self.program.slice_from("s");
            }
            4 => {
                self.program.slice_from("b");
            }
            5 => {
                self.program.slice_from("c");
            }
            6 => {
                self.program.slice_from("d");
            }
            7 => {
                self.program.slice_from("g");
            }
            8 => {
                self.program.slice_from("p");
            }
            9 => {
                self.program.slice_from("t");
            }
            10 => {
                self.program.slice_from("m");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.i_pv = self.program.limit();
        self.i_p1 = self.program.limit();
        self.i_p2 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            if !self.program.go_out_grouping(G_V, 97, 250) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_pv = self.program.cursor();
            if !self.program.go_in_grouping(G_V, 97, 250) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 250) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 250) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_noun_sfx`.
    fn r_noun_sfx(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_1);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_verb_sfx`.
    fn r_verb_sfx(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_3);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }
}

impl Default for IrishStemmer {
    fn default() -> Self {
        IrishStemmer::new()
    }
}
