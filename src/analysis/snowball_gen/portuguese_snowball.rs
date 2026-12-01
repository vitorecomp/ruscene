//! The Snowball Portuguese stemmer, Lucene's
//! `org.tartarus.snowball.ext.PortugueseStemmer`.
//!
//! Generated from Lucene's `PortugueseStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::portuguese_snowball`. The `Among`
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
    Among::new("", -1, 3),
    Among::new("ã", 0, 1),
    Among::new("õ", 0, 2),
];

const A_1: &[Among] = &[
    Among::new("", -1, 3),
    Among::new("a~", 0, 1),
    Among::new("o~", 0, 2),
];

const A_2: &[Among] = &[
    Among::new("ic", -1, -1),
    Among::new("ad", -1, -1),
    Among::new("os", -1, -1),
    Among::new("iv", -1, 1),
];

const A_3: &[Among] = &[
    Among::new("ante", -1, 1),
    Among::new("avel", -1, 1),
    Among::new("ível", -1, 1),
];

const A_4: &[Among] = &[
    Among::new("ic", -1, 1),
    Among::new("abil", -1, 1),
    Among::new("iv", -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ica", -1, 1),
    Among::new("ância", -1, 1),
    Among::new("ência", -1, 4),
    Among::new("logia", -1, 2),
    Among::new("ira", -1, 9),
    Among::new("adora", -1, 1),
    Among::new("osa", -1, 1),
    Among::new("ista", -1, 1),
    Among::new("iva", -1, 8),
    Among::new("eza", -1, 1),
    Among::new("idade", -1, 7),
    Among::new("ante", -1, 1),
    Among::new("mente", -1, 6),
    Among::new("amente", 12, 5),
    Among::new("ável", -1, 1),
    Among::new("ível", -1, 1),
    Among::new("ico", -1, 1),
    Among::new("ismo", -1, 1),
    Among::new("oso", -1, 1),
    Among::new("amento", -1, 1),
    Among::new("imento", -1, 1),
    Among::new("ivo", -1, 8),
    Among::new("aça~o", -1, 1),
    Among::new("uça~o", -1, 3),
    Among::new("ador", -1, 1),
    Among::new("icas", -1, 1),
    Among::new("ências", -1, 4),
    Among::new("logias", -1, 2),
    Among::new("iras", -1, 9),
    Among::new("adoras", -1, 1),
    Among::new("osas", -1, 1),
    Among::new("istas", -1, 1),
    Among::new("ivas", -1, 8),
    Among::new("ezas", -1, 1),
    Among::new("idades", -1, 7),
    Among::new("adores", -1, 1),
    Among::new("antes", -1, 1),
    Among::new("aço~es", -1, 1),
    Among::new("uço~es", -1, 3),
    Among::new("icos", -1, 1),
    Among::new("ismos", -1, 1),
    Among::new("osos", -1, 1),
    Among::new("amentos", -1, 1),
    Among::new("imentos", -1, 1),
    Among::new("ivos", -1, 8),
];

const A_6: &[Among] = &[
    Among::new("ada", -1, 1),
    Among::new("ida", -1, 1),
    Among::new("ia", -1, 1),
    Among::new("aria", 2, 1),
    Among::new("eria", 2, 1),
    Among::new("iria", 2, 1),
    Among::new("ara", -1, 1),
    Among::new("era", -1, 1),
    Among::new("ira", -1, 1),
    Among::new("ava", -1, 1),
    Among::new("asse", -1, 1),
    Among::new("esse", -1, 1),
    Among::new("isse", -1, 1),
    Among::new("aste", -1, 1),
    Among::new("este", -1, 1),
    Among::new("iste", -1, 1),
    Among::new("ei", -1, 1),
    Among::new("arei", 16, 1),
    Among::new("erei", 16, 1),
    Among::new("irei", 16, 1),
    Among::new("am", -1, 1),
    Among::new("iam", 20, 1),
    Among::new("ariam", 21, 1),
    Among::new("eriam", 21, 1),
    Among::new("iriam", 21, 1),
    Among::new("aram", 20, 1),
    Among::new("eram", 20, 1),
    Among::new("iram", 20, 1),
    Among::new("avam", 20, 1),
    Among::new("em", -1, 1),
    Among::new("arem", 29, 1),
    Among::new("erem", 29, 1),
    Among::new("irem", 29, 1),
    Among::new("assem", 29, 1),
    Among::new("essem", 29, 1),
    Among::new("issem", 29, 1),
    Among::new("ado", -1, 1),
    Among::new("ido", -1, 1),
    Among::new("ando", -1, 1),
    Among::new("endo", -1, 1),
    Among::new("indo", -1, 1),
    Among::new("ara~o", -1, 1),
    Among::new("era~o", -1, 1),
    Among::new("ira~o", -1, 1),
    Among::new("ar", -1, 1),
    Among::new("er", -1, 1),
    Among::new("ir", -1, 1),
    Among::new("as", -1, 1),
    Among::new("adas", 47, 1),
    Among::new("idas", 47, 1),
    Among::new("ias", 47, 1),
    Among::new("arias", 50, 1),
    Among::new("erias", 50, 1),
    Among::new("irias", 50, 1),
    Among::new("aras", 47, 1),
    Among::new("eras", 47, 1),
    Among::new("iras", 47, 1),
    Among::new("avas", 47, 1),
    Among::new("es", -1, 1),
    Among::new("ardes", 58, 1),
    Among::new("erdes", 58, 1),
    Among::new("irdes", 58, 1),
    Among::new("ares", 58, 1),
    Among::new("eres", 58, 1),
    Among::new("ires", 58, 1),
    Among::new("asses", 58, 1),
    Among::new("esses", 58, 1),
    Among::new("isses", 58, 1),
    Among::new("astes", 58, 1),
    Among::new("estes", 58, 1),
    Among::new("istes", 58, 1),
    Among::new("is", -1, 1),
    Among::new("ais", 71, 1),
    Among::new("eis", 71, 1),
    Among::new("areis", 73, 1),
    Among::new("ereis", 73, 1),
    Among::new("ireis", 73, 1),
    Among::new("áreis", 73, 1),
    Among::new("éreis", 73, 1),
    Among::new("íreis", 73, 1),
    Among::new("ásseis", 73, 1),
    Among::new("ésseis", 73, 1),
    Among::new("ísseis", 73, 1),
    Among::new("áveis", 73, 1),
    Among::new("íeis", 73, 1),
    Among::new("aríeis", 84, 1),
    Among::new("eríeis", 84, 1),
    Among::new("iríeis", 84, 1),
    Among::new("ados", -1, 1),
    Among::new("idos", -1, 1),
    Among::new("amos", -1, 1),
    Among::new("áramos", 90, 1),
    Among::new("éramos", 90, 1),
    Among::new("íramos", 90, 1),
    Among::new("ávamos", 90, 1),
    Among::new("íamos", 90, 1),
    Among::new("aríamos", 95, 1),
    Among::new("eríamos", 95, 1),
    Among::new("iríamos", 95, 1),
    Among::new("emos", -1, 1),
    Among::new("aremos", 99, 1),
    Among::new("eremos", 99, 1),
    Among::new("iremos", 99, 1),
    Among::new("ássemos", 99, 1),
    Among::new("êssemos", 99, 1),
    Among::new("íssemos", 99, 1),
    Among::new("imos", -1, 1),
    Among::new("armos", -1, 1),
    Among::new("ermos", -1, 1),
    Among::new("irmos", -1, 1),
    Among::new("ámos", -1, 1),
    Among::new("arás", -1, 1),
    Among::new("erás", -1, 1),
    Among::new("irás", -1, 1),
    Among::new("eu", -1, 1),
    Among::new("iu", -1, 1),
    Among::new("ou", -1, 1),
    Among::new("ará", -1, 1),
    Among::new("erá", -1, 1),
    Among::new("irá", -1, 1),
];

const A_7: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("i", -1, 1),
    Among::new("o", -1, 1),
    Among::new("os", -1, 1),
    Among::new("á", -1, 1),
    Among::new("í", -1, 1),
    Among::new("ó", -1, 1),
];

