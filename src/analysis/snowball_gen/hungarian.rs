//! The Snowball Hungarian stemmer, Lucene's
//! `org.tartarus.snowball.ext.HungarianStemmer`.
//!
//! Generated from Lucene's `HungarianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::hungarian`. The `Among`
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

const A_0: &[Among] = &[Among::new("á", -1, 1), Among::new("é", -1, 2)];

const A_1: &[Among] = &[
    Among::new("bb", -1, -1),
    Among::new("cc", -1, -1),
    Among::new("dd", -1, -1),
    Among::new("ff", -1, -1),
    Among::new("gg", -1, -1),
    Among::new("jj", -1, -1),
    Among::new("kk", -1, -1),
    Among::new("ll", -1, -1),
    Among::new("mm", -1, -1),
    Among::new("nn", -1, -1),
    Among::new("pp", -1, -1),
    Among::new("rr", -1, -1),
    Among::new("ccs", -1, -1),
    Among::new("ss", -1, -1),
    Among::new("zzs", -1, -1),
    Among::new("tt", -1, -1),
    Among::new("vv", -1, -1),
    Among::new("ggy", -1, -1),
    Among::new("lly", -1, -1),
    Among::new("nny", -1, -1),
    Among::new("tty", -1, -1),
    Among::new("ssz", -1, -1),
    Among::new("zz", -1, -1),
];

const A_2: &[Among] = &[Among::new("al", -1, 1), Among::new("el", -1, 1)];

const A_3: &[Among] = &[
    Among::new("ba", -1, -1),
    Among::new("ra", -1, -1),
    Among::new("be", -1, -1),
    Among::new("re", -1, -1),
    Among::new("ig", -1, -1),
    Among::new("nak", -1, -1),
    Among::new("nek", -1, -1),
    Among::new("val", -1, -1),
    Among::new("vel", -1, -1),
    Among::new("ul", -1, -1),
    Among::new("nál", -1, -1),
    Among::new("nél", -1, -1),
    Among::new("ból", -1, -1),
    Among::new("ról", -1, -1),
    Among::new("tól", -1, -1),
    Among::new("ül", -1, -1),
    Among::new("ből", -1, -1),
    Among::new("ről", -1, -1),
    Among::new("től", -1, -1),
    Among::new("n", -1, -1),
    Among::new("an", 19, -1),
    Among::new("ban", 20, -1),
    Among::new("en", 19, -1),
    Among::new("ben", 22, -1),
    Among::new("képpen", 22, -1),
    Among::new("on", 19, -1),
    Among::new("ön", 19, -1),
    Among::new("képp", -1, -1),
    Among::new("kor", -1, -1),
    Among::new("t", -1, -1),
    Among::new("at", 29, -1),
    Among::new("et", 29, -1),
    Among::new("ként", 29, -1),
    Among::new("anként", 32, -1),
    Among::new("enként", 32, -1),
    Among::new("onként", 32, -1),
    Among::new("ot", 29, -1),
    Among::new("ért", 29, -1),
    Among::new("öt", 29, -1),
    Among::new("hez", -1, -1),
    Among::new("hoz", -1, -1),
    Among::new("höz", -1, -1),
    Among::new("vá", -1, -1),
    Among::new("vé", -1, -1),
];

const A_4: &[Among] = &[
    Among::new("án", -1, 2),
    Among::new("én", -1, 1),
    Among::new("ánként", -1, 2),
];

const A_5: &[Among] = &[
    Among::new("stul", -1, 1),
    Among::new("astul", 0, 1),
    Among::new("ástul", 0, 2),
    Among::new("stül", -1, 1),
    Among::new("estül", 3, 1),
    Among::new("éstül", 3, 3),
];

const A_6: &[Among] = &[Among::new("á", -1, 1), Among::new("é", -1, 1)];

const A_7: &[Among] = &[
    Among::new("k", -1, 3),
    Among::new("ak", 0, 3),
    Among::new("ek", 0, 3),
    Among::new("ok", 0, 3),
    Among::new("ák", 0, 1),
    Among::new("ék", 0, 2),
    Among::new("ök", 0, 3),
];

const A_8: &[Among] = &[
    Among::new("éi", -1, 1),
    Among::new("áéi", 0, 3),
    Among::new("ééi", 0, 2),
    Among::new("é", -1, 1),
    Among::new("ké", 3, 1),
    Among::new("aké", 4, 1),
    Among::new("eké", 4, 1),
    Among::new("oké", 4, 1),
    Among::new("áké", 4, 3),
    Among::new("éké", 4, 2),
    Among::new("öké", 4, 1),
    Among::new("éé", 3, 2),
];

const A_9: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("ja", 0, 1),
    Among::new("d", -1, 1),
    Among::new("ad", 2, 1),
    Among::new("ed", 2, 1),
    Among::new("od", 2, 1),
    Among::new("ád", 2, 2),
    Among::new("éd", 2, 3),
    Among::new("öd", 2, 1),
    Among::new("e", -1, 1),
    Among::new("je", 9, 1),
    Among::new("nk", -1, 1),
    Among::new("unk", 11, 1),
    Among::new("ánk", 11, 2),
    Among::new("énk", 11, 3),
    Among::new("ünk", 11, 1),
    Among::new("uk", -1, 1),
    Among::new("juk", 16, 1),
    Among::new("ájuk", 17, 2),
    Among::new("ük", -1, 1),
    Among::new("jük", 19, 1),
    Among::new("éjük", 20, 3),
    Among::new("m", -1, 1),
    Among::new("am", 22, 1),
    Among::new("em", 22, 1),
    Among::new("om", 22, 1),
    Among::new("ám", 22, 2),
    Among::new("ém", 22, 3),
    Among::new("o", -1, 1),
    Among::new("á", -1, 2),
    Among::new("é", -1, 3),
];

