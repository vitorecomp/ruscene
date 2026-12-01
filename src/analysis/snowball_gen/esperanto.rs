//! The Snowball Esperanto stemmer, Lucene's
//! `org.tartarus.snowball.ext.EsperantoStemmer`.
//!
//! Generated from Lucene's `EsperantoStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::esperanto`. The `Among`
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
    Among::new("", -1, 14),
    Among::new("-", 0, 13),
    Among::new("cx", 0, 1),
    Among::new("gx", 0, 2),
    Among::new("hx", 0, 3),
    Among::new("jx", 0, 4),
    Among::new("q", 0, 12),
    Among::new("sx", 0, 5),
    Among::new("ux", 0, 6),
    Among::new("w", 0, 12),
    Among::new("x", 0, 12),
    Among::new("y", 0, 12),
    Among::new("á", 0, 7),
    Among::new("é", 0, 8),
    Among::new("í", 0, 9),
    Among::new("ó", 0, 10),
    Among::new("ú", 0, 11),
];

const A_1: &[Among] = &[
    Among::new("as", -1, -1),
    Among::new("i", -1, -1),
    Among::new("is", 1, -1),
    Among::new("os", -1, -1),
    Among::new("u", -1, -1),
    Among::new("us", 4, -1),
];

const A_2: &[Among] = &[
    Among::new("ci", -1, -1),
    Among::new("gi", -1, -1),
    Among::new("hi", -1, -1),
    Among::new("li", -1, -1),
    Among::new("ili", 3, -1),
    Among::new("ŝli", 3, -1),
    Among::new("mi", -1, -1),
    Among::new("ni", -1, -1),
    Among::new("oni", 7, -1),
    Among::new("ri", -1, -1),
    Among::new("si", -1, -1),
    Among::new("vi", -1, -1),
    Among::new("ivi", 11, -1),
    Among::new("ĝi", -1, -1),
    Among::new("ŝi", -1, -1),
    Among::new("iŝi", 14, -1),
    Among::new("malŝi", 14, -1),
];

const A_3: &[Among] = &[
    Among::new("amb", -1, -1),
    Among::new("bald", -1, -1),
    Among::new("malbald", 1, -1),
    Among::new("morg", -1, -1),
    Among::new("postmorg", 3, -1),
    Among::new("adi", -1, -1),
    Among::new("hodi", -1, -1),
    Among::new("ank", -1, -1),
    Among::new("ĉirk", -1, -1),
    Among::new("tutĉirk", 8, -1),
    Among::new("presk", -1, -1),
    Among::new("almen", -1, -1),
    Among::new("apen", -1, -1),
    Among::new("hier", -1, -1),
    Among::new("antaŭhier", 13, -1),
    Among::new("malgr", -1, -1),
    Among::new("ankor", -1, -1),
    Among::new("kontr", -1, -1),
    Among::new("anstat", -1, -1),
    Among::new("kvaz", -1, -1),
];

const A_4: &[Among] = &[Among::new("aliu", -1, -1), Among::new("unu", -1, -1)];

const A_5: &[Among] = &[
    Among::new("aha", -1, -1),
    Among::new("haha", 0, -1),
    Among::new("haleluja", -1, -1),
    Among::new("hola", -1, -1),
    Among::new("hosana", -1, -1),
    Among::new("maltra", -1, -1),
    Among::new("hura", -1, -1),
    Among::new("ĥaĥa", -1, -1),
    Among::new("ekde", -1, -1),
    Among::new("elde", -1, -1),
    Among::new("disde", -1, -1),
    Among::new("ehe", -1, -1),
    Among::new("maltre", -1, -1),
    Among::new("dirlididi", -1, -1),
    Among::new("malpli", -1, -1),
    Among::new("malĉi", -1, -1),
    Among::new("malkaj", -1, -1),
    Among::new("amen", -1, -1),
    Among::new("tamen", 17, -1),
    Among::new("oho", -1, -1),
    Among::new("maltro", -1, -1),
    Among::new("minus", -1, -1),
    Among::new("uhu", -1, -1),
    Among::new("muu", -1, -1),
];

const A_6: &[Among] = &[
    Among::new("tri", -1, -1),
    Among::new("du", -1, -1),
    Among::new("unu", -1, -1),
];

const A_7: &[Among] = &[Among::new("dek", -1, -1), Among::new("cent", -1, -1)];

const A_8: &[Among] = &[
    Among::new("k", -1, -1),
    Among::new("kelk", 0, -1),
    Among::new("nen", -1, -1),
    Among::new("t", -1, -1),
    Among::new("mult", 3, -1),
    Among::new("samt", 3, -1),
    Among::new("ĉ", -1, -1),
];

