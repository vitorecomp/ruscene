//! The Snowball French stemmer, Lucene's
//! `org.tartarus.snowball.ext.FrenchStemmer`.
//!
//! Generated from Lucene's `FrenchStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::french`. The `Among`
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
    Among::new("col", -1, -1),
    Among::new("ni", -1, 1),
    Among::new("par", -1, -1),
    Among::new("tap", -1, -1),
];

const A_1: &[Among] = &[
    Among::new("", -1, 7),
    Among::new("H", 0, 6),
    Among::new("He", 1, 4),
    Among::new("Hi", 1, 5),
    Among::new("I", 0, 1),
    Among::new("U", 0, 2),
    Among::new("Y", 0, 3),
];

const A_2: &[Among] = &[
    Among::new("iqU", -1, 3),
    Among::new("abl", -1, 3),
    Among::new("Ièr", -1, 4),
    Among::new("ièr", -1, 4),
    Among::new("eus", -1, 2),
    Among::new("iv", -1, 1),
];

const A_3: &[Among] = &[
    Among::new("ic", -1, 2),
    Among::new("abil", -1, 1),
    Among::new("iv", -1, 3),
];

const A_4: &[Among] = &[
    Among::new("iqUe", -1, 1),
    Among::new("atrice", -1, 2),
    Among::new("ance", -1, 1),
    Among::new("ence", -1, 5),
    Among::new("logie", -1, 3),
    Among::new("able", -1, 1),
    Among::new("isme", -1, 1),
    Among::new("euse", -1, 12),
    Among::new("iste", -1, 1),
    Among::new("ive", -1, 8),
    Among::new("if", -1, 8),
    Among::new("usion", -1, 4),
    Among::new("ation", -1, 2),
    Among::new("ution", -1, 4),
    Among::new("ateur", -1, 2),
    Among::new("iqUes", -1, 1),
    Among::new("atrices", -1, 2),
    Among::new("ances", -1, 1),
    Among::new("ences", -1, 5),
    Among::new("logies", -1, 3),
    Among::new("ables", -1, 1),
    Among::new("ismes", -1, 1),
    Among::new("euses", -1, 12),
    Among::new("istes", -1, 1),
    Among::new("ives", -1, 8),
    Among::new("ifs", -1, 8),
    Among::new("usions", -1, 4),
    Among::new("ations", -1, 2),
    Among::new("utions", -1, 4),
    Among::new("ateurs", -1, 2),
    Among::new("ments", -1, 16),
    Among::new("ements", 30, 6),
    Among::new("issements", 31, 13),
    Among::new("ités", -1, 7),
    Among::new("ment", -1, 16),
    Among::new("ement", 34, 6),
    Among::new("issement", 35, 13),
    Among::new("amment", 34, 14),
    Among::new("emment", 34, 15),
    Among::new("aux", -1, 10),
    Among::new("eaux", 39, 9),
    Among::new("eux", -1, 1),
    Among::new("oux", -1, 11),
    Among::new("ité", -1, 7),
];

const A_5: &[Among] = &[
    Among::new("ira", -1, 1),
    Among::new("ie", -1, 1),
    Among::new("isse", -1, 1),
    Among::new("issante", -1, 1),
    Among::new("i", -1, 1),
    Among::new("irai", 4, 1),
    Among::new("ir", -1, 1),
    Among::new("iras", -1, 1),
    Among::new("ies", -1, 1),
    Among::new("îmes", -1, 1),
    Among::new("isses", -1, 1),
    Among::new("issantes", -1, 1),
    Among::new("îtes", -1, 1),
    Among::new("is", -1, 1),
    Among::new("irais", 13, 1),
    Among::new("issais", 13, 1),
    Among::new("irions", -1, 1),
    Among::new("issions", -1, 1),
    Among::new("irons", -1, 1),
    Among::new("issons", -1, 1),
    Among::new("issants", -1, 1),
    Among::new("it", -1, 1),
    Among::new("irait", 21, 1),
    Among::new("issait", 21, 1),
    Among::new("issant", -1, 1),
    Among::new("iraIent", -1, 1),
    Among::new("issaIent", -1, 1),
    Among::new("irent", -1, 1),
    Among::new("issent", -1, 1),
    Among::new("iront", -1, 1),
    Among::new("ît", -1, 1),
    Among::new("iriez", -1, 1),
    Among::new("issiez", -1, 1),
    Among::new("irez", -1, 1),
    Among::new("issez", -1, 1),
];

