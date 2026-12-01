//! The Snowball Russian stemmer, Lucene's
//! `org.tartarus.snowball.ext.RussianStemmer`.
//!
//! Generated from Lucene's `RussianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::russian`. The `Among`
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
    Among::new("в", -1, 1),
    Among::new("ив", 0, 2),
    Among::new("ыв", 0, 2),
    Among::new("вши", -1, 1),
    Among::new("ивши", 3, 2),
    Among::new("ывши", 3, 2),
    Among::new("вшись", -1, 1),
    Among::new("ившись", 6, 2),
    Among::new("ывшись", 6, 2),
];

const A_1: &[Among] = &[
    Among::new("ее", -1, 1),
    Among::new("ие", -1, 1),
    Among::new("ое", -1, 1),
    Among::new("ые", -1, 1),
    Among::new("ими", -1, 1),
    Among::new("ыми", -1, 1),
    Among::new("ей", -1, 1),
    Among::new("ий", -1, 1),
    Among::new("ой", -1, 1),
    Among::new("ый", -1, 1),
    Among::new("ем", -1, 1),
    Among::new("им", -1, 1),
    Among::new("ом", -1, 1),
    Among::new("ым", -1, 1),
    Among::new("его", -1, 1),
    Among::new("ого", -1, 1),
    Among::new("ему", -1, 1),
    Among::new("ому", -1, 1),
    Among::new("их", -1, 1),
    Among::new("ых", -1, 1),
    Among::new("ею", -1, 1),
    Among::new("ою", -1, 1),
    Among::new("ую", -1, 1),
    Among::new("юю", -1, 1),
    Among::new("ая", -1, 1),
    Among::new("яя", -1, 1),
];

const A_2: &[Among] = &[
    Among::new("ем", -1, 1),
    Among::new("нн", -1, 1),
    Among::new("вш", -1, 1),
    Among::new("ивш", 2, 2),
    Among::new("ывш", 2, 2),
    Among::new("щ", -1, 1),
    Among::new("ющ", 5, 1),
    Among::new("ующ", 6, 2),
];

const A_3: &[Among] = &[Among::new("сь", -1, 1), Among::new("ся", -1, 1)];

const A_4: &[Among] = &[
    Among::new("ла", -1, 1),
    Among::new("ила", 0, 2),
    Among::new("ыла", 0, 2),
    Among::new("на", -1, 1),
    Among::new("ена", 3, 2),
    Among::new("ете", -1, 1),
    Among::new("ите", -1, 2),
    Among::new("йте", -1, 1),
    Among::new("ейте", 7, 2),
    Among::new("уйте", 7, 2),
    Among::new("ли", -1, 1),
    Among::new("или", 10, 2),
    Among::new("ыли", 10, 2),
    Among::new("й", -1, 1),
    Among::new("ей", 13, 2),
    Among::new("уй", 13, 2),
    Among::new("л", -1, 1),
    Among::new("ил", 16, 2),
    Among::new("ыл", 16, 2),
    Among::new("ем", -1, 1),
    Among::new("им", -1, 2),
    Among::new("ым", -1, 2),
    Among::new("н", -1, 1),
    Among::new("ен", 22, 2),
    Among::new("ло", -1, 1),
    Among::new("ило", 24, 2),
    Among::new("ыло", 24, 2),
    Among::new("но", -1, 1),
    Among::new("ено", 27, 2),
    Among::new("нно", 27, 1),
    Among::new("ет", -1, 1),
    Among::new("ует", 30, 2),
    Among::new("ит", -1, 2),
    Among::new("ыт", -1, 2),
    Among::new("ют", -1, 1),
    Among::new("уют", 34, 2),
    Among::new("ят", -1, 2),
    Among::new("ны", -1, 1),
    Among::new("ены", 37, 2),
    Among::new("ть", -1, 1),
    Among::new("ить", 39, 2),
    Among::new("ыть", 39, 2),
    Among::new("ешь", -1, 1),
    Among::new("ишь", -1, 2),
    Among::new("ю", -1, 2),
    Among::new("ую", 44, 2),
];

const A_5: &[Among] = &[
    Among::new("а", -1, 1),
    Among::new("ев", -1, 1),
    Among::new("ов", -1, 1),
    Among::new("е", -1, 1),
    Among::new("ие", 3, 1),
    Among::new("ье", 3, 1),
    Among::new("и", -1, 1),
    Among::new("еи", 6, 1),
    Among::new("ии", 6, 1),
    Among::new("ами", 6, 1),
    Among::new("ями", 6, 1),
    Among::new("иями", 10, 1),
    Among::new("й", -1, 1),
    Among::new("ей", 12, 1),
    Among::new("ией", 13, 1),
    Among::new("ий", 12, 1),
    Among::new("ой", 12, 1),
    Among::new("ам", -1, 1),
    Among::new("ем", -1, 1),
    Among::new("ием", 18, 1),
    Among::new("ом", -1, 1),
    Among::new("ям", -1, 1),
    Among::new("иям", 21, 1),
    Among::new("о", -1, 1),
    Among::new("у", -1, 1),
    Among::new("ах", -1, 1),
    Among::new("ях", -1, 1),
    Among::new("иях", 26, 1),
    Among::new("ы", -1, 1),
    Among::new("ь", -1, 1),
    Among::new("ю", -1, 1),
    Among::new("ию", 30, 1),
    Among::new("ью", 30, 1),
    Among::new("я", -1, 1),
    Among::new("ия", 33, 1),
    Among::new("ья", 33, 1),
];

const A_6: &[Among] = &[Among::new("ост", -1, 1), Among::new("ость", -1, 1)];

