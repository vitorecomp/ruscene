//! The Snowball Indonesian stemmer, Lucene's
//! `org.tartarus.snowball.ext.IndonesianStemmer`.
//!
//! Generated from Lucene's `IndonesianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::indonesian`. The `Among`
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
    Among::new("kah", -1, 1),
    Among::new("lah", -1, 1),
    Among::new("pun", -1, 1),
];

const A_1: &[Among] = &[
    Among::new("nya", -1, 1),
    Among::new("ku", -1, 1),
    Among::new("mu", -1, 1),
];

const A_2: &[Among] = &[Among::new("i", -1, 2), Among::new("an", -1, 1)];

const A_3: &[Among] = &[
    Among::new("di", -1, 1),
    Among::new("ke", -1, 3),
    Among::new("me", -1, 1),
    Among::new("mem", 2, 5),
    Among::new("men", 2, 2),
    Among::new("meng", 4, 1),
    Among::new("pem", -1, 6),
    Among::new("pen", -1, 4),
    Among::new("peng", 7, 3),
    Among::new("ter", -1, 1),
];

const A_4: &[Among] = &[Among::new("be", -1, 2), Among::new("pe", -1, 1)];

const G_VOWEL: &[u8] = &[17, 65, 16];

/// The Snowball Indonesian stemmer, Lucene's
/// `org.tartarus.snowball.ext.IndonesianStemmer`.
#[derive(Clone, Debug)]
pub struct IndonesianStemmer {
    program: Program,
    i_prefix: isize,
    i_measure: isize,
}

