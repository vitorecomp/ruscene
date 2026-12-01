//! The Snowball Dutch stemmer, Lucene's
//! `org.tartarus.snowball.ext.DutchStemmer`.
//!
//! Generated from Lucene's `DutchStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::dutch`. The `Among`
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
    Among::new("a", -1, 1),
    Among::new("e", -1, 2),
    Among::new("o", -1, 1),
    Among::new("u", -1, 1),
    Among::new("à", -1, 1),
    Among::new("á", -1, 1),
    Among::new("â", -1, 1),
    Among::new("ä", -1, 1),
    Among::new("è", -1, 2),
    Among::new("é", -1, 2),
    Among::new("ê", -1, 2),
    Among::new("eë", -1, 3),
    Among::new("ië", -1, 4),
    Among::new("ò", -1, 1),
    Among::new("ó", -1, 1),
    Among::new("ô", -1, 1),
    Among::new("ö", -1, 1),
    Among::new("ù", -1, 1),
    Among::new("ú", -1, 1),
    Among::new("û", -1, 1),
    Among::new("ü", -1, 1),
];

const A_1: &[Among] = &[
    Among::new("nde", -1, 8),
    Among::new("en", -1, 7),
    Among::new("s", -1, 2),
    Among::new("'s", 2, 1),
    Among::new("es", 2, 4),
    Among::new("ies", 4, 3),
    Among::new("aus", 2, 6),
    Among::new("és", 2, 5),
];

const A_2: &[Among] = &[
    Among::new("de", -1, 5),
    Among::new("ge", -1, 2),
    Among::new("ische", -1, 4),
    Among::new("je", -1, 1),
    Among::new("lijke", -1, 3),
    Among::new("le", -1, 9),
    Among::new("ene", -1, 10),
    Among::new("re", -1, 8),
    Among::new("se", -1, 7),
    Among::new("te", -1, 6),
    Among::new("ieve", -1, 11),
];

const A_3: &[Among] = &[
    Among::new("heid", -1, 3),
    Among::new("fie", -1, 7),
    Among::new("gie", -1, 8),
    Among::new("atie", -1, 1),
    Among::new("isme", -1, 5),
    Among::new("ing", -1, 5),
    Among::new("arij", -1, 6),
    Among::new("erij", -1, 5),
    Among::new("sel", -1, 3),
    Among::new("rder", -1, 4),
    Among::new("ster", -1, 3),
    Among::new("iteit", -1, 2),
    Among::new("dst", -1, 10),
    Among::new("tst", -1, 9),
];

const A_4: &[Among] = &[
    Among::new("end", -1, 9),
    Among::new("atief", -1, 2),
    Among::new("erig", -1, 9),
    Among::new("achtig", -1, 3),
    Among::new("ioneel", -1, 1),
    Among::new("baar", -1, 3),
    Among::new("laar", -1, 5),
    Among::new("naar", -1, 4),
    Among::new("raar", -1, 6),
    Among::new("eriger", -1, 9),
    Among::new("achtiger", -1, 3),
    Among::new("lijker", -1, 8),
    Among::new("tant", -1, 7),
    Among::new("erigst", -1, 9),
    Among::new("achtigst", -1, 3),
    Among::new("lijkst", -1, 8),
];

const A_5: &[Among] = &[
    Among::new("ig", -1, 1),
    Among::new("iger", -1, 1),
    Among::new("igst", -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ft", -1, 2),
    Among::new("kt", -1, 1),
    Among::new("pt", -1, 3),
];

const A_7: &[Among] = &[
    Among::new("bb", -1, 1),
    Among::new("cc", -1, 2),
    Among::new("dd", -1, 3),
    Among::new("ff", -1, 4),
    Among::new("gg", -1, 5),
    Among::new("hh", -1, 6),
    Among::new("jj", -1, 7),
    Among::new("kk", -1, 8),
    Among::new("ll", -1, 9),
    Among::new("mm", -1, 10),
    Among::new("nn", -1, 11),
    Among::new("pp", -1, 12),
    Among::new("qq", -1, 13),
    Among::new("rr", -1, 14),
    Among::new("ss", -1, 15),
    Among::new("tt", -1, 16),
    Among::new("v", -1, 4),
    Among::new("vv", 16, 17),
    Among::new("ww", -1, 18),
    Among::new("xx", -1, 19),
    Among::new("z", -1, 15),
    Among::new("zz", 20, 20),
];

const A_8: &[Among] = &[Among::new("d", -1, 1), Among::new("t", -1, 2)];

const A_9: &[Among] = &[
    Among::new("", -1, -1),
    Among::new("eft", 0, 1),
    Among::new("vaa", 0, 1),
    Among::new("val", 0, 1),
    Among::new("vali", 3, -1),
    Among::new("vare", 0, 1),
];

const A_10: &[Among] = &[Among::new("ë", -1, 1), Among::new("ï", -1, 2)];

const A_11: &[Among] = &[Among::new("ë", -1, 1), Among::new("ï", -1, 2)];

const G_E: &[u8] = &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 120];