const A_8: &[Among] = &[
    Among::new("e", -1, 1),
    Among::new("ç", -1, 2),
    Among::new("é", -1, 1),
    Among::new("ê", -1, 1),
];

const G_V: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 19, 12, 2,
];

/// The Snowball Portuguese stemmer, Lucene's
/// `org.tartarus.snowball.ext.PortugueseStemmer`.
#[derive(Clone, Debug)]
pub struct PortugueseStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    i_pv: isize,
}

impl PortugueseStemmer {
    /// Creates the stemmer, as `new PortugueseStemmer()`.
    pub fn new() -> Self {
        PortugueseStemmer {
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
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_5: isize = self.program.limit() - self.program.cursor();
                        'lab4: {
                            if !self.r_standard_suffix() {
                                break 'lab4;
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_5);
                        if !self.r_verb_suffix() {
                            break 'lab2;
                        }
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.limit() - self.program.cursor();
                    'lab5: {
                        self.program.set_ket();
                        if !(self.program.eq_s_b("i")) {
                            break 'lab5;
                        }
                        self.program.set_bra();
                        #[allow(unused_mut)]
                        let mut v_7: isize = self.program.limit() - self.program.cursor();
                        if !(self.program.eq_s_b("c")) {
                            break 'lab5;
                        }
                        self.program.set_cursor(self.program.limit() - v_7);
                        if !self.r_rv() {
                            break 'lab5;
                        }
                        self.program.slice_del();
                    }
                    self.program.set_cursor(self.program.limit() - v_6);
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                if !self.r_residual_suffix() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.limit() - self.program.cursor();
        self.r_residual_form();
        self.program.set_cursor(self.program.limit() - v_8);
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.cursor();
        self.r_postlude();
        self.program.set_cursor(v_9);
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
                    if !(self.program.in_grouping(G_V, 97, 250)) {
                        break 'lab2;
                    }
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab4: {
                            if !(self.program.out_grouping(G_V, 97, 250)) {
                                break 'lab4;
                            }
                            if !self.program.go_out_grouping(G_V, 97, 250) {
                                break 'lab4;
                            }
                            self.program.inc_cursor();
                            break 'lab3;
                        }
                        self.program.set_cursor(v_3);
                        if !(self.program.in_grouping(G_V, 97, 250)) {
                            break 'lab2;
                        }
                        if !self.program.go_in_grouping(G_V, 97, 250) {
                            break 'lab2;
                        }
                        self.program.inc_cursor();
                    }
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                if !(self.program.out_grouping(G_V, 97, 250)) {
                    break 'lab0;
                }
                'lab5: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab6: {
                        if !(self.program.out_grouping(G_V, 97, 250)) {
                            break 'lab6;
                        }
                        if !self.program.go_out_grouping(G_V, 97, 250) {
                            break 'lab6;
                        }
                        self.program.inc_cursor();
                        break 'lab5;
                    }
                    self.program.set_cursor(v_4);
                    if !(self.program.in_grouping(G_V, 97, 250)) {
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
            if !self.program.go_out_grouping(G_V, 97, 250) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 250) {
                break 'lab7;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 250) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 250) {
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
                among_var = self.program.find_among(A_1);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("ã");
                    }
                    2 => {
                        self.program.slice_from("õ");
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
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                self.program.set_bra();
                among_var = self.program.find_among(A_0);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("a~");
                    }
                    2 => {
                        self.program.slice_from("o~");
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

    /// Lucene's `r_residual_form`.
    fn r_residual_form(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_8);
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
                self.program.set_ket();
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.eq_s_b("u")) {
                            break 'lab1;
                        }
                        self.program.set_bra();
                        #[allow(unused_mut)]
                        let mut v_2: isize = self.program.limit() - self.program.cursor();
                        if !(self.program.eq_s_b("g")) {
                            break 'lab1;
                        }
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                    if !(self.program.eq_s_b("i")) {
                        return false;
                    }
                    self.program.set_bra();
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    if !(self.program.eq_s_b("c")) {
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                }
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("c");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_residual_suffix`.
    fn r_residual_suffix(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_7) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_rv() {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_5);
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
                self.program.slice_from("log");
            }
            3 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_from("u");
            }
            4 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_from("ente");
            }
            5 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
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
                    if !self.r_r2() {
                        self.program.set_cursor(self.program.limit() - v_1);
                        break 'lab0;
                    }
                    self.program.slice_del();
                    match among_var {
                        1 => {
                            self.program.set_ket();
                            if !(self.program.eq_s_b("at")) {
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
                        _ => {}
                    }
                }
            }
            6 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    self.program.set_ket();
                    if self.program.find_among_b(A_3) == 0 {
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
                }
            }
            9 => {
                if !self.r_rv() {
                    return false;
                }
                if !(self.program.eq_s_b("e")) {
                    return false;
                }
                self.program.slice_from("ir");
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
        if self.program.find_among_b(A_6) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.program.set_limit_backward(v_1);
        return true;
    }
}

impl Default for PortugueseStemmer {
    fn default() -> Self {
        PortugueseStemmer::new()
    }
}
