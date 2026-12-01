//! The Snowball Norwegian stemmer, Lucene's
//! `org.tartarus.snowball.ext.NorwegianStemmer`.
//!
//! Generated from Lucene's `NorwegianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::norwegian`. The `Among`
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
    Among::new("", -1, 1),
    Among::new("ind", 0, -1),
    Among::new("kk", 0, -1),
    Among::new("nk", 0, -1),
    Among::new("amm", 0, -1),
    Among::new("omm", 0, -1),
    Among::new("kap", 0, -1),
    Among::new("skap", 6, 1),
    Among::new("pp", 0, -1),
    Among::new("lt", 0, -1),
    Among::new("ast", 0, -1),
    Among::new("øst", 0, -1),
    Among::new("v", 0, -1),
    Among::new("hav", 12, 1),
    Among::new("giv", 12, 1),
];

const A_1: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("e", -1, 1),
    Among::new("ede", 1, 1),
    Among::new("ande", 1, 1),
    Among::new("ende", 1, 1),
    Among::new("ane", 1, 1),
    Among::new("ene", 1, 1),
    Among::new("hetene", 6, 1),
    Among::new("erte", 1, 4),
    Among::new("en", -1, 1),
    Among::new("heten", 9, 1),
    Among::new("ar", -1, 1),
    Among::new("er", -1, 1),
    Among::new("heter", 12, 1),
    Among::new("s", -1, 3),
    Among::new("as", 14, 1),
    Among::new("es", 14, 1),
    Among::new("edes", 16, 1),
    Among::new("endes", 16, 1),
    Among::new("enes", 16, 1),
    Among::new("hetenes", 19, 1),
    Among::new("ens", 14, 1),
    Among::new("hetens", 21, 1),
    Among::new("ers", 14, 2),
    Among::new("ets", 14, 1),
    Among::new("et", -1, 1),
    Among::new("het", 25, 1),
    Among::new("ert", -1, 4),
    Among::new("ast", -1, 1),
];

const A_2: &[Among] = &[Among::new("dt", -1, -1), Among::new("vt", -1, -1)];

const A_3: &[Among] = &[
    Among::new("leg", -1, 1),
    Among::new("eleg", 0, 1),
    Among::new("ig", -1, 1),
    Among::new("eig", 2, 1),
    Among::new("lig", 2, 1),
    Among::new("elig", 4, 1),
    Among::new("els", -1, 1),
    Among::new("lov", -1, 1),
    Among::new("elov", 7, 1),
    Among::new("slov", 7, 1),
    Among::new("hetslov", 9, 1),
];

const G_V: &[u8] = &[
    17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 2, 142,
];

const G_S_ENDING: &[u8] = &[119, 125, 148, 1];

/// The Snowball Norwegian stemmer, Lucene's
/// `org.tartarus.snowball.ext.NorwegianStemmer`.
#[derive(Clone, Debug)]
pub struct NorwegianStemmer {
    program: Program,
    i_p1: isize,
}

impl NorwegianStemmer {
    /// Creates the stemmer, as `new NorwegianStemmer()`.
    pub fn new() -> Self {
        NorwegianStemmer {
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
        if self.program.find_among_b(A_2) == 0 {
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
        among_var = self.program.find_among_b(A_1);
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
                among_var = self.program.find_among_b(A_0);
                match among_var {
                    1 => {
                        self.program.slice_del();
                    }
                    _ => {}
                }
            }
            3 => {
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.in_grouping_b(G_S_ENDING, 98, 122)) {
                            break 'lab1;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    'lab2: {
                        if !(self.program.eq_s_b("r")) {
                            break 'lab2;
                        }
                        {
                            #[allow(unused_mut)]
                            let mut v_3: isize = self.program.limit() - self.program.cursor();
                            'lab3: {
                                if !(self.program.eq_s_b("e")) {
                                    break 'lab3;
                                }
                                break 'lab2;
                            }
                            self.program.set_cursor(self.program.limit() - v_3);
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    if !(self.program.eq_s_b("k")) {
                        return false;
                    }
                    if !(self.program.out_grouping_b(G_V, 97, 248)) {
                        return false;
                    }
                }
                self.program.slice_del();
            }
            4 => {
                self.program.slice_from("er");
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
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        if self.program.find_among_b(A_3) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        self.program.slice_del();
        return true;
    }
}

impl Default for NorwegianStemmer {
    fn default() -> Self {
        NorwegianStemmer::new()
    }
}
