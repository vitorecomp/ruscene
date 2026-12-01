//! The Snowball German stemmer, Lucene's
//! `org.tartarus.snowball.ext.GermanStemmer`.
//!
//! Generated from Lucene's `GermanStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::german`. The `Among`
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
    Among::new("", -1, 5),
    Among::new("ae", 0, 2),
    Among::new("oe", 0, 3),
    Among::new("qu", 0, -1),
    Among::new("ue", 0, 4),
    Among::new("ß", 0, 1),
];

const A_1: &[Among] = &[
    Among::new("", -1, 5),
    Among::new("U", 0, 2),
    Among::new("Y", 0, 1),
    Among::new("ä", 0, 3),
    Among::new("ö", 0, 4),
    Among::new("ü", 0, 2),
];

const A_2: &[Among] = &[
    Among::new("e", -1, 3),
    Among::new("em", -1, 1),
    Among::new("en", -1, 3),
    Among::new("erinnen", 2, 2),
    Among::new("erin", -1, 2),
    Among::new("ln", -1, 5),
    Among::new("ern", -1, 2),
    Among::new("er", -1, 2),
    Among::new("s", -1, 4),
    Among::new("es", 8, 3),
    Among::new("lns", 8, 5),
];

const A_3: &[Among] = &[
    Among::new("tick", -1, -1),
    Among::new("plan", -1, -1),
    Among::new("geordn", -1, -1),
    Among::new("intern", -1, -1),
    Among::new("tr", -1, -1),
];

const A_4: &[Among] = &[
    Among::new("en", -1, 1),
    Among::new("er", -1, 1),
    Among::new("et", -1, 3),
    Among::new("st", -1, 2),
    Among::new("est", 3, 1),
];

const A_5: &[Among] = &[Among::new("ig", -1, 1), Among::new("lich", -1, 1)];

const A_6: &[Among] = &[
    Among::new("end", -1, 1),
    Among::new("ig", -1, 2),
    Among::new("ung", -1, 1),
    Among::new("lich", -1, 3),
    Among::new("isch", -1, 2),
    Among::new("ik", -1, 2),
    Among::new("heit", -1, 3),
    Among::new("keit", -1, 4),
];

const G_V: &[u8] = &[
    17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 32, 8,
];

const G_ET_ENDING: &[u8] = &[
    1, 128, 198, 227, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128,
];

const G_S_ENDING: &[u8] = &[117, 30, 5];

const G_ST_ENDING: &[u8] = &[117, 30, 4];

/// The Snowball German stemmer, Lucene's
/// `org.tartarus.snowball.ext.GermanStemmer`.
#[derive(Clone, Debug)]
pub struct GermanStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
}

impl GermanStemmer {
    /// Creates the stemmer, as `new GermanStemmer()`.
    pub fn new() -> Self {
        GermanStemmer {
            program: Program::new(),
            i_p2: 0,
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
        self.r_prelude();
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        self.r_mark_regions();
        self.program.set_cursor(v_2);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        self.r_standard_suffix();
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.cursor();
        self.r_postlude();
        self.program.set_cursor(v_3);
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

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut i_x: isize = 0;
        self.i_p1 = self.program.limit();
        self.i_p2 = self.program.limit();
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
        if !self.program.go_out_grouping(G_V, 97, 252) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_V, 97, 252) {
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
        if !self.program.go_out_grouping(G_V, 97, 252) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_V, 97, 252) {
            return false;
        }
        self.program.inc_cursor();
        self.i_p2 = self.program.cursor();
        return true;
    }