const A_7: &[Among] = &[
    Among::new("ейше", -1, 1),
    Among::new("н", -1, 2),
    Among::new("ейш", -1, 1),
    Among::new("ь", -1, 3),
];

const G_V: &[u8] = &[33, 65, 8, 232];

/// The Snowball Russian stemmer, Lucene's
/// `org.tartarus.snowball.ext.RussianStemmer`.
#[derive(Clone, Debug)]
pub struct RussianStemmer {
    program: Program,
    i_p2: isize,
    i_pv: isize,
}

impl RussianStemmer {
    /// Creates the stemmer, as `new RussianStemmer()`.
    pub fn new() -> Self {
        RussianStemmer {
            program: Program::new(),
            i_p2: 0,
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
        'lab0: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab1: {
                    'golab2: loop {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab3: {
                            self.program.set_bra();
                            if !(self.program.eq_s("ё")) {
                                break 'lab3;
                            }
                            self.program.set_ket();
                            self.program.set_cursor(v_3);
                            break 'golab2;
                        }
                        self.program.set_cursor(v_3);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab1;
                        }
                        self.program.inc_cursor();
                    }
                    self.program.slice_from("е");
                    continue '__loop1;
                }
                self.program.set_cursor(v_2);
                break;
            }
        }
        self.program.set_cursor(v_1);
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        if self.program.cursor() < self.i_pv {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_pv);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        'lab4: {
            'lab5: {
                #[allow(unused_mut)]
                let mut v_6: isize = self.program.limit() - self.program.cursor();
                'lab6: {
                    if !self.r_perfective_gerund() {
                        break 'lab6;
                    }
                    break 'lab5;
                }
                self.program.set_cursor(self.program.limit() - v_6);
                #[allow(unused_mut)]
                let mut v_7: isize = self.program.limit() - self.program.cursor();
                'lab7: {
                    if !self.r_reflexive() {
                        self.program.set_cursor(self.program.limit() - v_7);
                        break 'lab7;
                    }
                }
                'lab8: {
                    #[allow(unused_mut)]
                    let mut v_8: isize = self.program.limit() - self.program.cursor();
                    'lab9: {
                        if !self.r_adjectival() {
                            break 'lab9;
                        }
                        break 'lab8;
                    }
                    self.program.set_cursor(self.program.limit() - v_8);
                    'lab10: {
                        if !self.r_verb() {
                            break 'lab10;
                        }
                        break 'lab8;
                    }
                    self.program.set_cursor(self.program.limit() - v_8);
                    if !self.r_noun() {
                        break 'lab4;
                    }
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_5);
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.limit() - self.program.cursor();
        'lab11: {
            self.program.set_ket();
            if !(self.program.eq_s_b("и")) {
                self.program.set_cursor(self.program.limit() - v_9);
                break 'lab11;
            }
            self.program.set_bra();
            self.program.slice_del();
        }
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.limit() - self.program.cursor();
        self.r_derivational();
        self.program.set_cursor(self.program.limit() - v_10);
        #[allow(unused_mut)]
        let mut v_11: isize = self.program.limit() - self.program.cursor();
        self.r_tidy_up();
        self.program.set_cursor(self.program.limit() - v_11);
        self.program.set_limit_backward(v_4);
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

    /// Lucene's `r_R2`.
    fn r_r2(&mut self) -> bool {
        return self.i_p2 <= self.program.cursor();
    }

    /// Lucene's `r_adjectival`.
    fn r_adjectival(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if !self.r_adjective() {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            among_var = self.program.find_among_b(A_2);
            if among_var == 0 {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
            self.program.set_bra();
            match among_var {
                1 => {
                    'lab1: {
                        #[allow(unused_mut)]
                        let mut v_2: isize = self.program.limit() - self.program.cursor();
                        'lab2: {
                            if !(self.program.eq_s_b("а")) {
                                break 'lab2;
                            }
                            break 'lab1;
                        }
                        self.program.set_cursor(self.program.limit() - v_2);
                        if !(self.program.eq_s_b("я")) {
                            self.program.set_cursor(self.program.limit() - v_1);
                            break 'lab0;
                        }
                    }
                    self.program.slice_del();
                }
                2 => {
                    self.program.slice_del();
                }
                _ => {}
            }
        }
        return true;
    }

    /// Lucene's `r_adjective`.
    fn r_adjective(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_1) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_derivational`.
    fn r_derivational(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_6) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r2() {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.i_pv = self.program.limit();
        self.i_p2 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            if !self.program.go_out_grouping(G_V, 1072, 1103) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_pv = self.program.cursor();
            if !self.program.go_in_grouping(G_V, 1072, 1103) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_out_grouping(G_V, 1072, 1103) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 1072, 1103) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_noun`.
    fn r_noun(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_5) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_perfective_gerund`.
    fn r_perfective_gerund(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_0);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.eq_s_b("а")) {
                            break 'lab1;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                    if !(self.program.eq_s_b("я")) {
                        return false;
                    }
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_reflexive`.
    fn r_reflexive(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_3) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_tidy_up`.
    fn r_tidy_up(&mut self) -> bool {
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
                self.program.slice_del();
                self.program.set_ket();
                if !(self.program.eq_s_b("н")) {
                    return false;
                }
                self.program.set_bra();
                if !(self.program.eq_s_b("н")) {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !(self.program.eq_s_b("н")) {
                    return false;
                }
                self.program.slice_del();
            }
            3 => {
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_verb`.
    fn r_verb(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_4);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.eq_s_b("а")) {
                            break 'lab1;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                    if !(self.program.eq_s_b("я")) {
                        return false;
                    }
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }
}

impl Default for RussianStemmer {
    fn default() -> Self {
        RussianStemmer::new()
    }
}
