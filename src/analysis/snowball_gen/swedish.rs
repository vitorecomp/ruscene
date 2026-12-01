//! The Snowball Swedish stemmer, Lucene's
//! `org.tartarus.snowball.ext.SwedishStemmer`.
//!
//! Generated from Lucene's `SwedishStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::swedish`. The `Among`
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
    Among::new("fab", -1, -1),
    Among::new("h", -1, -1),
    Among::new("pak", -1, -1),
    Among::new("rak", -1, -1),
    Among::new("stak", -1, -1),
    Among::new("kom", -1, -1),
    Among::new("iet", -1, -1),
    Among::new("cit", -1, -1),
    Among::new("dit", -1, -1),
    Among::new("alit", -1, -1),
    Among::new("ilit", -1, -1),
    Among::new("mit", -1, -1),
    Among::new("nit", -1, -1),
    Among::new("pit", -1, -1),
    Among::new("rit", -1, -1),
    Among::new("sit", -1, -1),
    Among::new("tit", -1, -1),
    Among::new("uit", -1, -1),
    Among::new("ivit", -1, -1),
    Among::new("kvit", -1, -1),
    Among::new("xit", -1, -1),
];

const A_1: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("arna", 0, 1),
    Among::new("erna", 0, 1),
    Among::new("heterna", 2, 1),
    Among::new("orna", 0, 1),
    Among::new("ad", -1, 1),
    Among::new("e", -1, 1),
    Among::new("ade", 6, 1),
    Among::new("ande", 6, 1),
    Among::new("arne", 6, 1),
    Among::new("are", 6, 1),
    Among::new("aste", 6, 1),
    Among::new("en", -1, 1),
    Among::new("anden", 12, 1),
    Among::new("aren", 12, 1),
    Among::new("heten", 12, 1),
    Among::new("ern", -1, 1),
    Among::new("ar", -1, 1),
    Among::new("er", -1, 1),
    Among::new("heter", 18, 1),
    Among::new("or", -1, 1),
    Among::new("s", -1, 2),
    Among::new("as", 21, 1),
    Among::new("arnas", 22, 1),
    Among::new("ernas", 22, 1),
    Among::new("ornas", 22, 1),
    Among::new("es", 21, 1),
    Among::new("ades", 26, 1),
    Among::new("andes", 26, 1),
    Among::new("ens", 21, 1),
    Among::new("arens", 29, 1),
    Among::new("hetens", 29, 1),
    Among::new("erns", 21, 1),
    Among::new("at", -1, 1),
    Among::new("et", -1, 3),
    Among::new("andet", 34, 1),
    Among::new("het", 34, 1),
    Among::new("ast", -1, 1),
];

const A_2: &[Among] = &[
    Among::new("dd", -1, -1),
    Among::new("gd", -1, -1),
    Among::new("nn", -1, -1),
    Among::new("dt", -1, -1),
    Among::new("gt", -1, -1),
    Among::new("kt", -1, -1),
    Among::new("tt", -1, -1),
];

const A_3: &[Among] = &[
    Among::new("ig", -1, 1),
    Among::new("lig", 0, 1),
    Among::new("els", -1, 1),
    Among::new("fullt", -1, 3),
    Among::new("öst", -1, 2),
];

const G_V: &[u8] = &[17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 24, 0, 32];

const G_S_ENDING: &[u8] = &[119, 127, 149];

const G_OST_ENDING: &[u8] = &[173, 58];

/// The Snowball Swedish stemmer, Lucene's
/// `org.tartarus.snowball.ext.SwedishStemmer`.
#[derive(Clone, Debug)]
pub struct SwedishStemmer {
    program: Program,
    i_p1: isize,
}

impl SwedishStemmer {
    /// Creates the stemmer, as `new SwedishStemmer()`.
    pub fn new() -> Self {
        SwedishStemmer {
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
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        if self.program.find_among_b(A_2) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_cursor(self.program.limit() - v_2);
        self.program.set_ket();
        if self.program.cursor() <= self.program.limit_backward() {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.dec_cursor();
        self.program.set_bra();
        self.program.slice_del();
        self.program.set_limit_backward(v_1);
        return true;
    }

    /// Lucene's `r_et_condition`.
    fn r_et_condition(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        if !(self.program.out_grouping_b(G_V, 97, 246)) {
            return false;
        }
        if !(self.program.in_grouping_b(G_V, 97, 246)) {
            return false;
        }
        'lab0: {
            if self.program.cursor() > self.program.limit_backward() {
                break 'lab0;
            }
            return false;
        }
        self.program.set_cursor(self.program.limit() - v_1);
        {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if self.program.find_among_b(A_0) == 0 {
                    break 'lab1;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_2);
        }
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
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.eq_s_b("et")) {
                            break 'lab1;
                        }
                        if !self.r_et_condition() {
                            break 'lab1;
                        }
                        self.program.set_bra();
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    if !(self.program.in_grouping_b(G_S_ENDING, 98, 121)) {
                        return false;
                    }
                }
                self.program.slice_del();
            }
            3 => {
                if !self.r_et_condition() {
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
        if !self.program.go_out_grouping(G_V, 97, 246) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_V, 97, 246) {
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
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_3);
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
                if !(self.program.in_grouping_b(G_OST_ENDING, 105, 118)) {
                    return false;
                }
                self.program.slice_from("ös");
            }
            3 => {
                self.program.slice_from("full");
            }
            _ => {}
        }
        return true;
    }
}

impl Default for SwedishStemmer {
    fn default() -> Self {
        SwedishStemmer::new()
    }
}