    /// Lucene's `r_postlude`.
    fn r_postlude(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                self.program.set_bra();
                among_var = self.program.find_among(A_1);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("y");
                    }
                    2 => {
                        self.program.slice_from("u");
                    }
                    3 => {
                        self.program.slice_from("a");
                    }
                    4 => {
                        self.program.slice_from("o");
                    }
                    5 => {
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab0;
                        }
                        self.program.inc_cursor();
                    }
                    _ => {}
                }
                continue '__loop1;
            }
            self.program.set_cursor(v_1);
            break;
        }
        return true;
    }

    /// Lucene's `r_prelude`.
    fn r_prelude(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.cursor();
            'lab0: {
                'golab1: loop {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.cursor();
                    'lab2: {
                        if !(self.program.in_grouping(G_V, 97, 252)) {
                            break 'lab2;
                        }
                        self.program.set_bra();
                        'lab3: {
                            #[allow(unused_mut)]
                            let mut v_4: isize = self.program.cursor();
                            'lab4: {
                                if !(self.program.eq_s("u")) {
                                    break 'lab4;
                                }
                                self.program.set_ket();
                                if !(self.program.in_grouping(G_V, 97, 252)) {
                                    break 'lab4;
                                }
                                self.program.slice_from("U");
                                break 'lab3;
                            }
                            self.program.set_cursor(v_4);
                            if !(self.program.eq_s("y")) {
                                break 'lab2;
                            }
                            self.program.set_ket();
                            if !(self.program.in_grouping(G_V, 97, 252)) {
                                break 'lab2;
                            }
                            self.program.slice_from("Y");
                        }
                        self.program.set_cursor(v_3);
                        break 'golab1;
                    }
                    self.program.set_cursor(v_3);
                    if self.program.cursor() >= self.program.limit() {
                        break 'lab0;
                    }
                    self.program.inc_cursor();
                }
                continue '__loop1;
            }
            self.program.set_cursor(v_2);
            break;
        }
        self.program.set_cursor(v_1);
        '__loop2: loop {
            #[allow(unused_mut)]
            let mut v_5: isize = self.program.cursor();
            'lab5: {
                self.program.set_bra();
                among_var = self.program.find_among(A_0);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("ss");
                    }
                    2 => {
                        self.program.slice_from("ä");
                    }
                    3 => {
                        self.program.slice_from("ö");
                    }
                    4 => {
                        self.program.slice_from("ü");
                    }
                    5 => {
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab5;
                        }
                        self.program.inc_cursor();
                    }
                    _ => {}
                }
                continue '__loop2;
            }
            self.program.set_cursor(v_5);
            break;
        }
        return true;
    }

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            among_var = self.program.find_among_b(A_2);
            if among_var == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            if !self.r_r1() {
                break 'lab0;
            }
            match among_var {
                1 => {
                    {
                        #[allow(unused_mut)]
                        let mut v_2: isize = self.program.limit() - self.program.cursor();
                        'lab1: {
                            if !(self.program.eq_s_b("syst")) {
                                break 'lab1;
                            }
                            break 'lab0;
                        }
                        self.program.set_cursor(self.program.limit() - v_2);
                    }
                    self.program.slice_del();
                }
                2 => {
                    self.program.slice_del();
                }
                3 => {
                    self.program.slice_del();
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    'lab2: {
                        self.program.set_ket();
                        if !(self.program.eq_s_b("s")) {
                            self.program.set_cursor(self.program.limit() - v_3);
                            break 'lab2;
                        }
                        self.program.set_bra();
                        if !(self.program.eq_s_b("nis")) {
                            self.program.set_cursor(self.program.limit() - v_3);
                            break 'lab2;
                        }
                        self.program.slice_del();
                    }
                }
                4 => {
                    if !(self.program.in_grouping_b(G_S_ENDING, 98, 116)) {
                        break 'lab0;
                    }
                    self.program.slice_del();
                }
                5 => {
                    self.program.slice_from("l");
                }
                _ => {}
            }
        }
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        'lab3: {
            self.program.set_ket();
            among_var = self.program.find_among_b(A_4);
            if among_var == 0 {
                break 'lab3;
            }
            self.program.set_bra();
            if !self.r_r1() {
                break 'lab3;
            }
            match among_var {
                1 => {
                    self.program.slice_del();
                }
                2 => {
                    if !(self.program.in_grouping_b(G_ST_ENDING, 98, 116)) {
                        break 'lab3;
                    }
                    {
                        #[allow(unused_mut)]
                        let mut c: isize = self.program.cursor() - 3;
                        if c < self.program.limit_backward() {
                            break 'lab3;
                        }
                        self.program.set_cursor(c);
                    }
                    self.program.slice_del();
                }
                3 => {
                    #[allow(unused_mut)]
                    let mut v_5: isize = self.program.limit() - self.program.cursor();
                    if !(self.program.in_grouping_b(G_ET_ENDING, 85, 228)) {
                        break 'lab3;
                    }
                    self.program.set_cursor(self.program.limit() - v_5);
                    {
                        #[allow(unused_mut)]
                        let mut v_6: isize = self.program.limit() - self.program.cursor();
                        'lab4: {
                            if self.program.find_among_b(A_3) == 0 {
                                break 'lab4;
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_6);
                    }
                    self.program.slice_del();
                }
                _ => {}
            }
        }
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        'lab5: {
            self.program.set_ket();
            among_var = self.program.find_among_b(A_6);
            if among_var == 0 {
                break 'lab5;
            }
            self.program.set_bra();
            if !self.r_r2() {
                break 'lab5;
            }
            match among_var {
                1 => {
                    self.program.slice_del();
                    #[allow(unused_mut)]
                    let mut v_8: isize = self.program.limit() - self.program.cursor();
                    'lab6: {
                        self.program.set_ket();
                        if !(self.program.eq_s_b("ig")) {
                            self.program.set_cursor(self.program.limit() - v_8);
                            break 'lab6;
                        }
                        self.program.set_bra();
                        {
                            #[allow(unused_mut)]
                            let mut v_9: isize = self.program.limit() - self.program.cursor();
                            'lab7: {
                                if !(self.program.eq_s_b("e")) {
                                    break 'lab7;
                                }
                                self.program.set_cursor(self.program.limit() - v_8);
                                break 'lab6;
                            }
                            self.program.set_cursor(self.program.limit() - v_9);
                        }
                        if !self.r_r2() {
                            self.program.set_cursor(self.program.limit() - v_8);
                            break 'lab6;
                        }
                        self.program.slice_del();
                    }
                }
                2 => {
                    {
                        #[allow(unused_mut)]
                        let mut v_10: isize = self.program.limit() - self.program.cursor();
                        'lab8: {
                            if !(self.program.eq_s_b("e")) {
                                break 'lab8;
                            }
                            break 'lab5;
                        }
                        self.program.set_cursor(self.program.limit() - v_10);
                    }
                    self.program.slice_del();
                }
                3 => {
                    self.program.slice_del();
                    #[allow(unused_mut)]
                    let mut v_11: isize = self.program.limit() - self.program.cursor();
                    'lab9: {
                        self.program.set_ket();
                        'lab10: {
                            #[allow(unused_mut)]
                            let mut v_12: isize = self.program.limit() - self.program.cursor();
                            'lab11: {
                                if !(self.program.eq_s_b("er")) {
                                    break 'lab11;
                                }
                                break 'lab10;
                            }
                            self.program.set_cursor(self.program.limit() - v_12);
                            if !(self.program.eq_s_b("en")) {
                                self.program.set_cursor(self.program.limit() - v_11);
                                break 'lab9;
                            }
                        }
                        self.program.set_bra();
                        if !self.r_r1() {
                            self.program.set_cursor(self.program.limit() - v_11);
                            break 'lab9;
                        }
                        self.program.slice_del();
                    }
                }
                4 => {
                    self.program.slice_del();
                    #[allow(unused_mut)]
                    let mut v_13: isize = self.program.limit() - self.program.cursor();
                    'lab12: {
                        self.program.set_ket();
                        if self.program.find_among_b(A_5) == 0 {
                            self.program.set_cursor(self.program.limit() - v_13);
                            break 'lab12;
                        }
                        self.program.set_bra();
                        if !self.r_r2() {
                            self.program.set_cursor(self.program.limit() - v_13);
                            break 'lab12;
                        }
                        self.program.slice_del();
                    }
                }
                _ => {}
            }
        }
        self.program.set_cursor(self.program.limit() - v_7);
        return true;
    }
}

impl Default for GermanStemmer {
    fn default() -> Self {
        GermanStemmer::new()
    }
}
