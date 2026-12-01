//! The Snowball Danish stemmer, Lucene's
//! `org.tartarus.snowball.ext.DanishStemmer`.
//!
//! Generated from Lucene's `DanishStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::danish`. The `Among`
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
    Among::new("hed", -1, 1),
    Among::new("ethed", 0, 1),
    Among::new("ered", -1, 1),
    Among::new("e", -1, 1),
    Among::new("erede", 3, 1),
    Among::new("ende", 3, 1),
    Among::new("erende", 5, 1),
    Among::new("ene", 3, 1),
    Among::new("erne", 3, 1),
    Among::new("ere", 3, 1),
    Among::new("en", -1, 1),
    Among::new("heden", 10, 1),
    Among::new("eren", 10, 1),
    Among::new("er", -1, 1),
    Among::new("heder", 13, 1),
    Among::new("erer", 13, 1),
    Among::new("s", -1, 2),
    Among::new("heds", 16, 1),
    Among::new("es", 16, 1),
    Among::new("endes", 18, 1),
    Among::new("erendes", 19, 1),
    Among::new("enes", 18, 1),
    Among::new("ernes", 18, 1),
    Among::new("eres", 18, 1),
    Among::new("ens", 16, 1),
    Among::new("hedens", 24, 1),
    Among::new("erens", 24, 1),
    Among::new("ers", 16, 1),
    Among::new("ets", 16, 1),
    Among::new("erets", 28, 1),
    Among::new("et", -1, 1),
    Among::new("eret", 30, 1),
];

const A_1: &[Among] = &[
    Among::new("gd", -1, -1),
    Among::new("dt", -1, -1),
    Among::new("gt", -1, -1),
    Among::new("kt", -1, -1),
];

const A_2: &[Among] = &[
    Among::new("ig", -1, 1),
    Among::new("lig", 0, 1),
    Among::new("elig", 1, 1),
    Among::new("els", -1, 1),
    Among::new("løst", -1, 2),
];

const G_C: &[u8] = &[119, 223, 119, 1];

const G_V: &[u8] = &[
    17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 0, 128,
];

const G_S_ENDING: &[u8] = &[239, 254, 42, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16];

/// The Snowball Danish stemmer, Lucene's
/// `org.tartarus.snowball.ext.DanishStemmer`.
#[derive(Clone, Debug)]
pub struct DanishStemmer {
    program: Program,
    i_p1: isize,
}

impl DanishStemmer {
    /// Creates the stemmer, as `new DanishStemmer()`.
    pub fn new() -> Self {
        DanishStemmer {
            program: Program::new(),
            i_p1: 0,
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
        self.r_mark_regions();
        self.program.set_cursor(v_1);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_main_suffix();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_consonant_pair();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_other_suffix();
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_undouble();
        self.program.set_cursor(self.program.limit() - v_5);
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

    /// Lucene's `r_consonant_pair`.
    fn r_consonant_pair(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        if self.program.find_among_b(A_1) == 0 {
            self.program.set_limit_backward(v_2);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_2);
        self.program.set_cursor(self.program.limit() - v_1);
        if self.program.cursor() <= self.program.limit_backward() {
            return false;
        }
        self.program.dec_cursor();
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_main_suffix`.
    fn r_main_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_0);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                if !(self.program.in_grouping_b(G_S_ENDING, 97, 229)) {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut i_x: isize = 0;
        self.i_p1 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        {
            #[allow(unused_mut)]
            let mut c: isize = self.program.cursor() + 3;
            if c > self.program.limit() {
                return false;
            }
            self.program.set_cursor(c);
        }
        i_x = self.program.cursor();
        self.program.set_cursor(v_1);
        if !self.program.go_out_grouping(G_V, 97, 248) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_V, 97, 248) {
            return false;
        }
        self.program.inc_cursor();
        self.i_p1 = self.program.cursor();
        'lab0: {
            if self.i_p1 >= i_x {
                break 'lab0;
            }
            self.i_p1 = i_x;
        }
        return true;
    }

    /// Lucene's `r_other_suffix`.
    fn r_other_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if !(self.program.eq_s_b("st")) {
                break 'lab0;
            }
            self.program.set_bra();
            if !(self.program.eq_s_b("ig")) {
                break 'lab0;
            }
            self.program.slice_del();
        }
        self.program.set_cursor(self.program.limit() - v_1);
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            self.program.set_limit_backward(v_2);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_2);
        match among_var {
            1 => {
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                self.r_consonant_pair();
                self.program.set_cursor(self.program.limit() - v_3);
            }
            2 => {
                self.program.slice_from("løs");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_undouble`.
    fn r_undouble(&mut self) -> bool {
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        if !(self.program.in_grouping_b(G_C, 98, 122)) {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        let s_ch = self.program.slice_chars();
        self.program.set_limit_backward(v_1);
        if !(self.program.eq_s_b_chars(&s_ch)) {
            return false;
        }
        self.program.slice_del();
        return true;
    }
}

impl Default for DanishStemmer {
    fn default() -> Self {
        DanishStemmer::new()
    }
}
