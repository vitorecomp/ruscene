//! The Snowball Romanian stemmer, Lucene's
//! `org.tartarus.snowball.ext.RomanianStemmer`.
//!
//! Generated from Lucene's `RomanianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::romanian`. The `Among`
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

const A_0: &[Among] = &[Among::new("ş", -1, 1), Among::new("ţ", -1, 2)];

const A_1: &[Among] = &[
    Among::new("", -1, 3),
    Among::new("I", 0, 1),
    Among::new("U", 0, 2),
];

const A_2: &[Among] = &[
    Among::new("ea", -1, 3),
    Among::new("ația", -1, 7),
    Among::new("aua", -1, 2),
    Among::new("iua", -1, 4),
    Among::new("ație", -1, 7),
    Among::new("ele", -1, 3),
    Among::new("ile", -1, 5),
    Among::new("iile", 6, 4),
    Among::new("iei", -1, 4),
    Among::new("atei", -1, 6),
    Among::new("ii", -1, 4),
    Among::new("ului", -1, 1),
    Among::new("ul", -1, 1),
    Among::new("elor", -1, 3),
    Among::new("ilor", -1, 4),
    Among::new("iilor", 14, 4),
];

const A_3: &[Among] = &[
    Among::new("icala", -1, 4),
    Among::new("iciva", -1, 4),
    Among::new("ativa", -1, 5),
    Among::new("itiva", -1, 6),
    Among::new("icale", -1, 4),
    Among::new("ațiune", -1, 5),
    Among::new("ițiune", -1, 6),
    Among::new("atoare", -1, 5),
    Among::new("itoare", -1, 6),
    Among::new("ătoare", -1, 5),
    Among::new("icitate", -1, 4),
    Among::new("abilitate", -1, 1),
    Among::new("ibilitate", -1, 2),
    Among::new("ivitate", -1, 3),
    Among::new("icive", -1, 4),
    Among::new("ative", -1, 5),
    Among::new("itive", -1, 6),
    Among::new("icali", -1, 4),
    Among::new("atori", -1, 5),
    Among::new("icatori", 18, 4),
    Among::new("itori", -1, 6),
    Among::new("ători", -1, 5),
    Among::new("icitati", -1, 4),
    Among::new("abilitati", -1, 1),
    Among::new("ivitati", -1, 3),
    Among::new("icivi", -1, 4),
    Among::new("ativi", -1, 5),
    Among::new("itivi", -1, 6),
    Among::new("icităi", -1, 4),
    Among::new("abilităi", -1, 1),
    Among::new("ivităi", -1, 3),
    Among::new("icități", -1, 4),
    Among::new("abilități", -1, 1),
    Among::new("ivități", -1, 3),
    Among::new("ical", -1, 4),
    Among::new("ator", -1, 5),
    Among::new("icator", 35, 4),
    Among::new("itor", -1, 6),
    Among::new("ător", -1, 5),
    Among::new("iciv", -1, 4),
    Among::new("ativ", -1, 5),
    Among::new("itiv", -1, 6),
    Among::new("icală", -1, 4),
    Among::new("icivă", -1, 4),
    Among::new("ativă", -1, 5),
    Among::new("itivă", -1, 6),
];

