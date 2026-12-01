//! The Snowball Italian stemmer, Lucene's
//! `org.tartarus.snowball.ext.ItalianStemmer`.
//!
//! Generated from Lucene's `ItalianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::italian`. The `Among`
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
    Among::new("", -1, 7),
    Among::new("qu", 0, 6),
    Among::new("á", 0, 1),
    Among::new("é", 0, 2),
    Among::new("í", 0, 3),
    Among::new("ó", 0, 4),
    Among::new("ú", 0, 5),
];

const A_1: &[Among] = &[
    Among::new("", -1, 3),
    Among::new("I", 0, 1),
    Among::new("U", 0, 2),
];

const A_2: &[Among] = &[
    Among::new("la", -1, -1),
    Among::new("cela", 0, -1),
    Among::new("gliela", 0, -1),
    Among::new("mela", 0, -1),
    Among::new("tela", 0, -1),
    Among::new("vela", 0, -1),
    Among::new("le", -1, -1),
    Among::new("cele", 6, -1),
    Among::new("gliele", 6, -1),
    Among::new("mele", 6, -1),
    Among::new("tele", 6, -1),
    Among::new("vele", 6, -1),
    Among::new("ne", -1, -1),
    Among::new("cene", 12, -1),
    Among::new("gliene", 12, -1),
    Among::new("mene", 12, -1),
    Among::new("sene", 12, -1),
    Among::new("tene", 12, -1),
    Among::new("vene", 12, -1),
    Among::new("ci", -1, -1),
    Among::new("li", -1, -1),
    Among::new("celi", 20, -1),
    Among::new("glieli", 20, -1),
    Among::new("meli", 20, -1),
    Among::new("teli", 20, -1),
    Among::new("veli", 20, -1),
    Among::new("gli", 20, -1),
    Among::new("mi", -1, -1),
    Among::new("si", -1, -1),
    Among::new("ti", -1, -1),
    Among::new("vi", -1, -1),
    Among::new("lo", -1, -1),
    Among::new("celo", 31, -1),
    Among::new("glielo", 31, -1),
    Among::new("melo", 31, -1),
    Among::new("telo", 31, -1),
    Among::new("velo", 31, -1),
];

const A_3: &[Among] = &[
    Among::new("ando", -1, 1),
    Among::new("endo", -1, 1),
    Among::new("ar", -1, 2),
    Among::new("er", -1, 2),
    Among::new("ir", -1, 2),
];