const A_10: &[Among] = &[
    Among::new("id", -1, 1),
    Among::new("aid", 0, 1),
    Among::new("jaid", 1, 1),
    Among::new("eid", 0, 1),
    Among::new("jeid", 3, 1),
    Among::new("áid", 0, 2),
    Among::new("éid", 0, 3),
    Among::new("i", -1, 1),
    Among::new("ai", 7, 1),
    Among::new("jai", 8, 1),
    Among::new("ei", 7, 1),
    Among::new("jei", 10, 1),
    Among::new("ái", 7, 2),
    Among::new("éi", 7, 3),
    Among::new("itek", -1, 1),
    Among::new("eitek", 14, 1),
    Among::new("jeitek", 15, 1),
    Among::new("éitek", 14, 3),
    Among::new("ik", -1, 1),
    Among::new("aik", 18, 1),
    Among::new("jaik", 19, 1),
    Among::new("eik", 18, 1),
    Among::new("jeik", 21, 1),
    Among::new("áik", 18, 2),
    Among::new("éik", 18, 3),
    Among::new("ink", -1, 1),
    Among::new("aink", 25, 1),
    Among::new("jaink", 26, 1),
    Among::new("eink", 25, 1),
    Among::new("jeink", 28, 1),
    Among::new("áink", 25, 2),
    Among::new("éink", 25, 3),
    Among::new("aitok", -1, 1),
    Among::new("jaitok", 32, 1),
    Among::new("áitok", -1, 2),
    Among::new("im", -1, 1),
    Among::new("aim", 35, 1),
    Among::new("jaim", 36, 1),
    Among::new("eim", 35, 1),
    Among::new("jeim", 38, 1),
    Among::new("áim", 35, 2),
    Among::new("éim", 35, 3),
];

const G_V: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 17, 36, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 0, 0, 0, 1,
];

/// The Snowball Hungarian stemmer, Lucene's
/// `org.tartarus.snowball.ext.HungarianStemmer`.
#[derive(Clone, Debug)]
pub struct HungarianStemmer {
    program: Program,
    i_p1: isize,
}

impl HungarianStemmer {
    /// Creates the stemmer, as `new HungarianStemmer()`.
    pub fn new() -> Self {
        HungarianStemmer {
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
        self.r_instrum();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_case();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_case_special();
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_case_other();
        self.program.set_cursor(self.program.limit() - v_5);
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.limit() - self.program.cursor();
        self.r_factive();
        self.program.set_cursor(self.program.limit() - v_6);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        self.r_owned();
        self.program.set_cursor(self.program.limit() - v_7);
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.limit() - self.program.cursor();
        self.r_sing_owner();
        self.program.set_cursor(self.program.limit() - v_8);
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.limit() - self.program.cursor();
        self.r_plur_owner();
        self.program.set_cursor(self.program.limit() - v_9);
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.limit() - self.program.cursor();
        self.r_plural();
        self.program.set_cursor(self.program.limit() - v_10);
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

    /// Lucene's `r_case`.
    fn r_case(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_3) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        self.program.slice_del();
        return self.r_v_ending();
    }

    /// Lucene's `r_case_other`.
    fn r_case_other(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_5);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("a");
            }
            3 => {
                self.program.slice_from("e");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_case_special`.
    fn r_case_special(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_4);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("e");
            }
            2 => {
                self.program.slice_from("a");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_double`.
    fn r_double(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        if self.program.find_among_b(A_1) == 0 {
            return false;
        }
        self.program.set_cursor(self.program.limit() - v_1);
        return true;
    }

    /// Lucene's `r_factive`.
    fn r_factive(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_6) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        if !self.r_double() {
            return false;
        }
        self.program.slice_del();
        return self.r_undouble();
    }

    /// Lucene's `r_instrum`.
    fn r_instrum(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_2) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        if !self.r_double() {
            return false;
        }
        self.program.slice_del();
        return self.r_undouble();
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.i_p1 = self.program.limit();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab1: {
                if !(self.program.in_grouping(G_V, 97, 369)) {
                    break 'lab1;
                }
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab2: {
                    if !self.program.go_in_grouping(G_V, 97, 369) {
                        break 'lab2;
                    }
                    self.program.inc_cursor();
                    self.i_p1 = self.program.cursor();
                }
                self.program.set_cursor(v_2);
                break 'lab0;
            }
            self.program.set_cursor(v_1);
            if !self.program.go_out_grouping(G_V, 97, 369) {
                return false;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
        }
        return true;
    }

    /// Lucene's `r_owned`.
    fn r_owned(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_8);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("e");
            }
            3 => {
                self.program.slice_from("a");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_plur_owner`.
    fn r_plur_owner(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_10);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("a");
            }
            3 => {
                self.program.slice_from("e");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_plural`.
    fn r_plural(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_7);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("a");
            }
            2 => {
                self.program.slice_from("e");
            }
            3 => {
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_sing_owner`.
    fn r_sing_owner(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_9);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("a");
            }
            3 => {
                self.program.slice_from("e");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_undouble`.
    fn r_undouble(&mut self) -> bool {
        if self.program.cursor() <= self.program.limit_backward() {
            return false;
        }
        self.program.dec_cursor();
        self.program.set_ket();
        if self.program.cursor() <= self.program.limit_backward() {
            return false;
        }
        self.program.dec_cursor();
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_v_ending`.
    fn r_v_ending(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_0);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("a");
            }
            2 => {
                self.program.slice_from("e");
            }
            _ => {}
        }
        return true;
    }
}

impl Default for HungarianStemmer {
    fn default() -> Self {
        HungarianStemmer::new()
    }
}