impl IndonesianStemmer {
    /// Creates the stemmer, as `new IndonesianStemmer()`.
    pub fn new() -> Self {
        IndonesianStemmer {
            program: Program::new(),
            i_prefix: 0,
            i_measure: 0,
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
        self.i_measure = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab1: {
                    if !self.program.go_out_grouping(G_VOWEL, 97, 117) {
                        break 'lab1;
                    }
                    self.program.inc_cursor();
                    self.i_measure += 1;
                    continue '__loop1;
                }
                self.program.set_cursor(v_2);
                break;
            }
        }
        self.program.set_cursor(v_1);
        if self.i_measure <= 2 {
            return false;
        }
        self.i_prefix = 0;
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_remove_particle();
        self.program.set_cursor(self.program.limit() - v_3);
        if self.i_measure <= 2 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_remove_possessive_pronoun();
        self.program.set_cursor(self.program.limit() - v_4);
        self.program.set_cursor(self.program.limit_backward());
        if self.i_measure <= 2 {
            return false;
        }
        'lab2: {
            #[allow(unused_mut)]
            let mut v_5: isize = self.program.cursor();
            'lab3: {
                #[allow(unused_mut)]
                let mut v_6: isize = self.program.cursor();
                if !self.r_remove_first_order_prefix() {
                    break 'lab3;
                }
                #[allow(unused_mut)]
                let mut v_7: isize = self.program.cursor();
                'lab4: {
                    #[allow(unused_mut)]
                    let mut v_8: isize = self.program.cursor();
                    if self.i_measure <= 2 {
                        break 'lab4;
                    }
                    self.program.set_limit_backward(self.program.cursor());
                    self.program.set_cursor(self.program.limit());
                    if !self.r_remove_suffix() {
                        break 'lab4;
                    }
                    self.program.set_cursor(self.program.limit_backward());
                    self.program.set_cursor(v_8);
                    if self.i_measure <= 2 {
                        break 'lab4;
                    }
                    if !self.r_remove_second_order_prefix() {
                        break 'lab4;
                    }
                }
                self.program.set_cursor(v_7);
                self.program.set_cursor(v_6);
                break 'lab2;
            }
            self.program.set_cursor(v_5);
            #[allow(unused_mut)]
            let mut v_9: isize = self.program.cursor();
            self.r_remove_second_order_prefix();
            self.program.set_cursor(v_9);
            #[allow(unused_mut)]
            let mut v_10: isize = self.program.cursor();
            'lab5: {
                if self.i_measure <= 2 {
                    break 'lab5;
                }
                self.program.set_limit_backward(self.program.cursor());
                self.program.set_cursor(self.program.limit());
                if !self.r_remove_suffix() {
                    break 'lab5;
                }
                self.program.set_cursor(self.program.limit_backward());
            }
            self.program.set_cursor(v_10);
        }
        return true;
    }

    /// Loads `term`, stems it, and returns the stem, as `SnowballFilter` does.
    pub fn stem_str(term: &str) -> String {
        let mut stemmer = Self::new();
        stemmer.set_current(term);
        stemmer.stem();
        stemmer.get_current()
    }

    /// Lucene's `r_remove_first_order_prefix`.
    fn r_remove_first_order_prefix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_3);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                self.program.slice_del();
                self.i_prefix = 1;
                self.i_measure -= 1;
            }
            2 => 'lab0: {
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.cursor();
                'lab1: {
                    if !(self.program.eq_s("y")) {
                        break 'lab1;
                    }
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.cursor();
                    if !(self.program.in_grouping(G_VOWEL, 97, 117)) {
                        break 'lab1;
                    }
                    self.program.set_cursor(v_2);
                    self.program.set_ket();
                    self.program.slice_from("s");
                    self.i_prefix = 1;
                    self.i_measure -= 1;
                    break 'lab0;
                }
                self.program.set_cursor(v_1);
                self.program.slice_del();
                self.i_prefix = 1;
                self.i_measure -= 1;
            }
            3 => {
                self.program.slice_del();
                self.i_prefix = 3;
                self.i_measure -= 1;
            }
            4 => 'lab2: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.cursor();
                'lab3: {
                    if !(self.program.eq_s("y")) {
                        break 'lab3;
                    }
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    if !(self.program.in_grouping(G_VOWEL, 97, 117)) {
                        break 'lab3;
                    }
                    self.program.set_cursor(v_4);
                    self.program.set_ket();
                    self.program.slice_from("s");
                    self.i_prefix = 3;
                    self.i_measure -= 1;
                    break 'lab2;
                }
                self.program.set_cursor(v_3);
                self.program.slice_del();
                self.i_prefix = 3;
                self.i_measure -= 1;
            }
            5 => {
                self.i_prefix = 1;
                self.i_measure -= 1;
                'lab4: {
                    #[allow(unused_mut)]
                    let mut v_5: isize = self.program.cursor();
                    'lab5: {
                        #[allow(unused_mut)]
                        let mut v_6: isize = self.program.cursor();
                        if !(self.program.in_grouping(G_VOWEL, 97, 117)) {
                            break 'lab5;
                        }
                        self.program.set_cursor(v_6);
                        self.program.slice_from("p");
                        break 'lab4;
                    }
                    self.program.set_cursor(v_5);
                    self.program.slice_del();
                }
            }
            6 => {
                self.i_prefix = 3;
                self.i_measure -= 1;
                'lab6: {
                    #[allow(unused_mut)]
                    let mut v_7: isize = self.program.cursor();
                    'lab7: {
                        #[allow(unused_mut)]
                        let mut v_8: isize = self.program.cursor();
                        if !(self.program.in_grouping(G_VOWEL, 97, 117)) {
                            break 'lab7;
                        }
                        self.program.set_cursor(v_8);
                        self.program.slice_from("p");
                        break 'lab6;
                    }
                    self.program.set_cursor(v_7);
                    self.program.slice_del();
                }
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_remove_particle`.
    fn r_remove_particle(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_0) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.i_measure -= 1;
        return true;
    }

    /// Lucene's `r_remove_possessive_pronoun`.
    fn r_remove_possessive_pronoun(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_1) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.i_measure -= 1;
        return true;
    }

    /// Lucene's `r_remove_second_order_prefix`.
    fn r_remove_second_order_prefix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_4);
        if among_var == 0 {
            return false;
        }
        match among_var {
            1 => 'lab0: {
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.cursor();
                'lab1: {
                    if !(self.program.eq_s("r")) {
                        break 'lab1;
                    }
                    self.program.set_ket();
                    self.i_prefix = 2;
                    break 'lab0;
                }
                self.program.set_cursor(v_1);
                'lab2: {
                    if !(self.program.eq_s("l")) {
                        break 'lab2;
                    }
                    self.program.set_ket();
                    if !(self.program.eq_s("ajar")) {
                        break 'lab2;
                    }
                    break 'lab0;
                }
                self.program.set_cursor(v_1);
                self.program.set_ket();
                self.i_prefix = 2;
            }
            2 => {
                'lab3: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.cursor();
                    'lab4: {
                        if !(self.program.eq_s("r")) {
                            break 'lab4;
                        }
                        self.program.set_ket();
                        break 'lab3;
                    }
                    self.program.set_cursor(v_2);
                    'lab5: {
                        if !(self.program.eq_s("l")) {
                            break 'lab5;
                        }
                        self.program.set_ket();
                        if !(self.program.eq_s("ajar")) {
                            break 'lab5;
                        }
                        break 'lab3;
                    }
                    self.program.set_cursor(v_2);
                    self.program.set_ket();
                    if !(self.program.out_grouping(G_VOWEL, 97, 117)) {
                        return false;
                    }
                    if !(self.program.eq_s("er")) {
                        return false;
                    }
                }
                self.i_prefix = 4;
            }
            _ => {}
        }
        self.i_measure -= 1;
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_remove_suffix`.
    fn r_remove_suffix(&mut self) -> bool {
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
                    if self.i_prefix == 3 {
                        break 'lab1;
                    }
                    if self.i_prefix == 2 {
                        break 'lab1;
                    }
                    if !(self.program.eq_s_b("k")) {
                        break 'lab1;
                    }
                    self.program.set_bra();
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                if self.i_prefix == 1 {
                    return false;
                }
            }
            2 => {
                if self.i_prefix > 2 {
                    return false;
                }
                {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab2: {
                        if !(self.program.eq_s_b("s")) {
                            break 'lab2;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                }
            }
            _ => {}
        }
        self.program.slice_del();
        self.i_measure -= 1;
        return true;
    }
}

impl Default for IndonesianStemmer {
    fn default() -> Self {
        IndonesianStemmer::new()
    }
}