const A_4: &[Among] = &[
    Among::new("ic", -1, -1),
    Among::new("abil", -1, -1),
    Among::new("os", -1, -1),
    Among::new("iv", -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ic", -1, 1),
    Among::new("abil", -1, 1),
    Among::new("iv", -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ica", -1, 1),
    Among::new("logia", -1, 3),
    Among::new("osa", -1, 1),
    Among::new("ista", -1, 1),
    Among::new("iva", -1, 9),
    Among::new("anza", -1, 1),
    Among::new("enza", -1, 5),
    Among::new("ice", -1, 1),
    Among::new("atrice", 7, 1),
    Among::new("iche", -1, 1),
    Among::new("logie", -1, 3),
    Among::new("abile", -1, 1),
    Among::new("ibile", -1, 1),
    Among::new("usione", -1, 4),
    Among::new("azione", -1, 2),
    Among::new("uzione", -1, 4),
    Among::new("atore", -1, 2),
    Among::new("ose", -1, 1),
    Among::new("ante", -1, 1),
    Among::new("mente", -1, 1),
    Among::new("amente", 19, 7),
    Among::new("iste", -1, 1),
    Among::new("ive", -1, 9),
    Among::new("anze", -1, 1),
    Among::new("enze", -1, 5),
    Among::new("ici", -1, 1),
    Among::new("atrici", 25, 1),
    Among::new("ichi", -1, 1),
    Among::new("abili", -1, 1),
    Among::new("ibili", -1, 1),
    Among::new("ismi", -1, 1),
    Among::new("usioni", -1, 4),
    Among::new("azioni", -1, 2),
    Among::new("uzioni", -1, 4),
    Among::new("atori", -1, 2),
    Among::new("osi", -1, 1),
    Among::new("anti", -1, 1),
    Among::new("amenti", -1, 6),
    Among::new("imenti", -1, 6),
    Among::new("isti", -1, 1),
    Among::new("ivi", -1, 9),
    Among::new("ico", -1, 1),
    Among::new("ismo", -1, 1),
    Among::new("oso", -1, 1),
    Among::new("amento", -1, 6),
    Among::new("imento", -1, 6),
    Among::new("ivo", -1, 9),
    Among::new("ità", -1, 8),
    Among::new("istà", -1, 1),
    Among::new("istè", -1, 1),
    Among::new("istì", -1, 1),
];

const A_7: &[Among] = &[
    Among::new("isca", -1, 1),
    Among::new("enda", -1, 1),
    Among::new("ata", -1, 1),
    Among::new("ita", -1, 1),
    Among::new("uta", -1, 1),
    Among::new("ava", -1, 1),
    Among::new("eva", -1, 1),
    Among::new("iva", -1, 1),
    Among::new("erebbe", -1, 1),
    Among::new("irebbe", -1, 1),
    Among::new("isce", -1, 1),
    Among::new("ende", -1, 1),
    Among::new("are", -1, 1),
    Among::new("ere", -1, 1),
    Among::new("ire", -1, 1),
    Among::new("asse", -1, 1),
    Among::new("ate", -1, 1),
    Among::new("avate", 16, 1),
    Among::new("evate", 16, 1),
    Among::new("ivate", 16, 1),
    Among::new("ete", -1, 1),
    Among::new("erete", 20, 1),
    Among::new("irete", 20, 1),
    Among::new("ite", -1, 1),
    Among::new("ereste", -1, 1),
    Among::new("ireste", -1, 1),
    Among::new("ute", -1, 1),
    Among::new("erai", -1, 1),
    Among::new("irai", -1, 1),
    Among::new("isci", -1, 1),
    Among::new("endi", -1, 1),
    Among::new("erei", -1, 1),
    Among::new("irei", -1, 1),
    Among::new("assi", -1, 1),
    Among::new("ati", -1, 1),
    Among::new("iti", -1, 1),
    Among::new("eresti", -1, 1),
    Among::new("iresti", -1, 1),
    Among::new("uti", -1, 1),
    Among::new("avi", -1, 1),
    Among::new("evi", -1, 1),
    Among::new("ivi", -1, 1),
    Among::new("isco", -1, 1),
    Among::new("ando", -1, 1),
    Among::new("endo", -1, 1),
    Among::new("Yamo", -1, 1),
    Among::new("iamo", -1, 1),
    Among::new("avamo", -1, 1),
    Among::new("evamo", -1, 1),
    Among::new("ivamo", -1, 1),
    Among::new("eremo", -1, 1),
    Among::new("iremo", -1, 1),
    Among::new("assimo", -1, 1),
    Among::new("ammo", -1, 1),
    Among::new("emmo", -1, 1),
    Among::new("eremmo", 54, 1),
    Among::new("iremmo", 54, 1),
    Among::new("immo", -1, 1),
    Among::new("ano", -1, 1),
    Among::new("iscano", 58, 1),
    Among::new("avano", 58, 1),
    Among::new("evano", 58, 1),
    Among::new("ivano", 58, 1),
    Among::new("eranno", -1, 1),
    Among::new("iranno", -1, 1),
    Among::new("ono", -1, 1),
    Among::new("iscono", 65, 1),
    Among::new("arono", 65, 1),
    Among::new("erono", 65, 1),
    Among::new("irono", 65, 1),
    Among::new("erebbero", -1, 1),
    Among::new("irebbero", -1, 1),
    Among::new("assero", -1, 1),
    Among::new("essero", -1, 1),
    Among::new("issero", -1, 1),
    Among::new("ato", -1, 1),
    Among::new("ito", -1, 1),
    Among::new("uto", -1, 1),
    Among::new("avo", -1, 1),
    Among::new("evo", -1, 1),
    Among::new("ivo", -1, 1),
    Among::new("ar", -1, 1),
    Among::new("ir", -1, 1),
    Among::new("erà", -1, 1),
    Among::new("irà", -1, 1),
    Among::new("erò", -1, 1),
    Among::new("irò", -1, 1),
];

const G_V: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 128, 8, 2, 1,
];

const G_AEIO: &[u8] = &[
    17, 65, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 128, 8, 2,
];

const G_CG: &[u8] = &[17];

/// The Snowball Italian stemmer, Lucene's
/// `org.tartarus.snowball.ext.ItalianStemmer`.
#[derive(Clone, Debug)]
pub struct ItalianStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    i_pv: isize,
}

