//! The Snowball Spanish stemmer, Lucene's
//! `org.tartarus.snowball.ext.SpanishStemmer`.
//!
//! Generated from Lucene's `SpanishStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::spanish`. The `Among`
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
    Among::new("", -1, 6),
    Among::new("á", 0, 1),
    Among::new("é", 0, 2),
    Among::new("í", 0, 3),
    Among::new("ó", 0, 4),
    Among::new("ú", 0, 5),
];

const A_1: &[Among] = &[
    Among::new("la", -1, -1),
    Among::new("sela", 0, -1),
    Among::new("le", -1, -1),
    Among::new("me", -1, -1),
    Among::new("se", -1, -1),
    Among::new("lo", -1, -1),
    Among::new("selo", 5, -1),
    Among::new("las", -1, -1),
    Among::new("selas", 7, -1),
    Among::new("les", -1, -1),
    Among::new("los", -1, -1),
    Among::new("selos", 10, -1),
    Among::new("nos", -1, -1),
];

const A_2: &[Among] = &[
    Among::new("ando", -1, 6),
    Among::new("iendo", -1, 6),
    Among::new("yendo", -1, 7),
    Among::new("ándo", -1, 2),
    Among::new("iéndo", -1, 1),
    Among::new("ar", -1, 6),
    Among::new("er", -1, 6),
    Among::new("ir", -1, 6),
    Among::new("ár", -1, 3),
    Among::new("ér", -1, 4),
    Among::new("ír", -1, 5),
];

const A_3: &[Among] = &[
    Among::new("ic", -1, -1),
    Among::new("ad", -1, -1),
    Among::new("os", -1, -1),
    Among::new("iv", -1, 1),
];