const A_4: &[Among] = &[
    Among::new("ica", -1, 1),
    Among::new("abila", -1, 1),
    Among::new("ibila", -1, 1),
    Among::new("oasa", -1, 1),
    Among::new("ata", -1, 1),
    Among::new("ita", -1, 1),
    Among::new("anta", -1, 1),
    Among::new("ista", -1, 3),
    Among::new("uta", -1, 1),
    Among::new("iva", -1, 1),
    Among::new("ic", -1, 1),
    Among::new("ice", -1, 1),
    Among::new("abile", -1, 1),
    Among::new("ibile", -1, 1),
    Among::new("isme", -1, 3),
    Among::new("iune", -1, 2),
    Among::new("oase", -1, 1),
    Among::new("ate", -1, 1),
    Among::new("itate", 17, 1),
    Among::new("ite", -1, 1),
    Among::new("ante", -1, 1),
    Among::new("iste", -1, 3),
    Among::new("ute", -1, 1),
    Among::new("ive", -1, 1),
    Among::new("ici", -1, 1),
    Among::new("abili", -1, 1),
    Among::new("ibili", -1, 1),
    Among::new("iuni", -1, 2),
    Among::new("atori", -1, 1),
    Among::new("osi", -1, 1),
    Among::new("ati", -1, 1),
    Among::new("itati", 30, 1),
    Among::new("iti", -1, 1),
    Among::new("anti", -1, 1),
    Among::new("isti", -1, 3),
    Among::new("uti", -1, 1),
    Among::new("iști", -1, 3),
    Among::new("ivi", -1, 1),
    Among::new("ităi", -1, 1),
    Among::new("oși", -1, 1),
    Among::new("ități", -1, 1),
    Among::new("abil", -1, 1),
    Among::new("ibil", -1, 1),
    Among::new("ism", -1, 3),
    Among::new("ator", -1, 1),
    Among::new("os", -1, 1),
    Among::new("at", -1, 1),
    Among::new("it", -1, 1),
    Among::new("ant", -1, 1),
    Among::new("ist", -1, 3),
    Among::new("ut", -1, 1),
    Among::new("iv", -1, 1),
    Among::new("ică", -1, 1),
    Among::new("abilă", -1, 1),
    Among::new("ibilă", -1, 1),
    Among::new("oasă", -1, 1),
    Among::new("ată", -1, 1),
    Among::new("ită", -1, 1),
    Among::new("antă", -1, 1),
    Among::new("istă", -1, 3),
    Among::new("ută", -1, 1),
    Among::new("ivă", -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ea", -1, 1),
    Among::new("ia", -1, 1),
    Among::new("esc", -1, 1),
    Among::new("ăsc", -1, 1),
    Among::new("ind", -1, 1),
    Among::new("ând", -1, 1),
    Among::new("are", -1, 1),
    Among::new("ere", -1, 1),
    Among::new("ire", -1, 1),
    Among::new("âre", -1, 1),
    Among::new("se", -1, 2),
    Among::new("ase", 10, 1),
    Among::new("sese", 10, 2),
    Among::new("ise", 10, 1),
    Among::new("use", 10, 1),
    Among::new("âse", 10, 1),
    Among::new("ește", -1, 1),
    Among::new("ăște", -1, 1),
    Among::new("eze", -1, 1),
    Among::new("ai", -1, 1),
    Among::new("eai", 19, 1),
    Among::new("iai", 19, 1),
    Among::new("sei", -1, 2),
    Among::new("ești", -1, 1),
    Among::new("ăști", -1, 1),
    Among::new("ui", -1, 1),
    Among::new("ezi", -1, 1),
    Among::new("âi", -1, 1),
    Among::new("ași", -1, 1),
    Among::new("seși", -1, 2),
    Among::new("aseși", 29, 1),
    Among::new("seseși", 29, 2),
    Among::new("iseși", 29, 1),
    Among::new("useși", 29, 1),
    Among::new("âseși", 29, 1),
    Among::new("iși", -1, 1),
    Among::new("uși", -1, 1),
    Among::new("âși", -1, 1),
    Among::new("ați", -1, 2),
    Among::new("eați", 38, 1),
    Among::new("iați", 38, 1),
    Among::new("eți", -1, 2),
    Among::new("iți", -1, 2),
    Among::new("âți", -1, 2),
    Among::new("arăți", -1, 1),
    Among::new("serăți", -1, 2),
    Among::new("aserăți", 45, 1),
    Among::new("seserăți", 45, 2),
    Among::new("iserăți", 45, 1),
    Among::new("userăți", 45, 1),
    Among::new("âserăți", 45, 1),
    Among::new("irăți", -1, 1),
    Among::new("urăți", -1, 1),
    Among::new("ârăți", -1, 1),
    Among::new("am", -1, 1),
    Among::new("eam", 54, 1),
    Among::new("iam", 54, 1),
    Among::new("em", -1, 2),
    Among::new("asem", 57, 1),
    Among::new("sesem", 57, 2),
    Among::new("isem", 57, 1),
    Among::new("usem", 57, 1),
    Among::new("âsem", 57, 1),
    Among::new("im", -1, 2),
    Among::new("âm", -1, 2),
    Among::new("ăm", -1, 2),
    Among::new("arăm", 65, 1),
    Among::new("serăm", 65, 2),
    Among::new("aserăm", 67, 1),
    Among::new("seserăm", 67, 2),
    Among::new("iserăm", 67, 1),
    Among::new("userăm", 67, 1),
    Among::new("âserăm", 67, 1),
    Among::new("irăm", 65, 1),
    Among::new("urăm", 65, 1),
    Among::new("ârăm", 65, 1),
    Among::new("au", -1, 1),
    Among::new("eau", 76, 1),
    Among::new("iau", 76, 1),
    Among::new("indu", -1, 1),
    Among::new("ându", -1, 1),
    Among::new("ez", -1, 1),
    Among::new("ească", -1, 1),
    Among::new("ară", -1, 1),
    Among::new("seră", -1, 2),
    Among::new("aseră", 84, 1),
    Among::new("seseră", 84, 2),
    Among::new("iseră", 84, 1),
    Among::new("useră", 84, 1),
    Among::new("âseră", 84, 1),
    Among::new("iră", -1, 1),
    Among::new("ură", -1, 1),
    Among::new("âră", -1, 1),
    Among::new("ează", -1, 1),
];

const A_6: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("e", -1, 1),
    Among::new("ie", 1, 1),
    Among::new("i", -1, 1),
    Among::new("ă", -1, 1),
];