impl ItalianStemmer {
    /// Creates the stemmer, as `new ItalianStemmer()`.
    pub fn new() -> Self {
        ItalianStemmer {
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
        self.r_prelude();
        self.program.set_cursor(v_1);
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_attached_pronoun();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_4: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !self.r_standard_suffix() {
                        break 'lab2;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_4);
                if !self.r_verb_suffix() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_vowel_suffix();
        self.program.set_cursor(self.program.limit() - v_5);
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.cursor();
        self.r_postlude();
        self.program.set_cursor(v_6);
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

    /// Lucene's `r_attached_pronoun`.
    fn r_attached_pronoun(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        if self.program.find_among_b(A_2) == 0 {
            return false;
        }
        self.program.set_bra();
        among_var = self.program.find_among_b(A_3);
        if among_var == 0 {
            return false;
        }
        if !self.r_rv() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("e");
            }
            _ => {}
        }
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
                    if !(self.program.in_grouping(G_V, 97, 249)) {
                        break 'lab2;
                    }
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab4: {
                            if !(self.program.out_grouping(G_V, 97, 249)) {
                                break 'lab4;
                            }
                            if !self.program.go_out_grouping(G_V, 97, 249) {
                                break 'lab4;
                            }
                            self.program.inc_cursor();
                            break 'lab3;
                        }
                        self.program.set_cursor(v_3);
                        if !(self.program.in_grouping(G_V, 97, 249)) {
                            break 'lab2;
                        }
                        if !self.program.go_in_grouping(G_V, 97, 249) {
                            break 'lab2;
                        }
                        self.program.inc_cursor();
                    }
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                'lab5: {
                    if !(self.program.eq_s("divan")) {
                        break 'lab5;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                if !(self.program.out_grouping(G_V, 97, 249)) {
                    break 'lab0;
                }
                'lab6: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab7: {
                        if !(self.program.out_grouping(G_V, 97, 249)) {
                            break 'lab7;
                        }
                        if !self.program.go_out_grouping(G_V, 97, 249) {
                            break 'lab7;
                        }
                        self.program.inc_cursor();
                        break 'lab6;
                    }
                    self.program.set_cursor(v_4);
                    if !(self.program.in_grouping(G_V, 97, 249)) {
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
        'lab8: {
            if !self.program.go_out_grouping(G_V, 97, 249) {
                break 'lab8;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 249) {
                break 'lab8;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 249) {
                break 'lab8;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 249) {
                break 'lab8;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_5);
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
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.cursor();
            'lab0: {
                self.program.set_bra();
                among_var = self.program.find_among(A_0);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("à");
                    }
                    2 => {
                        self.program.slice_from("è");
                    }
                    3 => {
                        self.program.slice_from("ì");
                    }
                    4 => {
                        self.program.slice_from("ò");
                    }
                    5 => {
                        self.program.slice_from("ù");
                    }
                    6 => {
                        self.program.slice_from("qU");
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
            self.program.set_cursor(v_2);
            break;
        }
        self.program.set_cursor(v_1);
        '__loop2: loop {
            #[allow(unused_mut)]
            let mut v_3: isize = self.program.cursor();
            'lab1: {
                'golab2: loop {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab3: {
                        if !(self.program.in_grouping(G_V, 97, 249)) {
                            break 'lab3;
                        }
                        self.program.set_bra();
                        'lab4: {
                            #[allow(unused_mut)]
                            let mut v_5: isize = self.program.cursor();
                            'lab5: {
                                if !(self.program.eq_s("u")) {
                                    break 'lab5;
                                }
                                self.program.set_ket();
                                if !(self.program.in_grouping(G_V, 97, 249)) {
                                    break 'lab5;
                                }
                                self.program.slice_from("U");
                                break 'lab4;
                            }
                            self.program.set_cursor(v_5);
                            if !(self.program.eq_s("i")) {
                                break 'lab3;
                            }
                            self.program.set_ket();
                            if !(self.program.in_grouping(G_V, 97, 249)) {
                                break 'lab3;
                            }
                            self.program.slice_from("I");
                        }
                        self.program.set_cursor(v_4);
                        break 'golab2;
                    }
                    self.program.set_cursor(v_4);
                    if self.program.cursor() >= self.program.limit() {
                        break 'lab1;
                    }
                    self.program.inc_cursor();
                }
                continue '__loop2;
            }
            self.program.set_cursor(v_3);
            break;
        }
        return true;
    }

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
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
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_1);
                        break 'lab0;
                    }
                    self.program.slice_del();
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
                self.program.slice_from("ente");
            }
            6 => {
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
            }
            7 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    self.program.set_ket();
                    among_var = self.program.find_among_b(A_4);
                    if among_var == 0 {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab1;
                    }
                    self.program.set_bra();
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab1;
                    }
                    self.program.slice_del();
                    match among_var {
                        1 => {
                            self.program.set_ket();
                            if !(self.program.eq_s_b("at")) {
                                self.program.set_cursor(self.program.limit() - v_2);
                                break 'lab1;
                            }
                            self.program.set_bra();
                            if !self.r_r2() {
                                self.program.set_cursor(self.program.limit() - v_2);
                                break 'lab1;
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
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    self.program.set_ket();
                    if self.program.find_among_b(A_5) == 0 {
                        self.program.set_cursor(self.program.limit() - v_3);
                        break 'lab2;
                    }
                    self.program.set_bra();
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_3);
                        break 'lab2;
                    }
                    self.program.slice_del();
                }
            }
            9 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_4: isize = self.program.limit() - self.program.cursor();
                'lab3: {
                    self.program.set_ket();
                    if !(self.program.eq_s_b("at")) {
                        self.program.set_cursor(self.program.limit() - v_4);
                        break 'lab3;
                    }
                    self.program.set_bra();
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_4);
                        break 'lab3;
                    }
                    self.program.slice_del();
                    self.program.set_ket();
                    if !(self.program.eq_s_b("ic")) {
                        self.program.set_cursor(self.program.limit() - v_4);
                        break 'lab3;
                    }
                    self.program.set_bra();
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_4);
                        break 'lab3;
                    }
                    self.program.slice_del();
                }
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_verb_suffix`.
    fn r_verb_suffix(&mut self) -> bool {
        if self.program.cursor() < self.i_pv {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_pv);
        self.program.set_ket();
        if self.program.find_among_b(A_7) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.program.set_limit_backward(v_1);
        return true;
    }

    /// Lucene's `r_vowel_suffix`.
    fn r_vowel_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if !(self.program.in_grouping_b(G_AEIO, 97, 242)) {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
            self.program.set_bra();
            if !self.r_rv() {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
            self.program.slice_del();
            self.program.set_ket();
            if !(self.program.eq_s_b("i")) {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
            self.program.set_bra();
            if !self.r_rv() {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
            self.program.slice_del();
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab1: {
            self.program.set_ket();
            if !(self.program.eq_s_b("h")) {
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab1;
            }
            self.program.set_bra();
            if !(self.program.in_grouping_b(G_CG, 99, 103)) {
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab1;
            }
            if !self.r_rv() {
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab1;
            }
            self.program.slice_del();
        }
        return true;
    }
}

impl Default for ItalianStemmer {
    fn default() -> Self {
        ItalianStemmer::new()
    }
}