const A_4: &[Among] = &[
    Among::new("able", -1, 1),
    Among::new("ible", -1, 1),
    Among::new("ante", -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ic", -1, 1),
    Among::new("abil", -1, 1),
    Among::new("iv", -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ica", -1, 1),
    Among::new("ancia", -1, 2),
    Among::new("encia", -1, 5),
    Among::new("adora", -1, 2),
    Among::new("osa", -1, 1),
    Among::new("ista", -1, 1),
    Among::new("iva", -1, 9),
    Among::new("anza", -1, 1),
    Among::new("logía", -1, 3),
    Among::new("idad", -1, 8),
    Among::new("able", -1, 1),
    Among::new("ible", -1, 1),
    Among::new("ante", -1, 2),
    Among::new("mente", -1, 7),
    Among::new("amente", 13, 6),
    Among::new("acion", -1, 2),
    Among::new("ucion", -1, 4),
    Among::new("ación", -1, 2),
    Among::new("ución", -1, 4),
    Among::new("ico", -1, 1),
    Among::new("ismo", -1, 1),
    Among::new("oso", -1, 1),
    Among::new("amiento", -1, 1),
    Among::new("imiento", -1, 1),
    Among::new("ivo", -1, 9),
    Among::new("ador", -1, 2),
    Among::new("icas", -1, 1),
    Among::new("ancias", -1, 2),
    Among::new("encias", -1, 5),
    Among::new("adoras", -1, 2),
    Among::new("osas", -1, 1),
    Among::new("istas", -1, 1),
    Among::new("ivas", -1, 9),
    Among::new("anzas", -1, 1),
    Among::new("logías", -1, 3),
    Among::new("idades", -1, 8),
    Among::new("ables", -1, 1),
    Among::new("ibles", -1, 1),
    Among::new("aciones", -1, 2),
    Among::new("uciones", -1, 4),
    Among::new("adores", -1, 2),
    Among::new("antes", -1, 2),
    Among::new("icos", -1, 1),
    Among::new("ismos", -1, 1),
    Among::new("osos", -1, 1),
    Among::new("amientos", -1, 1),
    Among::new("imientos", -1, 1),
    Among::new("ivos", -1, 9),
];

const A_7: &[Among] = &[
    Among::new("ya", -1, 1),
    Among::new("ye", -1, 1),
    Among::new("yan", -1, 1),
    Among::new("yen", -1, 1),
    Among::new("yeron", -1, 1),
    Among::new("yendo", -1, 1),
    Among::new("yo", -1, 1),
    Among::new("yas", -1, 1),
    Among::new("yes", -1, 1),
    Among::new("yais", -1, 1),
    Among::new("yamos", -1, 1),
    Among::new("yó", -1, 1),
];

const A_8: &[Among] = &[
    Among::new("aba", -1, 2),
    Among::new("ada", -1, 2),
    Among::new("ida", -1, 2),
    Among::new("ara", -1, 2),
    Among::new("iera", -1, 2),
    Among::new("ía", -1, 2),
    Among::new("aría", 5, 2),
    Among::new("ería", 5, 2),
    Among::new("iría", 5, 2),
    Among::new("ad", -1, 2),
    Among::new("ed", -1, 2),
    Among::new("id", -1, 2),
    Among::new("ase", -1, 2),
    Among::new("iese", -1, 2),
    Among::new("aste", -1, 2),
    Among::new("iste", -1, 2),
    Among::new("an", -1, 2),
    Among::new("aban", 16, 2),
    Among::new("aran", 16, 2),
    Among::new("ieran", 16, 2),
    Among::new("ían", 16, 2),
    Among::new("arían", 20, 2),
    Among::new("erían", 20, 2),
    Among::new("irían", 20, 2),
    Among::new("en", -1, 1),
    Among::new("asen", 24, 2),
    Among::new("iesen", 24, 2),
    Among::new("aron", -1, 2),
    Among::new("ieron", -1, 2),
    Among::new("arán", -1, 2),
    Among::new("erán", -1, 2),
    Among::new("irán", -1, 2),
    Among::new("ado", -1, 2),
    Among::new("ido", -1, 2),
    Among::new("ando", -1, 2),
    Among::new("iendo", -1, 2),
    Among::new("ar", -1, 2),
    Among::new("er", -1, 2),
    Among::new("ir", -1, 2),
    Among::new("as", -1, 2),
    Among::new("abas", 39, 2),
    Among::new("adas", 39, 2),
    Among::new("idas", 39, 2),
    Among::new("aras", 39, 2),
    Among::new("ieras", 39, 2),
    Among::new("ías", 39, 2),
    Among::new("arías", 45, 2),
    Among::new("erías", 45, 2),
    Among::new("irías", 45, 2),
    Among::new("es", -1, 1),
    Among::new("ases", 49, 2),
    Among::new("ieses", 49, 2),
    Among::new("abais", -1, 2),
    Among::new("arais", -1, 2),
    Among::new("ierais", -1, 2),
    Among::new("íais", -1, 2),
    Among::new("aríais", 55, 2),
    Among::new("eríais", 55, 2),
    Among::new("iríais", 55, 2),
    Among::new("aseis", -1, 2),
    Among::new("ieseis", -1, 2),
    Among::new("asteis", -1, 2),
    Among::new("isteis", -1, 2),
    Among::new("áis", -1, 2),
    Among::new("éis", -1, 1),
    Among::new("aréis", 64, 2),
    Among::new("eréis", 64, 2),
    Among::new("iréis", 64, 2),
    Among::new("ados", -1, 2),
    Among::new("idos", -1, 2),
    Among::new("amos", -1, 2),
    Among::new("ábamos", 70, 2),
    Among::new("áramos", 70, 2),
    Among::new("iéramos", 70, 2),
    Among::new("íamos", 70, 2),
    Among::new("aríamos", 74, 2),
    Among::new("eríamos", 74, 2),
    Among::new("iríamos", 74, 2),
    Among::new("emos", -1, 1),
    Among::new("aremos", 78, 2),
    Among::new("eremos", 78, 2),
    Among::new("iremos", 78, 2),
    Among::new("ásemos", 78, 2),
    Among::new("iésemos", 78, 2),
    Among::new("imos", -1, 2),
    Among::new("arás", -1, 2),
    Among::new("erás", -1, 2),
    Among::new("irás", -1, 2),
    Among::new("ís", -1, 2),
    Among::new("ará", -1, 2),
    Among::new("erá", -1, 2),
    Among::new("irá", -1, 2),
    Among::new("aré", -1, 2),
    Among::new("eré", -1, 2),
    Among::new("iré", -1, 2),
    Among::new("ió", -1, 2),
];

const A_9: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("e", -1, 2),
    Among::new("o", -1, 1),
    Among::new("os", -1, 1),
    Among::new("á", -1, 1),
    Among::new("é", -1, 2),
    Among::new("í", -1, 1),
    Among::new("ó", -1, 1),
];

const G_V: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 17, 4, 10,
];

/// The Snowball Spanish stemmer, Lucene's
/// `org.tartarus.snowball.ext.SpanishStemmer`.
#[derive(Clone, Debug)]
pub struct SpanishStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    i_pv: isize,
}

