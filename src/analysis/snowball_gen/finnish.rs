//! The Snowball Finnish stemmer, Lucene's
//! `org.tartarus.snowball.ext.FinnishStemmer`.
//!
//! Generated from Lucene's `FinnishStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::finnish`. The `Among`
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
    Among::new("pa", -1, 1),
    Among::new("sti", -1, 2),
    Among::new("kaan", -1, 1),
    Among::new("han", -1, 1),
    Among::new("kin", -1, 1),
    Among::new("hän", -1, 1),
    Among::new("kään", -1, 1),
    Among::new("ko", -1, 1),
    Among::new("pä", -1, 1),
    Among::new("kö", -1, 1),
];

const A_1: &[Among] = &[
    Among::new("lla", -1, -1),
    Among::new("na", -1, -1),
    Among::new("ssa", -1, -1),
    Among::new("ta", -1, -1),
    Among::new("lta", 3, -1),
    Among::new("sta", 3, -1),
];

const A_2: &[Among] = &[
    Among::new("llä", -1, -1),
    Among::new("nä", -1, -1),
    Among::new("ssä", -1, -1),
    Among::new("tä", -1, -1),
    Among::new("ltä", 3, -1),
    Among::new("stä", 3, -1),
];

const A_3: &[Among] = &[Among::new("lle", -1, -1), Among::new("ine", -1, -1)];

const A_4: &[Among] = &[
    Among::new("nsa", -1, 3),
    Among::new("mme", -1, 3),
    Among::new("nne", -1, 3),
    Among::new("ni", -1, 2),
    Among::new("si", -1, 1),
    Among::new("an", -1, 4),
    Among::new("en", -1, 6),
    Among::new("än", -1, 5),
    Among::new("nsä", -1, 3),
];

const A_5: &[Among] = &[
    Among::new("aa", -1, -1),
    Among::new("ee", -1, -1),
    Among::new("ii", -1, -1),
    Among::new("oo", -1, -1),
    Among::new("uu", -1, -1),
    Among::new("ää", -1, -1),
    Among::new("öö", -1, -1),
];

const A_6: &[Among] = &[
    Among::new("a", -1, 8),
    Among::new("lla", 0, -1),
    Among::new("na", 0, -1),
    Among::new("ssa", 0, -1),
    Among::new("ta", 0, -1),
    Among::new("lta", 4, -1),
    Among::new("sta", 4, -1),
    Among::new("tta", 4, 2),
    Among::new("lle", -1, -1),
    Among::new("ine", -1, -1),
    Among::new("ksi", -1, -1),
    Among::new("n", -1, 7),
    Among::new("han", 11, 1),
    Among::with_method("den", 11, -1, r_vi),
    Among::with_method("seen", 11, -1, r_long),
    Among::new("hen", 11, 2),
    Among::with_method("tten", 11, -1, r_vi),
    Among::new("hin", 11, 3),
    Among::with_method("siin", 11, -1, r_vi),
    Among::new("hon", 11, 4),
    Among::new("hän", 11, 5),
    Among::new("hön", 11, 6),
    Among::new("ä", -1, 8),
    Among::new("llä", 22, -1),
    Among::new("nä", 22, -1),
    Among::new("ssä", 22, -1),
    Among::new("tä", 22, -1),
    Among::new("ltä", 26, -1),
    Among::new("stä", 26, -1),
    Among::new("ttä", 26, 2),
];

const A_7: &[Among] = &[
    Among::new("eja", -1, -1),
    Among::new("mma", -1, 1),
    Among::new("imma", 1, -1),
    Among::new("mpa", -1, 1),
    Among::new("impa", 3, -1),
    Among::new("mmi", -1, 1),
    Among::new("immi", 5, -1),
    Among::new("mpi", -1, 1),
    Among::new("impi", 7, -1),
    Among::new("ejä", -1, -1),
    Among::new("mmä", -1, 1),
    Among::new("immä", 10, -1),
    Among::new("mpä", -1, 1),
    Among::new("impä", 12, -1),
];

const A_8: &[Among] = &[Among::new("i", -1, -1), Among::new("j", -1, -1)];

const A_9: &[Among] = &[Among::new("mma", -1, 1), Among::new("imma", 0, -1)];

const G_AEI: &[u8] = &[17, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8];

const G_C: &[u8] = &[119, 223, 119, 1];