const G_AIOU: &[u8] = &[
    1, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 11, 120, 46, 15,
];

const G_AEIOU: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 139, 127, 46, 15,
];

const G_V: &[u8] = &[
    17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 139, 127, 46, 15,
];

const G_V_WX: &[u8] = &[
    17, 65, 208, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 139, 127, 46, 15,
];

/// The Snowball Dutch stemmer, Lucene's
/// `org.tartarus.snowball.ext.DutchStemmer`.
#[derive(Clone, Debug)]
pub struct DutchStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    b_ge_removed: bool,
}

impl DutchStemmer {
    /// Creates the stemmer, as `new DutchStemmer()`.
    pub fn new() -> Self {
        DutchStemmer {
            program: Program::new(),
            i_p2: 0,
            i_p1: 0,
            b_ge_removed: false,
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
        let mut b_stemmed: bool = false;
        b_stemmed = false;
        self.r_measure();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            if !self.r_step_1() {
                break 'lab0;
            }
            b_stemmed = true;
        }
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab1: {
            if !self.r_step_2() {
                break 'lab1;
            }
            b_stemmed = true;
        }
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        'lab2: {
            if !self.r_step_3() {
                break 'lab2;
            }
            b_stemmed = true;
        }
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        'lab3: {
            if !self.r_step_4() {
                break 'lab3;
            }
            b_stemmed = true;
        }
        self.program.set_cursor(self.program.limit() - v_4);
        self.program.set_cursor(self.program.limit_backward());
        self.b_ge_removed = false;
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.cursor();
        'lab4: {
            #[allow(unused_mut)]
            let mut v_6: isize = self.program.cursor();
            if !self.r_lose_prefix() {
                break 'lab4;
            }
            self.program.set_cursor(v_6);
            self.r_measure();
        }
        self.program.set_cursor(v_5);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        'lab5: {
            if !self.b_ge_removed {
                break 'lab5;
            }
            b_stemmed = true;
            if !self.r_step_1c() {
                break 'lab5;
            }
        }
        self.program.set_cursor(self.program.limit() - v_7);
        self.program.set_cursor(self.program.limit_backward());
        self.b_ge_removed = false;
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.cursor();
        'lab6: {
            #[allow(unused_mut)]
            let mut v_9: isize = self.program.cursor();
            if !self.r_lose_infix() {
                break 'lab6;
            }
            self.program.set_cursor(v_9);
            self.r_measure();
        }
        self.program.set_cursor(v_8);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.limit() - self.program.cursor();
        'lab7: {
            if !self.b_ge_removed {
                break 'lab7;
            }
            b_stemmed = true;
            if !self.r_step_1c() {
                break 'lab7;
            }
        }
        self.program.set_cursor(self.program.limit() - v_10);
        self.program.set_cursor(self.program.limit_backward());
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_11: isize = self.program.limit() - self.program.cursor();
        'lab8: {
            if !self.r_step_7() {
                break 'lab8;
            }
            b_stemmed = true;
        }
        self.program.set_cursor(self.program.limit() - v_11);
        #[allow(unused_mut)]
        let mut v_12: isize = self.program.limit() - self.program.cursor();
        'lab9: {
            if !b_stemmed {
                break 'lab9;
            }
            if !self.r_step_6() {
                break 'lab9;
            }
        }
        self.program.set_cursor(self.program.limit() - v_12);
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

    /// Lucene's `r_C`.
    fn r_c(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if !(self.program.eq_s_b("ij")) {
                    break 'lab0;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_2);
        }
        if !(self.program.out_grouping_b(G_V, 97, 252)) {
            return false;
        }
        self.program.set_cursor(self.program.limit() - v_1);
        return true;
    }

    /// Lucene's `r_Lose_infix`.
    fn r_lose_infix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() >= self.program.limit() {
            return false;
        }
        self.program.inc_cursor();
        'golab0: loop {
            'lab1: {
                self.program.set_bra();
                if !(self.program.eq_s("ge")) {
                    break 'lab1;
                }
                self.program.set_ket();
                break 'golab0;
            }
            if self.program.cursor() >= self.program.limit() {
                return false;
            }
            self.program.inc_cursor();
        }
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
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        'golab2: loop {
            #[allow(unused_mut)]
            let mut v_3: isize = self.program.cursor();
            'lab3: {
                'lab4: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab5: {
                        if !(self.program.eq_s("ij")) {
                            break 'lab5;
                        }
                        break 'lab4;
                    }
                    self.program.set_cursor(v_4);
                    if !(self.program.in_grouping(G_V, 97, 252)) {
                        break 'lab3;
                    }
                }
                break 'golab2;
            }
            self.program.set_cursor(v_3);
            if self.program.cursor() >= self.program.limit() {
                return false;
            }
            self.program.inc_cursor();
        }
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_5: isize = self.program.cursor();
            'lab6: {
                'lab7: {
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.cursor();
                    'lab8: {
                        if !(self.program.eq_s("ij")) {
                            break 'lab8;
                        }
                        break 'lab7;
                    }
                    self.program.set_cursor(v_6);
                    if !(self.program.in_grouping(G_V, 97, 252)) {
                        break 'lab6;
                    }
                }
                continue '__loop1;
            }
            self.program.set_cursor(v_5);
            break;
        }
        'lab9: {
            if self.program.cursor() < self.program.limit() {
                break 'lab9;
            }
            return false;
        }
        self.program.set_cursor(v_2);
        self.b_ge_removed = true;
        self.program.slice_del();
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.cursor();
        'lab10: {
            self.program.set_bra();
            among_var = self.program.find_among(A_11);
            if among_var == 0 {
                break 'lab10;
            }
            self.program.set_ket();
            match among_var {
                1 => {
                    self.program.slice_from("e");
                }
                2 => {
                    self.program.slice_from("i");
                }
                _ => {}
            }
        }
        self.program.set_cursor(v_7);
        return true;
    }

    /// Lucene's `r_Lose_prefix`.
    fn r_lose_prefix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        if !(self.program.eq_s("ge")) {
            return false;
        }
        self.program.set_ket();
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
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        'golab0: loop {
            #[allow(unused_mut)]
            let mut v_3: isize = self.program.cursor();
            'lab1: {
                'lab2: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab3: {
                        if !(self.program.eq_s("ij")) {
                            break 'lab3;
                        }
                        break 'lab2;
                    }
                    self.program.set_cursor(v_4);
                    if !(self.program.in_grouping(G_V, 97, 252)) {
                        break 'lab1;
                    }
                }
                break 'golab0;
            }
            self.program.set_cursor(v_3);
            if self.program.cursor() >= self.program.limit() {
                return false;
            }
            self.program.inc_cursor();
        }
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_5: isize = self.program.cursor();
            'lab4: {
                'lab5: {
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.cursor();
                    'lab6: {
                        if !(self.program.eq_s("ij")) {
                            break 'lab6;
                        }
                        break 'lab5;
                    }
                    self.program.set_cursor(v_6);
                    if !(self.program.in_grouping(G_V, 97, 252)) {
                        break 'lab4;
                    }
                }
                continue '__loop1;
            }
            self.program.set_cursor(v_5);
            break;
        }
        'lab7: {
            if self.program.cursor() < self.program.limit() {
                break 'lab7;
            }
            return false;
        }
        self.program.set_cursor(v_2);
        among_var = self.program.find_among(A_9);
        match among_var {
            1 => {
                return false;
            }
            _ => {}
        }
        self.b_ge_removed = true;
        self.program.slice_del();
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.cursor();
        'lab8: {
            self.program.set_bra();
            among_var = self.program.find_among(A_10);
            if among_var == 0 {
                break 'lab8;
            }
            self.program.set_ket();
            match among_var {
                1 => {
                    self.program.slice_from("e");
                }
                2 => {
                    self.program.slice_from("i");
                }
                _ => {}
            }
        }
        self.program.set_cursor(v_7);
        return true;
    }

    /// Lucene's `r_R1`.
    fn r_r1(&mut self) -> bool {
        return self.i_p1 <= self.program.cursor();
    }

    /// Lucene's `r_R2`.
    fn r_r2(&mut self) -> bool {
        return self.i_p2 <= self.program.cursor();
    }

    /// Lucene's `r_Step_1`.
    fn r_step_1(&mut self) -> bool {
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
                self.program.slice_del();
            }
            2 => {
                if !self.r_r1() {
                    return false;
                }
                {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if !(self.program.eq_s_b("t")) {
                            break 'lab0;
                        }
                        if !self.r_r1() {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_del();
            }
            3 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("ie");
            }
            4 => 'lab1: {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    if !(self.program.eq_s_b("ar")) {
                        break 'lab2;
                    }
                    if !self.r_r1() {
                        break 'lab2;
                    }
                    if !self.r_c() {
                        break 'lab2;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                    self.program.slice_del();
                    self.r_lengthen_v();
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                'lab3: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    if !(self.program.eq_s_b("er")) {
                        break 'lab3;
                    }
                    if !self.r_r1() {
                        break 'lab3;
                    }
                    if !self.r_c() {
                        break 'lab3;
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                    self.program.slice_del();
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_from("e");
            }
            5 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("é");
            }
            6 => {
                if !self.r_r1() {
                    return false;
                }
                if !self.r_v() {
                    return false;
                }
                self.program.slice_from("au");
            }
            7 => 'lab4: {
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.limit() - self.program.cursor();
                'lab5: {
                    if !(self.program.eq_s_b("hed")) {
                        break 'lab5;
                    }
                    if !self.r_r1() {
                        break 'lab5;
                    }
                    self.program.set_bra();
                    self.program.slice_from("heid");
                    break 'lab4;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                'lab6: {
                    if !(self.program.eq_s_b("nd")) {
                        break 'lab6;
                    }
                    self.program.slice_del();
                    break 'lab4;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                'lab7: {
                    if !(self.program.eq_s_b("d")) {
                        break 'lab7;
                    }
                    if !self.r_r1() {
                        break 'lab7;
                    }
                    if !self.r_c() {
                        break 'lab7;
                    }
                    self.program.set_bra();
                    self.program.slice_del();
                    break 'lab4;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                'lab8: {
                    'lab9: {
                        #[allow(unused_mut)]
                        let mut v_6: isize = self.program.limit() - self.program.cursor();
                        'lab10: {
                            if !(self.program.eq_s_b("i")) {
                                break 'lab10;
                            }
                            break 'lab9;
                        }
                        self.program.set_cursor(self.program.limit() - v_6);
                        if !(self.program.eq_s_b("j")) {
                            break 'lab8;
                        }
                    }
                    if !self.r_v() {
                        break 'lab8;
                    }
                    self.program.slice_del();
                    break 'lab4;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_del();
                self.r_lengthen_v();
            }
            8 => {
                self.program.slice_from("nd");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Step_1c`.
    fn r_step_1c(&mut self) -> bool {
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
        if !self.r_c() {
            return false;
        }
        match among_var {
            1 => {
                {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if !(self.program.eq_s_b("n")) {
                            break 'lab0;
                        }
                        if !self.r_r1() {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                }
                'lab1: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab2: {
                        if !(self.program.eq_s_b("in")) {
                            break 'lab2;
                        }
                        if self.program.cursor() > self.program.limit_backward() {
                            break 'lab2;
                        }
                        self.program.slice_from("n");
                        break 'lab1;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    self.program.slice_del();
                }
            }
            2 => {
                {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    'lab3: {
                        if !(self.program.eq_s_b("h")) {
                            break 'lab3;
                        }
                        if !self.r_r1() {
                            break 'lab3;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                }
                {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    'lab4: {
                        if !(self.program.eq_s_b("en")) {
                            break 'lab4;
                        }
                        if self.program.cursor() > self.program.limit_backward() {
                            break 'lab4;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Step_2`.
    fn r_step_2(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => 'lab0: {
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    if !(self.program.eq_s_b("'t")) {
                        break 'lab1;
                    }
                    self.program.set_bra();
                    self.program.slice_del();
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                'lab2: {
                    if !(self.program.eq_s_b("et")) {
                        break 'lab2;
                    }
                    self.program.set_bra();
                    if !self.r_r1() {
                        break 'lab2;
                    }
                    if !self.r_c() {
                        break 'lab2;
                    }
                    self.program.slice_del();
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                'lab3: {
                    if !(self.program.eq_s_b("rnt")) {
                        break 'lab3;
                    }
                    self.program.set_bra();
                    self.program.slice_from("rn");
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                'lab4: {
                    if !(self.program.eq_s_b("t")) {
                        break 'lab4;
                    }
                    self.program.set_bra();
                    if !self.r_r1() {
                        break 'lab4;
                    }
                    if !self.r_vx() {
                        break 'lab4;
                    }
                    self.program.slice_del();
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                'lab5: {
                    if !(self.program.eq_s_b("ink")) {
                        break 'lab5;
                    }
                    self.program.set_bra();
                    self.program.slice_from("ing");
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                'lab6: {
                    if !(self.program.eq_s_b("mp")) {
                        break 'lab6;
                    }
                    self.program.set_bra();
                    self.program.slice_from("m");
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                'lab7: {
                    if !(self.program.eq_s_b("'")) {
                        break 'lab7;
                    }
                    self.program.set_bra();
                    if !self.r_r1() {
                        break 'lab7;
                    }
                    self.program.slice_del();
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                self.program.set_bra();
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("g");
            }
            3 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("lijk");
            }
            4 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("isch");
            }
            5 => {
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_del();
            }
            6 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("t");
            }
            7 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("s");
            }
            8 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("r");
            }
            9 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
                self.program
                    .insert(self.program.cursor(), self.program.cursor(), "l");
                self.r_lengthen_v();
            }
            10 => {
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_del();
                self.program
                    .insert(self.program.cursor(), self.program.cursor(), "en");
                self.r_lengthen_v();
            }
            11 => {
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_from("ief");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Step_3`.
    fn r_step_3(&mut self) -> bool {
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
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("eer");
            }
            2 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
                self.r_lengthen_v();
            }
            3 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
            }
            4 => {
                self.program.slice_from("r");
            }
            5 => 'lab0: {
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    if !(self.program.eq_s_b("ild")) {
                        break 'lab1;
                    }
                    self.program.slice_from("er");
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
                self.r_lengthen_v();
            }
            6 => {
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_from("aar");
            }
            7 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                self.program
                    .insert(self.program.cursor(), self.program.cursor(), "f");
                self.r_lengthen_v();
            }
            8 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                self.program
                    .insert(self.program.cursor(), self.program.cursor(), "g");
                self.r_lengthen_v();
            }
            9 => {
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_from("t");
            }
            10 => {
                if !self.r_r1() {
                    return false;
                }
                if !self.r_c() {
                    return false;
                }
                self.program.slice_from("d");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Step_4`.
    fn r_step_4(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                among_var = self.program.find_among_b(A_4);
                if among_var == 0 {
                    break 'lab1;
                }
                self.program.set_bra();
                match among_var {
                    1 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        self.program.slice_from("ie");
                    }
                    2 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        self.program.slice_from("eer");
                    }
                    3 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        self.program.slice_del();
                    }
                    4 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        if !self.r_v() {
                            break 'lab1;
                        }
                        self.program.slice_from("n");
                    }
                    5 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        if !self.r_v() {
                            break 'lab1;
                        }
                        self.program.slice_from("l");
                    }
                    6 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        if !self.r_v() {
                            break 'lab1;
                        }
                        self.program.slice_from("r");
                    }
                    7 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        self.program.slice_from("teer");
                    }
                    8 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        self.program.slice_from("lijk");
                    }
                    9 => {
                        if !self.r_r1() {
                            break 'lab1;
                        }
                        if !self.r_c() {
                            break 'lab1;
                        }
                        self.program.slice_del();
                        self.r_lengthen_v();
                    }
                    _ => {}
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            if self.program.find_among_b(A_5) == 0 {
                return false;
            }
            self.program.set_bra();
            if !self.r_r1() {
                return false;
            }
            {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !(self.program.eq_s_b("inn")) {
                        break 'lab2;
                    }
                    if self.program.cursor() > self.program.limit_backward() {
                        break 'lab2;
                    }
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_2);
            }
            if !self.r_c() {
                return false;
            }
            self.program.slice_del();
            self.r_lengthen_v();
        }
        return true;
    }

    /// Lucene's `r_Step_6`.
    fn r_step_6(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_7);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("b");
            }
            2 => {
                self.program.slice_from("c");
            }
            3 => {
                self.program.slice_from("d");
            }
            4 => {
                self.program.slice_from("f");
            }
            5 => {
                self.program.slice_from("g");
            }
            6 => {
                self.program.slice_from("h");
            }
            7 => {
                self.program.slice_from("j");
            }
            8 => {
                self.program.slice_from("k");
            }
            9 => {
                self.program.slice_from("l");
            }
            10 => {
                self.program.slice_from("m");
            }
            11 => {
                {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if !(self.program.eq_s_b("i")) {
                            break 'lab0;
                        }
                        if self.program.cursor() > self.program.limit_backward() {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                }
                self.program.slice_from("n");
            }
            12 => {
                self.program.slice_from("p");
            }
            13 => {
                self.program.slice_from("q");
            }
            14 => {
                self.program.slice_from("r");
            }
            15 => {
                self.program.slice_from("s");
            }
            16 => {
                self.program.slice_from("t");
            }
            17 => {
                self.program.slice_from("v");
            }
            18 => {
                self.program.slice_from("w");
            }
            19 => {
                self.program.slice_from("x");
            }
            20 => {
                self.program.slice_from("z");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Step_7`.
    fn r_step_7(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_6);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("k");
            }
            2 => {
                self.program.slice_from("f");
            }
            3 => {
                self.program.slice_from("p");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_V`.
    fn r_v(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.in_grouping_b(G_V, 97, 252)) {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            if !(self.program.eq_s_b("ij")) {
                return false;
            }
        }
        self.program.set_cursor(self.program.limit() - v_1);
        return true;
    }

    /// Lucene's `r_VX`.
    fn r_vx(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        if self.program.cursor() <= self.program.limit_backward() {
            return false;
        }
        self.program.dec_cursor();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.in_grouping_b(G_V, 97, 252)) {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            if !(self.program.eq_s_b("ij")) {
                return false;
            }
        }
        self.program.set_cursor(self.program.limit() - v_1);
        return true;
    }

    /// Lucene's `r_lengthen_V`.
    fn r_lengthen_v(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            if !(self.program.out_grouping_b(G_V_WX, 97, 252)) {
                break 'lab0;
            }
            self.program.set_ket();
            among_var = self.program.find_among_b(A_0);
            if among_var == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            match among_var {
                1 => {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.limit() - self.program.cursor();
                        'lab2: {
                            if !(self.program.out_grouping_b(G_AEIOU, 97, 252)) {
                                break 'lab2;
                            }
                            break 'lab1;
                        }
                        self.program.set_cursor(self.program.limit() - v_3);
                        if self.program.cursor() > self.program.limit_backward() {
                            break 'lab0;
                        }
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    let s_ch = self.program.slice_chars();
                    {
                        #[allow(unused_mut)]
                        let mut c: isize = self.program.cursor();
                        self.program.insert_chars(
                            self.program.cursor(),
                            self.program.cursor(),
                            &s_ch,
                        );
                        self.program.set_cursor(c);
                    }
                }
                2 => {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_5: isize = self.program.limit() - self.program.cursor();
                        'lab4: {
                            if !(self.program.out_grouping_b(G_AEIOU, 97, 252)) {
                                break 'lab4;
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_5);
                        if self.program.cursor() > self.program.limit_backward() {
                            break 'lab0;
                        }
                    }
                    {
                        #[allow(unused_mut)]
                        let mut v_6: isize = self.program.limit() - self.program.cursor();
                        'lab5: {
                            'lab6: {
                                #[allow(unused_mut)]
                                let mut v_7: isize = self.program.limit() - self.program.cursor();
                                'lab7: {
                                    if !(self.program.in_grouping_b(G_AIOU, 97, 252)) {
                                        break 'lab7;
                                    }
                                    break 'lab6;
                                }
                                self.program.set_cursor(self.program.limit() - v_7);
                                if !(self.program.in_grouping_b(G_E, 101, 235)) {
                                    break 'lab5;
                                }
                                if self.program.cursor() > self.program.limit_backward() {
                                    break 'lab5;
                                }
                            }
                            break 'lab0;
                        }
                        self.program.set_cursor(self.program.limit() - v_6);
                    }
                    {
                        #[allow(unused_mut)]
                        let mut v_8: isize = self.program.limit() - self.program.cursor();
                        'lab8: {
                            if self.program.cursor() <= self.program.limit_backward() {
                                break 'lab8;
                            }
                            self.program.dec_cursor();
                            if !(self.program.in_grouping_b(G_AIOU, 97, 252)) {
                                break 'lab8;
                            }
                            if !(self.program.out_grouping_b(G_AEIOU, 97, 252)) {
                                break 'lab8;
                            }
                            break 'lab0;
                        }
                        self.program.set_cursor(self.program.limit() - v_8);
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                    let s_ch = self.program.slice_chars();
                    {
                        #[allow(unused_mut)]
                        let mut c: isize = self.program.cursor();
                        self.program.insert_chars(
                            self.program.cursor(),
                            self.program.cursor(),
                            &s_ch,
                        );
                        self.program.set_cursor(c);
                    }
                }
                3 => {
                    self.program.slice_from("eëe");
                }
                4 => {
                    self.program.slice_from("iee");
                }
                _ => {}
            }
        }
        self.program.set_cursor(self.program.limit() - v_1);
        return true;
    }

    /// Lucene's `r_measure`.
    fn r_measure(&mut self) -> bool {
        self.i_p1 = self.program.limit();
        self.i_p2 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            '__loop1: loop {
                'lab1: {
                    if !(self.program.out_grouping(G_V, 97, 252)) {
                        break 'lab1;
                    }
                    continue '__loop1;
                }
                break;
            }
            {
                #[allow(unused_mut)]
                let mut v_2: isize = 1;
                '__loop2: loop {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.cursor();
                    'lab2: {
                        'lab3: {
                            #[allow(unused_mut)]
                            let mut v_4: isize = self.program.cursor();
                            'lab4: {
                                if !(self.program.eq_s("ij")) {
                                    break 'lab4;
                                }
                                break 'lab3;
                            }
                            self.program.set_cursor(v_4);
                            if !(self.program.in_grouping(G_V, 97, 252)) {
                                break 'lab2;
                            }
                        }
                        v_2 -= 1;
                        continue '__loop2;
                    }
                    self.program.set_cursor(v_3);
                    break;
                }
                if v_2 > 0 {
                    break 'lab0;
                }
            }
            if !(self.program.out_grouping(G_V, 97, 252)) {
                break 'lab0;
            }
            self.i_p1 = self.program.cursor();
            '__loop3: loop {
                'lab5: {
                    if !(self.program.out_grouping(G_V, 97, 252)) {
                        break 'lab5;
                    }
                    continue '__loop3;
                }
                break;
            }
            {
                #[allow(unused_mut)]
                let mut v_5: isize = 1;
                '__loop4: loop {
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.cursor();
                    'lab6: {
                        'lab7: {
                            #[allow(unused_mut)]
                            let mut v_7: isize = self.program.cursor();
                            'lab8: {
                                if !(self.program.eq_s("ij")) {
                                    break 'lab8;
                                }
                                break 'lab7;
                            }
                            self.program.set_cursor(v_7);
                            if !(self.program.in_grouping(G_V, 97, 252)) {
                                break 'lab6;
                            }
                        }
                        v_5 -= 1;
                        continue '__loop4;
                    }
                    self.program.set_cursor(v_6);
                    break;
                }
                if v_5 > 0 {
                    break 'lab0;
                }
            }
            if !(self.program.out_grouping(G_V, 97, 252)) {
                break 'lab0;
            }
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        return true;
    }
}

impl Default for DutchStemmer {
    fn default() -> Self {
        DutchStemmer::new()
    }
}