impl SpanishStemmer {
    /// Creates the stemmer, as `new SpanishStemmer()`.
    pub fn new() -> Self {
        SpanishStemmer {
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
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.r_attached_pronoun();
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !self.r_standard_suffix() {
                        break 'lab2;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                'lab3: {
                    if !self.r_y_verb_suffix() {
                        break 'lab3;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                if !self.r_verb_suffix() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_residual_suffix();
        self.program.set_cursor(self.program.limit() - v_4);
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.cursor();
        self.r_postlude();
        self.program.set_cursor(v_5);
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
        if self.program.find_among_b(A_1) == 0 {
            return false;
        }
        self.program.set_bra();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            return false;
        }
        if !self.r_rv() {
            return false;
        }
        match among_var {
            1 => {
                self.program.set_bra();
                self.program.slice_from("iendo");
            }
            2 => {
                self.program.set_bra();
                self.program.slice_from("ando");
            }
            3 => {
                self.program.set_bra();
                self.program.slice_from("ar");
            }
            4 => {
                self.program.set_bra();
                self.program.slice_from("er");
            }
            5 => {
                self.program.set_bra();
                self.program.slice_from("ir");
            }
            6 => {
                self.program.slice_del();
            }
            7 => {
                if !(self.program.eq_s_b("u")) {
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
                    if !(self.program.in_grouping(G_V, 97, 252)) {
                        break 'lab2;
                    }
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab4: {
                            if !(self.program.out_grouping(G_V, 97, 252)) {
                                break 'lab4;
                            }
                            if !self.program.go_out_grouping(G_V, 97, 252) {
                                break 'lab4;
                            }
                            self.program.inc_cursor();
                            break 'lab3;
                        }
                        self.program.set_cursor(v_3);
                        if !(self.program.in_grouping(G_V, 97, 252)) {
                            break 'lab2;
                        }
                        if !self.program.go_in_grouping(G_V, 97, 252) {
                            break 'lab2;
                        }
                        self.program.inc_cursor();
                    }
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                if !(self.program.out_grouping(G_V, 97, 252)) {
                    break 'lab0;
                }
                'lab5: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab6: {
                        if !(self.program.out_grouping(G_V, 97, 252)) {
                            break 'lab6;
                        }
                        if !self.program.go_out_grouping(G_V, 97, 252) {
                            break 'lab6;
                        }
                        self.program.inc_cursor();
                        break 'lab5;
                    }
                    self.program.set_cursor(v_4);
                    if !(self.program.in_grouping(G_V, 97, 252)) {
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
            if !self.program.go_out_grouping(G_V, 97, 252) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 252) {
                break 'lab7;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 252) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 252) {
                break 'lab7;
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
                among_var = self.program.find_among(A_0);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("a");
                    }
                    2 => {
                        self.program.slice_from("e");
                    }
                    3 => {
                        self.program.slice_from("i");
                    }
                    4 => {
                        self.program.slice_from("o");
                    }
                    5 => {
                        self.program.slice_from("u");
                    }
                    6 => {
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

    /// Lucene's `r_residual_suffix`.
    fn r_residual_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_9);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    self.program.set_ket();
                    if !(self.program.eq_s_b("u")) {
                        self.program.set_cursor(self.program.limit() - v_1);
                        break 'lab0;
                    }
                    self.program.set_bra();
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    if !(self.program.eq_s_b("g")) {
                        self.program.set_cursor(self.program.limit() - v_1);
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    if !self.r_rv() {
                        self.program.set_cursor(self.program.limit() - v_1);
                        break 'lab0;
                    }
                    self.program.slice_del();
                }
            }
            _ => {}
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
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    self.program.set_ket();
                    among_var = self.program.find_among_b(A_3);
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
            7 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    self.program.set_ket();
                    if self.program.find_among_b(A_4) == 0 {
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
            8 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_4: isize = self.program.limit() - self.program.cursor();
                'lab3: {
                    self.program.set_ket();
                    if self.program.find_among_b(A_5) == 0 {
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
            9 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.limit() - self.program.cursor();
                'lab4: {
                    self.program.set_ket();
                    if !(self.program.eq_s_b("at")) {
                        self.program.set_cursor(self.program.limit() - v_5);
                        break 'lab4;
                    }
                    self.program.set_bra();
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_5);
                        break 'lab4;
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
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_pv {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_pv);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_8);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    if !(self.program.eq_s_b("u")) {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab0;
                    }
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    if !(self.program.eq_s_b("g")) {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                }
                self.program.set_bra();
                self.program.slice_del();
            }
            2 => {
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_y_verb_suffix`.
    fn r_y_verb_suffix(&mut self) -> bool {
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
        self.program.set_limit_backward(v_1);
        if !(self.program.eq_s_b("u")) {
            return false;
        }
        self.program.slice_del();
        return true;
    }
}

impl Default for SpanishStemmer {
    fn default() -> Self {
        SpanishStemmer::new()
    }
}