const G_V1: &[u8] = &[17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 32];

const G_V2: &[u8] = &[17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 32];

const G_PARTICLE_END: &[u8] = &[17, 97, 24, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 32];

/// The Snowball Finnish stemmer, Lucene's
/// `org.tartarus.snowball.ext.FinnishStemmer`.
#[derive(Clone, Debug)]
pub struct FinnishStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    b_ending_removed: bool,
}

impl FinnishStemmer {
    /// Creates the stemmer, as `new FinnishStemmer()`.
    pub fn new() -> Self {
        FinnishStemmer {
            program: Program::new(),
            i_p2: 0,
            i_p1: 0,
            b_ending_removed: false,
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
        self.r_mark_regions();
        self.program.set_cursor(v_1);
        self.b_ending_removed = false;
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_particle_etc();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_possessive();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_case_ending();
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_other_endings();
        self.program.set_cursor(self.program.limit() - v_5);
        'lab0: {
            'lab1: {
                if !self.b_ending_removed {
                    break 'lab1;
                }
                #[allow(unused_mut)]
                let mut v_6: isize = self.program.limit() - self.program.cursor();
                self.r_i_plural();
                self.program.set_cursor(self.program.limit() - v_6);
                break 'lab0;
            }
            #[allow(unused_mut)]
            let mut v_7: isize = self.program.limit() - self.program.cursor();
            self.r_t_plural();
            self.program.set_cursor(self.program.limit() - v_7);
        }
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.limit() - self.program.cursor();
        self.r_tidy();
        self.program.set_cursor(self.program.limit() - v_8);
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

    /// Lucene's `r_LONG`.
    fn r_long(&mut self) -> bool {
        r_long(&mut self.program)
    }

    /// Lucene's `r_R2`.
    fn r_r2(&mut self) -> bool {
        return self.i_p2 <= self.program.cursor();
    }