const G_V: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 32, 0, 0, 4,
];

/// The Snowball Romanian stemmer, Lucene's
/// `org.tartarus.snowball.ext.RomanianStemmer`.
#[derive(Clone, Debug)]
pub struct RomanianStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    i_pv: isize,
    b_standard_suffix_removed: bool,
}

impl RomanianStemmer {
    /// Creates the stemmer, as `new RomanianStemmer()`.
    pub fn new() -> Self {
        RomanianStemmer {
            program: Program::new(),
            i_p2: 0,
            i_p1: 0,
            i_pv: 0,
            b_standard_suffix_removed: false,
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
        self.r_norm();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_prelude();
        self.program.set_cursor(v_1);
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_step_0();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_standard_suffix();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !self.b_standard_suffix_removed {
                        break 'lab2;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                if !self.r_verb_suffix() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.limit() - self.program.cursor();
        self.r_vowel_suffix();
        self.program.set_cursor(self.program.limit() - v_6);
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.cursor();
        self.r_postlude();
        self.program.set_cursor(v_7);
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

    /// Lucene's `r_combo_suffix`.
    fn r_combo_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.program.set_ket();
        among_var = self.program.find_among_b(A_3);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("abil");
            }
            2 => {
                self.program.slice_from("ibil");
            }
            3 => {
                self.program.slice_from("iv");
            }
            4 => {
                self.program.slice_from("ic");
            }
            5 => {
                self.program.slice_from("at");
            }
            6 => {
                self.program.slice_from("it");
            }
            _ => {}
        }
        self.b_standard_suffix_removed = true;
        self.program.set_cursor(self.program.limit() - v_1);
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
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
                    if !(self.program.in_grouping(G_V, 97, 259)) {
                        break 'lab2;
                    }
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab4: {
                            if !(self.program.out_grouping(G_V, 97, 259)) {
                                break 'lab4;
                            }
                            if !self.program.go_out_grouping(G_V, 97, 259) {
                                break 'lab4;
                            }
                            self.program.inc_cursor();
                            break 'lab3;
                        }
                        self.program.set_cursor(v_3);
                        if !(self.program.in_grouping(G_V, 97, 259)) {
                            break 'lab2;
                        }
                        if !self.program.go_in_grouping(G_V, 97, 259) {
                            break 'lab2;
                        }
                        self.program.inc_cursor();
                    }
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                if !(self.program.out_grouping(G_V, 97, 259)) {
                    break 'lab0;
                }
                'lab5: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab6: {
                        if !(self.program.out_grouping(G_V, 97, 259)) {
                            break 'lab6;
                        }
                        if !self.program.go_out_grouping(G_V, 97, 259) {
                            break 'lab6;
                        }
                        self.program.inc_cursor();
                        break 'lab5;
                    }
                    self.program.set_cursor(v_4);
                    if !(self.program.in_grouping(G_V, 97, 259)) {
                        break 'lab0;
                    }
                    if self.program.cursor() >= self.program.limit() {
                        break 'lab0;
                    }
                    self.program.inc_cursor();
                }
            }
            self.i_pv = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.cursor();
        'lab7: {
            if !self.program.go_out_grouping(G_V, 97, 259) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 259) {
                break 'lab7;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 259) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 259) {
                break 'lab7;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_5);
        return true;
    }

    /// Lucene's `r_norm`.
    fn r_norm(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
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
                            among_var = self.program.find_among(A_0);
                            if among_var == 0 {
                                break 'lab3;
                            }
                            self.program.set_ket();
                            match among_var {
                                1 => {
                                    self.program.slice_from("ș");
                                }
                                2 => {
                                    self.program.slice_from("ț");
                                }
                                _ => {}
                            }
                            self.program.set_cursor(v_3);
                            break 'golab2;
                        }
                        self.program.set_cursor(v_3);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab1;
                        }
                        self.program.inc_cursor();
                    }
                    continue '__loop1;
                }
                self.program.set_cursor(v_2);
                break;
            }
        }
        self.program.set_cursor(v_1);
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
                        if !(self.program.in_grouping(G_V, 97, 259)) {
                            break 'lab2;
                        }
                        self.program.set_bra();
                        'lab3: {
                            #[allow(unused_mut)]
                            let mut v_3: isize = self.program.cursor();
                            'lab4: {
                                if !(self.program.eq_s("u")) {
                                    break 'lab4;
                                }
                                self.program.set_ket();
                                if !(self.program.in_grouping(G_V, 97, 259)) {
                                    break 'lab4;
                                }
                                self.program.slice_from("U");
                                break 'lab3;
                            }
                            self.program.set_cursor(v_3);
                            if !(self.program.eq_s("i")) {
                                break 'lab2;
                            }
                            self.program.set_ket();
                            if !(self.program.in_grouping(G_V, 97, 259)) {
                                break 'lab2;
                            }
                            self.program.slice_from("I");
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

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.b_standard_suffix_removed = false;
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if !self.r_combo_suffix() {
                    break 'lab0;
                }
                continue '__loop1;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            break;
        }
        self.program.set_ket();
        among_var = self.program.find_among_b(A_4);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r2() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                if !(self.program.eq_s_b("ț")) {
                    return false;
                }
                self.program.set_bra();
                self.program.slice_from("t");
            }
            3 => {
                self.program.slice_from("ist");
            }
            _ => {}
        }
        self.b_standard_suffix_removed = true;
        return true;
    }

    /// Lucene's `r_step_0`.
    fn r_step_0(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_2);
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
            4 => {
                self.program.slice_from("i");
            }
            5 => {
                {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if !(self.program.eq_s_b("ab")) {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                }
                self.program.slice_from("i");
            }
            6 => {
                self.program.slice_from("at");
            }
            7 => {
                self.program.slice_from("ați");
            }
            _ => {}
        }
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
        among_var = self.program.find_among_b(A_5);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.out_grouping_b(G_V, 97, 259)) {
                            break 'lab1;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    if !(self.program.eq_s_b("u")) {
                        self.program.set_limit_backward(v_1);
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
        self.program.set_limit_backward(v_1);
        return true;
    }

    /// Lucene's `r_vowel_suffix`.
    fn r_vowel_suffix(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_6) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_rv() {
            return false;
        }
        self.program.slice_del();
        return true;
    }
}

impl Default for RomanianStemmer {
    fn default() -> Self {
        RomanianStemmer::new()
    }
}