const A_6: &[Among] = &[
    Among::new("al", -1, 1),
    Among::new("épl", -1, -1),
    Among::new("auv", -1, -1),
];

const A_7: &[Among] = &[
    Among::new("a", -1, 3),
    Among::new("era", 0, 2),
    Among::new("aise", -1, 4),
    Among::new("asse", -1, 3),
    Among::new("ante", -1, 3),
    Among::new("ée", -1, 2),
    Among::new("ai", -1, 3),
    Among::new("erai", 6, 2),
    Among::new("er", -1, 2),
    Among::new("as", -1, 3),
    Among::new("eras", 9, 2),
    Among::new("âmes", -1, 3),
    Among::new("aises", -1, 4),
    Among::new("asses", -1, 3),
    Among::new("antes", -1, 3),
    Among::new("âtes", -1, 3),
    Among::new("ées", -1, 2),
    Among::new("ais", -1, 4),
    Among::new("eais", 17, 2),
    Among::new("erais", 17, 2),
    Among::new("ions", -1, 1),
    Among::new("erions", 20, 2),
    Among::new("assions", 20, 3),
    Among::new("erons", -1, 2),
    Among::new("ants", -1, 3),
    Among::new("és", -1, 2),
    Among::new("ait", -1, 3),
    Among::new("erait", 26, 2),
    Among::new("ant", -1, 3),
    Among::new("aIent", -1, 3),
    Among::new("eraIent", 29, 2),
    Among::new("èrent", -1, 2),
    Among::new("assent", -1, 3),
    Among::new("eront", -1, 2),
    Among::new("ât", -1, 3),
    Among::new("ez", -1, 2),
    Among::new("iez", 35, 2),
    Among::new("eriez", 36, 2),
    Among::new("assiez", 36, 3),
    Among::new("erez", 35, 2),
    Among::new("é", -1, 2),
];

const A_8: &[Among] = &[
    Among::new("e", -1, 3),
    Among::new("Ière", 0, 2),
    Among::new("ière", 0, 2),
    Among::new("ion", -1, 1),
    Among::new("Ier", -1, 2),
    Among::new("ier", -1, 2),
];

const A_9: &[Among] = &[
    Among::new("ell", -1, -1),
    Among::new("eill", -1, -1),
    Among::new("enn", -1, -1),
    Among::new("onn", -1, -1),
    Among::new("ett", -1, -1),
];

const G_V: &[u8] = &[
    17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 130, 103, 8, 5,
];

const G_OUX_ENDING: &[u8] = &[65, 85];

const G_ELISION_CHAR: &[u8] = &[131, 14, 3];

const G_KEEP_WITH_S: &[u8] = &[1, 65, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128];

/// The Snowball French stemmer, Lucene's
/// `org.tartarus.snowball.ext.FrenchStemmer`.
#[derive(Clone, Debug)]
pub struct FrenchStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    i_pv: isize,
}