    /// Lucene's `r_case_ending`.
    fn r_case_ending(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_6);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                if !(self.program.eq_s_b("a")) {
                    return false;
                }
            }
            2 => {
                if !(self.program.eq_s_b("e")) {
                    return false;
                }
            }
            3 => {
                if !(self.program.eq_s_b("i")) {
                    return false;
                }
            }
            4 => {
                if !(self.program.eq_s_b("o")) {
                    return false;
                }
            }
            5 => {
                if !(self.program.eq_s_b("ä")) {
                    return false;
                }
            }
            6 => {
                if !(self.program.eq_s_b("ö")) {
                    return false;
                }
            }
            7 => {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        #[allow(unused_mut)]
                        let mut v_4: isize = self.program.limit() - self.program.cursor();
                        'lab2: {
                            if !self.r_long() {
                                break 'lab2;
                            }
                            break 'lab1;
                        }
                        self.program.set_cursor(self.program.limit() - v_4);
                        if !(self.program.eq_s_b("ie")) {
                            self.program.set_cursor(self.program.limit() - v_2);
                            break 'lab0;
                        }
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                    if self.program.cursor() <= self.program.limit_backward() {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab0;
                    }
                    self.program.dec_cursor();
                    self.program.set_bra();
                }
            }
            8 => {
                if !(self.program.in_grouping_b(G_V1, 97, 246)) {
                    return false;
                }
                if !(self.program.in_grouping_b(G_C, 98, 122)) {
                    return false;
                }
            }
            _ => {}
        }
        self.program.slice_del();
        self.b_ending_removed = true;
        return true;
    }

    /// Lucene's `r_i_plural`.
    fn r_i_plural(&mut self) -> bool {
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        if self.program.find_among_b(A_8) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.i_p1 = self.program.limit();
        self.i_p2 = self.program.limit();
        if !self.program.go_out_grouping(G_V1, 97, 246) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_V1, 97, 246) {
            return false;
        }
        self.program.inc_cursor();
        self.i_p1 = self.program.cursor();
        if !self.program.go_out_grouping(G_V1, 97, 246) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_V1, 97, 246) {
            return false;
        }
        self.program.inc_cursor();
        self.i_p2 = self.program.cursor();
        return true;
    }

    /// Lucene's `r_other_endings`.
    fn r_other_endings(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p2 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p2);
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
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    if !(self.program.eq_s_b("po")) {
                        break 'lab0;
                    }
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_2);
            }
            _ => {}
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_particle_etc`.
    fn r_particle_etc(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_0);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                if !(self.program.in_grouping_b(G_PARTICLE_END, 97, 246)) {
                    return false;
                }
            }
            2 => {
                if !self.r_r2() {
                    return false;
                }
            }
            _ => {}
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_possessive`.
    fn r_possessive(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_4);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if !(self.program.eq_s_b("k")) {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_del();
                self.program.set_ket();
                if !(self.program.eq_s_b("kse")) {
                    return false;
                }
                self.program.set_bra();
                self.program.slice_from("ksi");
            }
            3 => {
                self.program.slice_del();
            }
            4 => {
                if self.program.find_among_b(A_1) == 0 {
                    return false;
                }
                self.program.slice_del();
            }
            5 => {
                if self.program.find_among_b(A_2) == 0 {
                    return false;
                }
                self.program.slice_del();
            }
            6 => {
                if self.program.find_among_b(A_3) == 0 {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_t_plural`.
    fn r_t_plural(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        if !(self.program.eq_s_b("t")) {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        if !(self.program.in_grouping_b(G_V1, 97, 246)) {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_cursor(self.program.limit() - v_2);
        self.program.slice_del();
        self.program.set_limit_backward(v_1);
        if self.program.cursor() < self.i_p2 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p2);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_9);
        if among_var == 0 {
            self.program.set_limit_backward(v_3);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_3);
        match among_var {
            1 => {
                #[allow(unused_mut)]
                let mut v_4: isize = self.program.limit() - self.program.cursor();
                'lab0: {
                    if !(self.program.eq_s_b("po")) {
                        break 'lab0;
                    }
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_4);
            }
            _ => {}
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_tidy`.
    fn r_tidy(&mut self) -> bool {
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_3: isize = self.program.limit() - self.program.cursor();
            if !self.r_long() {
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_3);
            self.program.set_ket();
            if self.program.cursor() <= self.program.limit_backward() {
                break 'lab0;
            }
            self.program.dec_cursor();
            self.program.set_bra();
            self.program.slice_del();
        }
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        'lab1: {
            self.program.set_ket();
            if !(self.program.in_grouping_b(G_AEI, 97, 228)) {
                break 'lab1;
            }
            self.program.set_bra();
            if !(self.program.in_grouping_b(G_C, 98, 122)) {
                break 'lab1;
            }
            self.program.slice_del();
        }
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        'lab2: {
            self.program.set_ket();
            if !(self.program.eq_s_b("j")) {
                break 'lab2;
            }
            self.program.set_bra();
            'lab3: {
                #[allow(unused_mut)]
                let mut v_6: isize = self.program.limit() - self.program.cursor();
                'lab4: {
                    if !(self.program.eq_s_b("o")) {
                        break 'lab4;
                    }
                    break 'lab3;
                }
                self.program.set_cursor(self.program.limit() - v_6);
                if !(self.program.eq_s_b("u")) {
                    break 'lab2;
                }
            }
            self.program.slice_del();
        }
        self.program.set_cursor(self.program.limit() - v_5);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        'lab5: {
            self.program.set_ket();
            if !(self.program.eq_s_b("o")) {
                break 'lab5;
            }
            self.program.set_bra();
            if !(self.program.eq_s_b("j")) {
                break 'lab5;
            }
            self.program.slice_del();
        }
        self.program.set_cursor(self.program.limit() - v_7);
        self.program.set_limit_backward(v_1);
        if !self.program.go_in_grouping_b(G_V1, 97, 246) {
            return false;
        }
        self.program.set_ket();
        if !(self.program.in_grouping_b(G_C, 98, 122)) {
            return false;
        }
        self.program.set_bra();
        let s_x = self.program.slice_chars();
        if !(self.program.eq_s_b_chars(&s_x)) {
            return false;
        }
        self.program.slice_del();
        return true;
    }
}

impl Default for FinnishStemmer {
    fn default() -> Self {
        FinnishStemmer::new()
    }
}

/// Lucene's `r_LONG`, used as an `Among` callback.
fn r_long(program: &mut Program) -> bool {
    return program.find_among_b(A_5) != 0;
}

/// Lucene's `r_VI`, used as an `Among` callback.
fn r_vi(program: &mut Program) -> bool {
    if !(program.eq_s_b("i")) {
        return false;
    }
    return program.in_grouping_b(G_V2, 97, 246);
}