const A_9: &[Among] = &[
    Among::new("a", -1, -1),
    Among::new("e", -1, -1),
    Among::new("i", -1, -1),
    Among::new("j", -1, 1),
    Among::new("aj", 3, -1),
    Among::new("oj", 3, -1),
    Among::new("n", -1, 1),
    Among::new("an", 6, -1),
    Among::new("en", 6, -1),
    Among::new("jn", 6, 1),
    Among::new("ajn", 9, -1),
    Among::new("ojn", 9, -1),
    Among::new("on", 6, -1),
    Among::new("o", -1, -1),
    Among::new("as", -1, -1),
    Among::new("is", -1, -1),
    Among::new("os", -1, -1),
    Among::new("us", -1, -1),
    Among::new("u", -1, -1),
];

const G_VOWEL: &[u8] = &[17, 65, 16];

const G_AOU: &[u8] = &[1, 64, 16];

const G_DIGIT: &[u8] = &[255, 3];

/// The Snowball Esperanto stemmer, Lucene's
/// `org.tartarus.snowball.ext.EsperantoStemmer`.
#[derive(Clone, Debug)]
pub struct EsperantoStemmer {
    program: Program,
}

impl EsperantoStemmer {
    /// Creates the stemmer, as `new EsperantoStemmer()`.
    pub fn new() -> Self {
        EsperantoStemmer {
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
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        if !self.r_canonical_form() {
            return false;
        }
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        self.r_initial_apostrophe();
        self.program.set_cursor(v_2);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        {
            #[allow(unused_mut)]
            let mut v_3: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if !self.r_pronoun() {
                    break 'lab0;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_3);
        }
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_final_apostrophe();
        self.program.set_cursor(self.program.limit() - v_4);
        {
            #[allow(unused_mut)]
            let mut v_5: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !self.r_correlative() {
                    break 'lab1;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_5);
        }
        {
            #[allow(unused_mut)]
            let mut v_6: isize = self.program.limit() - self.program.cursor();
            'lab2: {
                if !self.r_uninflected() {
                    break 'lab2;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_6);
        }
        {
            #[allow(unused_mut)]
            let mut v_7: isize = self.program.limit() - self.program.cursor();
            'lab3: {
                if !self.r_merged_numeral() {
                    break 'lab3;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_7);
        }
        {
            #[allow(unused_mut)]
            let mut v_8: isize = self.program.limit() - self.program.cursor();
            'lab4: {
                if !self.r_ujn_suffix() {
                    break 'lab4;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_8);
        }
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.limit() - self.program.cursor();
        if !self.r_long_word() {
            return false;
        }
        self.program.set_cursor(self.program.limit() - v_9);
        if !self.r_standard_suffix() {
            return false;
        }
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

    /// Lucene's `r_canonical_form`.
    fn r_canonical_form(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut b_foreign: bool = false;
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        b_foreign = false;
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                self.program.set_bra();
                among_var = self.program.find_among(A_0);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("ĉ");
                    }
                    2 => {
                        self.program.slice_from("ĝ");
                    }
                    3 => {
                        self.program.slice_from("ĥ");
                    }
                    4 => {
                        self.program.slice_from("ĵ");
                    }
                    5 => {
                        self.program.slice_from("ŝ");
                    }
                    6 => {
                        self.program.slice_from("ŭ");
                    }
                    7 => {
                        self.program.slice_from("a");
                        b_foreign = true;
                    }
                    8 => {
                        self.program.slice_from("e");
                        b_foreign = true;
                    }
                    9 => {
                        self.program.slice_from("i");
                        b_foreign = true;
                    }
                    10 => {
                        self.program.slice_from("o");
                        b_foreign = true;
                    }
                    11 => {
                        self.program.slice_from("u");
                        b_foreign = true;
                    }
                    12 => {
                        b_foreign = true;
                    }
                    13 => {
                        b_foreign = false;
                    }
                    14 => {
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
        return !b_foreign;
    }

    /// Lucene's `r_correlative`.
    fn r_correlative(&mut self) -> bool {
        self.program.set_ket();
        self.program.set_bra();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !(self.program.eq_s_b("n")) {
                        self.program.set_cursor(self.program.limit() - v_3);
                        break 'lab2;
                    }
                }
                self.program.set_bra();
                if !(self.program.eq_s_b("e")) {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            #[allow(unused_mut)]
            let mut v_4: isize = self.program.limit() - self.program.cursor();
            'lab3: {
                if !(self.program.eq_s_b("n")) {
                    self.program.set_cursor(self.program.limit() - v_4);
                    break 'lab3;
                }
            }
            #[allow(unused_mut)]
            let mut v_5: isize = self.program.limit() - self.program.cursor();
            'lab4: {
                if !(self.program.eq_s_b("j")) {
                    self.program.set_cursor(self.program.limit() - v_5);
                    break 'lab4;
                }
            }
            self.program.set_bra();
            if !(self.program.in_grouping_b(G_AOU, 97, 117)) {
                return false;
            }
        }
        if !(self.program.eq_s_b("i")) {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.limit() - self.program.cursor();
        'lab5: {
            if self.program.find_among_b(A_8) == 0 {
                self.program.set_cursor(self.program.limit() - v_6);
                break 'lab5;
            }
        }
        'lab6: {
            #[allow(unused_mut)]
            let mut v_7: isize = self.program.limit() - self.program.cursor();
            'lab7: {
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab7;
                }
                break 'lab6;
            }
            self.program.set_cursor(self.program.limit() - v_7);
            if !(self.program.eq_s_b("-")) {
                return false;
            }
        }
        self.program.set_cursor(self.program.limit() - v_1);
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_final_apostrophe`.
    fn r_final_apostrophe(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("'")) {
            return false;
        }
        self.program.set_bra();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.eq_s_b("l")) {
                    break 'lab1;
                }
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab1;
                }
                self.program.slice_from("a");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab2: {
                if !(self.program.eq_s_b("un")) {
                    break 'lab2;
                }
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab2;
                }
                self.program.slice_from("u");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab3: {
                if self.program.find_among_b(A_3) == 0 {
                    break 'lab3;
                }
                'lab4: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab5: {
                        if self.program.cursor() > self.program.limit_backward() {
                            break 'lab5;
                        }
                        break 'lab4;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    if !(self.program.eq_s_b("-")) {
                        break 'lab3;
                    }
                }
                self.program.slice_from("aŭ");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.slice_from("o");
        }
        return true;
    }

    /// Lucene's `r_initial_apostrophe`.
    fn r_initial_apostrophe(&mut self) -> bool {
        self.program.set_bra();
        if !(self.program.eq_s("'")) {
            return false;
        }
        self.program.set_ket();
        if !(self.program.eq_s("st")) {
            return false;
        }
        if self.program.find_among(A_1) == 0 {
            return false;
        }
        if self.program.cursor() < self.program.limit() {
            return false;
        }
        self.program.slice_from("e");
        return true;
    }

    /// Lucene's `r_long_word`.
    fn r_long_word(&mut self) -> bool {
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                #[allow(unused_mut)]
                let mut v_2: isize = 2;
                '__loop1: while v_2 > 0 {
                    if !self.program.go_out_grouping_b(G_VOWEL, 97, 117) {
                        break 'lab1;
                    }
                    self.program.dec_cursor();
                    v_2 -= 1;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab2: {
                'golab3: loop {
                    'lab4: {
                        if !(self.program.eq_s_b("-")) {
                            break 'lab4;
                        }
                        break 'golab3;
                    }
                    if self.program.cursor() <= self.program.limit_backward() {
                        break 'lab2;
                    }
                    self.program.dec_cursor();
                }
                if self.program.cursor() <= self.program.limit_backward() {
                    break 'lab2;
                }
                self.program.dec_cursor();
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            if !self.program.go_out_grouping_b(G_DIGIT, 48, 57) {
                return false;
            }
            self.program.dec_cursor();
        }
        return true;
    }

    /// Lucene's `r_merged_numeral`.
    fn r_merged_numeral(&mut self) -> bool {
        if self.program.find_among_b(A_6) == 0 {
            return false;
        }
        return self.program.find_among_b(A_7) != 0;
    }

    /// Lucene's `r_pronoun`.
    fn r_pronoun(&mut self) -> bool {
        self.program.set_ket();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            if !(self.program.eq_s_b("n")) {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
        }
        self.program.set_bra();
        if self.program.find_among_b(A_2) == 0 {
            return false;
        }
        'lab1: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab2: {
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab2;
                }
                break 'lab1;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            if !(self.program.eq_s_b("-")) {
                return false;
            }
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_9);
        if among_var == 0 {
            return false;
        }
        match among_var {
            1 => {
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.eq_s_b("-")) {
                            break 'lab1;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    if !(self.program.in_grouping_b(G_DIGIT, 48, 57)) {
                        return false;
                    }
                }
                self.program.set_cursor(self.program.limit() - v_1);
            }
            _ => {}
        }
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        'lab2: {
            if !(self.program.eq_s_b("-")) {
                self.program.set_cursor(self.program.limit() - v_3);
                break 'lab2;
            }
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_ujn_suffix`.
    fn r_ujn_suffix(&mut self) -> bool {
        self.program.set_ket();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            if !(self.program.eq_s_b("n")) {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab1: {
            if !(self.program.eq_s_b("j")) {
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab1;
            }
        }
        self.program.set_bra();
        if self.program.find_among_b(A_4) == 0 {
            return false;
        }
        'lab2: {
            #[allow(unused_mut)]
            let mut v_3: isize = self.program.limit() - self.program.cursor();
            'lab3: {
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab3;
                }
                break 'lab2;
            }
            self.program.set_cursor(self.program.limit() - v_3);
            if !(self.program.eq_s_b("-")) {
                return false;
            }
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_uninflected`.
    fn r_uninflected(&mut self) -> bool {
        if self.program.find_among_b(A_5) == 0 {
            return false;
        }
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            if !(self.program.eq_s_b("-")) {
                return false;
            }
        }
        return true;
    }
}

impl Default for EsperantoStemmer {
    fn default() -> Self {
        EsperantoStemmer::new()
    }
}