impl FrenchStemmer {
    /// Creates the stemmer, as `new FrenchStemmer()`.
    pub fn new() -> Self {
        FrenchStemmer {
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
        self.r_elisions();
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        self.r_prelude();
        self.program.set_cursor(v_2);
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_4: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    #[allow(unused_mut)]
                    let mut v_5: isize = self.program.limit() - self.program.cursor();
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_6: isize = self.program.limit() - self.program.cursor();
                        'lab4: {
                            if !self.r_standard_suffix() {
                                break 'lab4;
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_6);
                        'lab5: {
                            if !self.r_i_verb_suffix() {
                                break 'lab5;
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_6);
                        if !self.r_verb_suffix() {
                            break 'lab2;
                        }
                    }
                    self.program.set_cursor(self.program.limit() - v_5);
                    #[allow(unused_mut)]
                    let mut v_7: isize = self.program.limit() - self.program.cursor();
                    'lab6: {
                        self.program.set_ket();
                        'lab7: {
                            #[allow(unused_mut)]
                            let mut v_8: isize = self.program.limit() - self.program.cursor();
                            'lab8: {
                                if !(self.program.eq_s_b("Y")) {
                                    break 'lab8;
                                }
                                self.program.set_bra();
                                self.program.slice_from("i");
                                break 'lab7;
                            }
                            self.program.set_cursor(self.program.limit() - v_8);
                            if !(self.program.eq_s_b("ç")) {
                                self.program.set_cursor(self.program.limit() - v_7);
                                break 'lab6;
                            }
                            self.program.set_bra();
                            self.program.slice_from("c");
                        }
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_4);
                if !self.r_residual_suffix() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.limit() - self.program.cursor();
        self.r_un_double();
        self.program.set_cursor(self.program.limit() - v_9);
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.limit() - self.program.cursor();
        self.r_un_accent();
        self.program.set_cursor(self.program.limit() - v_10);
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_11: isize = self.program.cursor();
        self.r_postlude();
        self.program.set_cursor(v_11);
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

    /// Lucene's `r_elisions`.
    fn r_elisions(&mut self) -> bool {
        self.program.set_bra();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab1: {
                if !(self.program.in_grouping(G_ELISION_CHAR, 99, 116)) {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.program.set_cursor(v_1);
            if !(self.program.eq_s("qu")) {
                return false;
            }
        }
        if !(self.program.eq_s("'")) {
            return false;
        }
        self.program.set_ket();
        'lab2: {
            if self.program.cursor() < self.program.limit() {
                break 'lab2;
            }
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_i_verb_suffix`.
    fn r_i_verb_suffix(&mut self) -> bool {
        if self.program.cursor() < self.i_pv {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_pv);
        self.program.set_ket();
        if self.program.find_among_b(A_5) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if !(self.program.eq_s_b("H")) {
                    break 'lab0;
                }
                self.program.set_limit_backward(v_1);
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_2);
        }
        if !(self.program.out_grouping_b(G_V, 97, 251)) {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.slice_del();
        self.program.set_limit_backward(v_1);
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.i_pv = self.program.limit();
        self.i_p1 = self.program.limit();
        self.i_p2 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab2: {
                    if !(self.program.in_grouping(G_V, 97, 251)) {
                        break 'lab2;
                    }
                    if !(self.program.in_grouping(G_V, 97, 251)) {
                        break 'lab2;
                    }
                    if self.program.cursor() >= self.program.limit() {
                        break 'lab2;
                    }
                    self.program.inc_cursor();
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                'lab3: {
                    among_var = self.program.find_among(A_0);
                    if among_var == 0 {
                        break 'lab3;
                    }
                    match among_var {
                        1 => {
                            if !(self.program.in_grouping(G_V, 97, 251)) {
                                break 'lab3;
                            }
                        }
                        _ => {}
                    }
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                if self.program.cursor() >= self.program.limit() {
                    break 'lab0;
                }
                self.program.inc_cursor();
                if !self.program.go_out_grouping(G_V, 97, 251) {
                    break 'lab0;
                }
                self.program.inc_cursor();
            }
            self.i_pv = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.cursor();
        'lab4: {
            if !self.program.go_out_grouping(G_V, 97, 251) {
                break 'lab4;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 251) {
                break 'lab4;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 251) {
                break 'lab4;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 251) {
                break 'lab4;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_3);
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
                        self.program.slice_from("i");
                    }
                    2 => {
                        self.program.slice_from("u");
                    }
                    3 => {
                        self.program.slice_from("y");
                    }
                    4 => {
                        self.program.slice_from("ë");
                    }
                    5 => {
                        self.program.slice_from("ï");
                    }
                    6 => {
                        self.program.slice_del();
                    }
                    7 => {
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
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                'golab1: loop {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.cursor();
                    'lab2: {
                        'lab3: {
                            #[allow(unused_mut)]
                            let mut v_3: isize = self.program.cursor();
                            'lab4: {
                                if !(self.program.in_grouping(G_V, 97, 251)) {
                                    break 'lab4;
                                }
                                self.program.set_bra();
                                'lab5: {
                                    #[allow(unused_mut)]
                                    let mut v_4: isize = self.program.cursor();
                                    'lab6: {
                                        if !(self.program.eq_s("u")) {
                                            break 'lab6;
                                        }
                                        self.program.set_ket();
                                        if !(self.program.in_grouping(G_V, 97, 251)) {
                                            break 'lab6;
                                        }
                                        self.program.slice_from("U");
                                        break 'lab5;
                                    }
                                    self.program.set_cursor(v_4);
                                    'lab7: {
                                        if !(self.program.eq_s("i")) {
                                            break 'lab7;
                                        }
                                        self.program.set_ket();
                                        if !(self.program.in_grouping(G_V, 97, 251)) {
                                            break 'lab7;
                                        }
                                        self.program.slice_from("I");
                                        break 'lab5;
                                    }
                                    self.program.set_cursor(v_4);
                                    if !(self.program.eq_s("y")) {
                                        break 'lab4;
                                    }
                                    self.program.set_ket();
                                    self.program.slice_from("Y");
                                }
                                break 'lab3;
                            }
                            self.program.set_cursor(v_3);
                            'lab8: {
                                self.program.set_bra();
                                if !(self.program.eq_s("ë")) {
                                    break 'lab8;
                                }
                                self.program.set_ket();
                                self.program.slice_from("He");
                                break 'lab3;
                            }
                            self.program.set_cursor(v_3);
                            'lab9: {
                                self.program.set_bra();
                                if !(self.program.eq_s("ï")) {
                                    break 'lab9;
                                }
                                self.program.set_ket();
                                self.program.slice_from("Hi");
                                break 'lab3;
                            }
                            self.program.set_cursor(v_3);
                            'lab10: {
                                self.program.set_bra();
                                if !(self.program.eq_s("y")) {
                                    break 'lab10;
                                }
                                self.program.set_ket();
                                if !(self.program.in_grouping(G_V, 97, 251)) {
                                    break 'lab10;
                                }
                                self.program.slice_from("Y");
                                break 'lab3;
                            }
                            self.program.set_cursor(v_3);
                            if !(self.program.eq_s("q")) {
                                break 'lab2;
                            }
                            self.program.set_bra();
                            if !(self.program.eq_s("u")) {
                                break 'lab2;
                            }
                            self.program.set_ket();
                            self.program.slice_from("U");
                        }
                        self.program.set_cursor(v_2);
                        break 'golab1;
                    }
                    self.program.set_cursor(v_2);
                    if self.program.cursor() >= self.program.limit() {
                        break 'lab0;
                    }
                    self.program.inc_cursor();
                }
                continue '__loop1;
            }
            self.program.set_cursor(v_1);
            break;
        }
        return true;
    }

    /// Lucene's `r_residual_suffix`.
    fn r_residual_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if !(self.program.eq_s_b("s")) {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
            self.program.set_bra();
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !(self.program.eq_s_b("Hi")) {
                        break 'lab2;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                if !(self.program.out_grouping_b(G_KEEP_WITH_S, 97, 232)) {
                    self.program.set_cursor(self.program.limit() - v_1);
                    break 'lab0;
                }
            }
            self.program.set_cursor(self.program.limit() - v_2);
            self.program.slice_del();
        }
        if self.program.cursor() < self.i_pv {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_pv);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_8);
        if among_var == 0 {
            self.program.set_limit_backward(v_4);
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_r2() {
                    self.program.set_limit_backward(v_4);
                    return false;
                }
                'lab3: {
                    #[allow(unused_mut)]
                    let mut v_5: isize = self.program.limit() - self.program.cursor();
                    'lab4: {
                        if !(self.program.eq_s_b("s")) {
                            break 'lab4;
                        }
                        break 'lab3;
                    }
                    self.program.set_cursor(self.program.limit() - v_5);
                    if !(self.program.eq_s_b("t")) {
                        self.program.set_limit_backward(v_4);
                        return false;
                    }
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("i");
            }
            3 => {
                self.program.slice_del();
            }
            _ => {}
        }
        self.program.set_limit_backward(v_4);
        return true;
    }

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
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
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    self.program.set_ket();
                    if !(self.program.eq_s_b("ic")) {
                        self.program.set_cursor(self.program.limit() - v_1);
                        break 'lab0;
                    }
                    self.program.set_bra();
                    'lab1: {
                        #[allow(unused_mut)]
                        let mut v_2: isize = self.program.limit() - self.program.cursor();
                        'lab2: {
                            if !self.r_r2() {
                                break 'lab2;
                            }
                            self.program.slice_del();
                            break 'lab1;
                        }
                        self.program.set_cursor(self.program.limit() - v_2);
                        self.program.slice_from("iqU");
                    }
                }
            }
            3 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_from("log");
            }
            4 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_from("u");
            }
            5 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_from("ent");
            }
            6 => {
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab3: {
                    self.program.set_ket();
                    among_var = self.program.find_among_b(A_2);
                    if among_var == 0 {
                        self.program.set_cursor(self.program.limit() - v_3);
                        break 'lab3;
                    }
                    self.program.set_bra();
                    match among_var {
                        1 => {
                            if !self.r_r2() {
                                self.program.set_cursor(self.program.limit() - v_3);
                                break 'lab3;
                            }
                            self.program.slice_del();
                            self.program.set_ket();
                            if !(self.program.eq_s_b("at")) {
                                self.program.set_cursor(self.program.limit() - v_3);
                                break 'lab3;
                            }
                            self.program.set_bra();
                            if !self.r_r2() {
                                self.program.set_cursor(self.program.limit() - v_3);
                                break 'lab3;
                            }
                            self.program.slice_del();
                        }
                        2 => 'lab4: {
                            #[allow(unused_mut)]
                            let mut v_4: isize = self.program.limit() - self.program.cursor();
                            'lab5: {
                                if !self.r_r2() {
                                    break 'lab5;
                                }
                                self.program.slice_del();
                                break 'lab4;
                            }
                            self.program.set_cursor(self.program.limit() - v_4);
                            if !self.r_r1() {
                                self.program.set_cursor(self.program.limit() - v_3);
                                break 'lab3;
                            }
                            self.program.slice_from("eux");
                        }
                        3 => {
                            if !self.r_r2() {
                                self.program.set_cursor(self.program.limit() - v_3);
                                break 'lab3;
                            }
                            self.program.slice_del();
                        }
                        4 => {
                            if !self.r_rv() {
                                self.program.set_cursor(self.program.limit() - v_3);
                                break 'lab3;
                            }
                            self.program.slice_from("i");
                        }
                        _ => {}
                    }
                }
            }
            7 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.limit() - self.program.cursor();
                'lab6: {
                    self.program.set_ket();
                    among_var = self.program.find_among_b(A_3);
                    if among_var == 0 {
                        self.program.set_cursor(self.program.limit() - v_5);
                        break 'lab6;
                    }
                    self.program.set_bra();
                    match among_var {
                        1 => 'lab7: {
                            #[allow(unused_mut)]
                            let mut v_6: isize = self.program.limit() - self.program.cursor();
                            'lab8: {
                                if !self.r_r2() {
                                    break 'lab8;
                                }
                                self.program.slice_del();
                                break 'lab7;
                            }
                            self.program.set_cursor(self.program.limit() - v_6);
                            self.program.slice_from("abl");
                        }
                        2 => 'lab9: {
                            #[allow(unused_mut)]
                            let mut v_7: isize = self.program.limit() - self.program.cursor();
                            'lab10: {
                                if !self.r_r2() {
                                    break 'lab10;
                                }
                                self.program.slice_del();
                                break 'lab9;
                            }
                            self.program.set_cursor(self.program.limit() - v_7);
                            self.program.slice_from("iqU");
                        }
                        3 => {
                            if !self.r_r2() {
                                self.program.set_cursor(self.program.limit() - v_5);
                                break 'lab6;
                            }
                            self.program.slice_del();
                        }
                        _ => {}
                    }
                }
            }
            8 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_8: isize = self.program.limit() - self.program.cursor();
                'lab11: {
                    self.program.set_ket();
                    if !(self.program.eq_s_b("at")) {
                        self.program.set_cursor(self.program.limit() - v_8);
                        break 'lab11;
                    }
                    self.program.set_bra();
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_8);
                        break 'lab11;
                    }
                    self.program.slice_del();
                    self.program.set_ket();
                    if !(self.program.eq_s_b("ic")) {
                        self.program.set_cursor(self.program.limit() - v_8);
                        break 'lab11;
                    }
                    self.program.set_bra();
                    'lab12: {
                        #[allow(unused_mut)]
                        let mut v_9: isize = self.program.limit() - self.program.cursor();
                        'lab13: {
                            if !self.r_r2() {
                                break 'lab13;
                            }
                            self.program.slice_del();
                            break 'lab12;
                        }
                        self.program.set_cursor(self.program.limit() - v_9);
                        self.program.slice_from("iqU");
                    }
                }
            }
            9 => {
                self.program.slice_from("eau");
            }
            10 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("al");
            }
            11 => {
                if !(self.program.in_grouping_b(G_OUX_ENDING, 98, 112)) {
                    return false;
                }
                self.program.slice_from("ou");
            }
            12 => 'lab14: {
                #[allow(unused_mut)]
                let mut v_10: isize = self.program.limit() - self.program.cursor();
                'lab15: {
                    if !self.r_r2() {
                        break 'lab15;
                    }
                    self.program.slice_del();
                    break 'lab14;
                }
                self.program.set_cursor(self.program.limit() - v_10);
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("eux");
            }
            13 => {
                if !self.r_r1() {
                    return false;
                }
                if !(self.program.out_grouping_b(G_V, 97, 251)) {
                    return false;
                }
                self.program.slice_del();
            }
            14 => {
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_from("ant");
                return false;
            }
            15 => {
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_from("ent");
                return false;
            }
            16 => {
                #[allow(unused_mut)]
                let mut v_11: isize = self.program.limit() - self.program.cursor();
                if !(self.program.in_grouping_b(G_V, 97, 251)) {
                    return false;
                }
                if !self.r_rv() {
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_11);
                self.program.slice_del();
                return false;
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_un_accent`.
    fn r_un_accent(&mut self) -> bool {
        {
            #[allow(unused_mut)]
            let mut v_1: isize = 1;
            '__loop1: loop {
                'lab0: {
                    if !(self.program.out_grouping_b(G_V, 97, 251)) {
                        break 'lab0;
                    }
                    v_1 -= 1;
                    continue '__loop1;
                }
                break;
            }
            if v_1 > 0 {
                return false;
            }
        }
        self.program.set_ket();
        'lab1: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab2: {
                if !(self.program.eq_s_b("é")) {
                    break 'lab2;
                }
                break 'lab1;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            if !(self.program.eq_s_b("è")) {
                return false;
            }
        }
        self.program.set_bra();
        self.program.slice_from("e");
        return true;
    }

    /// Lucene's `r_un_double`.
    fn r_un_double(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        if self.program.find_among_b(A_9) == 0 {
            return false;
        }
        self.program.set_cursor(self.program.limit() - v_1);
        self.program.set_ket();
        if self.program.cursor() <= self.program.limit_backward() {
            return false;
        }
        self.program.dec_cursor();
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_verb_suffix`.
    fn r_verb_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_pv {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_pv);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_7);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_del();
            }
            3 => {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    if !(self.program.eq_s_b("e")) {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab0;
                    }
                    if !self.r_rv() {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab0;
                    }
                    self.program.set_bra();
                }
                self.program.slice_del();
            }
            4 => {
                {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        among_var = self.program.find_among_b(A_6);
                        if among_var == 0 {
                            break 'lab1;
                        }
                        match among_var {
                            1 => {
                                if self.program.cursor() <= self.program.limit_backward() {
                                    break 'lab1;
                                }
                                self.program.dec_cursor();
                                if self.program.cursor() > self.program.limit_backward() {
                                    break 'lab1;
                                }
                            }
                            _ => {}
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }
}

impl Default for FrenchStemmer {
    fn default() -> Self {
        FrenchStemmer::new()
    }
}
