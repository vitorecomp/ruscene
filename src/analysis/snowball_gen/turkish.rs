//! The Snowball Turkish stemmer, Lucene's
//! `org.tartarus.snowball.ext.TurkishStemmer`.
//!
//! Generated from Lucene's `TurkishStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::turkish`. The `Among`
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
    Among::new("m", -1, -1),
    Among::new("n", -1, -1),
    Among::new("miz", -1, -1),
    Among::new("niz", -1, -1),
    Among::new("muz", -1, -1),
    Among::new("nuz", -1, -1),
    Among::new("müz", -1, -1),
    Among::new("nüz", -1, -1),
    Among::new("mız", -1, -1),
    Among::new("nız", -1, -1),
];

const A_1: &[Among] = &[Among::new("leri", -1, -1), Among::new("ları", -1, -1)];

const A_2: &[Among] = &[
    Among::new("ni", -1, -1),
    Among::new("nu", -1, -1),
    Among::new("nü", -1, -1),
    Among::new("nı", -1, -1),
];

const A_3: &[Among] = &[
    Among::new("in", -1, -1),
    Among::new("un", -1, -1),
    Among::new("ün", -1, -1),
    Among::new("ın", -1, -1),
];

const A_4: &[Among] = &[Among::new("a", -1, -1), Among::new("e", -1, -1)];

const A_5: &[Among] = &[Among::new("na", -1, -1), Among::new("ne", -1, -1)];

const A_6: &[Among] = &[
    Among::new("da", -1, -1),
    Among::new("ta", -1, -1),
    Among::new("de", -1, -1),
    Among::new("te", -1, -1),
];

const A_7: &[Among] = &[Among::new("nda", -1, -1), Among::new("nde", -1, -1)];

const A_8: &[Among] = &[
    Among::new("dan", -1, -1),
    Among::new("tan", -1, -1),
    Among::new("den", -1, -1),
    Among::new("ten", -1, -1),
];

const A_9: &[Among] = &[Among::new("ndan", -1, -1), Among::new("nden", -1, -1)];

const A_10: &[Among] = &[Among::new("la", -1, -1), Among::new("le", -1, -1)];

const A_11: &[Among] = &[Among::new("ca", -1, -1), Among::new("ce", -1, -1)];

const A_12: &[Among] = &[
    Among::new("im", -1, -1),
    Among::new("um", -1, -1),
    Among::new("üm", -1, -1),
    Among::new("ım", -1, -1),
];

const A_13: &[Among] = &[
    Among::new("sin", -1, -1),
    Among::new("sun", -1, -1),
    Among::new("sün", -1, -1),
    Among::new("sın", -1, -1),
];

const A_14: &[Among] = &[
    Among::new("iz", -1, -1),
    Among::new("uz", -1, -1),
    Among::new("üz", -1, -1),
    Among::new("ız", -1, -1),
];

const A_15: &[Among] = &[
    Among::new("siniz", -1, -1),
    Among::new("sunuz", -1, -1),
    Among::new("sünüz", -1, -1),
    Among::new("sınız", -1, -1),
];

const A_16: &[Among] = &[Among::new("lar", -1, -1), Among::new("ler", -1, -1)];

const A_17: &[Among] = &[
    Among::new("niz", -1, -1),
    Among::new("nuz", -1, -1),
    Among::new("nüz", -1, -1),
    Among::new("nız", -1, -1),
];

const A_18: &[Among] = &[
    Among::new("dir", -1, -1),
    Among::new("tir", -1, -1),
    Among::new("dur", -1, -1),
    Among::new("tur", -1, -1),
    Among::new("dür", -1, -1),
    Among::new("tür", -1, -1),
    Among::new("dır", -1, -1),
    Among::new("tır", -1, -1),
];

const A_19: &[Among] = &[Among::new("casına", -1, -1), Among::new("cesine", -1, -1)];

const A_20: &[Among] = &[
    Among::new("di", -1, -1),
    Among::new("ti", -1, -1),
    Among::new("dik", -1, -1),
    Among::new("tik", -1, -1),
    Among::new("duk", -1, -1),
    Among::new("tuk", -1, -1),
    Among::new("dük", -1, -1),
    Among::new("tük", -1, -1),
    Among::new("dık", -1, -1),
    Among::new("tık", -1, -1),
    Among::new("dim", -1, -1),
    Among::new("tim", -1, -1),
    Among::new("dum", -1, -1),
    Among::new("tum", -1, -1),
    Among::new("düm", -1, -1),
    Among::new("tüm", -1, -1),
    Among::new("dım", -1, -1),
    Among::new("tım", -1, -1),
    Among::new("din", -1, -1),
    Among::new("tin", -1, -1),
    Among::new("dun", -1, -1),
    Among::new("tun", -1, -1),
    Among::new("dün", -1, -1),
    Among::new("tün", -1, -1),
    Among::new("dın", -1, -1),
    Among::new("tın", -1, -1),
    Among::new("du", -1, -1),
    Among::new("tu", -1, -1),
    Among::new("dü", -1, -1),
    Among::new("tü", -1, -1),
    Among::new("dı", -1, -1),
    Among::new("tı", -1, -1),
];

const A_21: &[Among] = &[
    Among::new("sa", -1, -1),
    Among::new("se", -1, -1),
    Among::new("sak", -1, -1),
    Among::new("sek", -1, -1),
    Among::new("sam", -1, -1),
    Among::new("sem", -1, -1),
    Among::new("san", -1, -1),
    Among::new("sen", -1, -1),
];

const A_22: &[Among] = &[
    Among::new("miş", -1, -1),
    Among::new("muş", -1, -1),
    Among::new("müş", -1, -1),
    Among::new("mış", -1, -1),
];

const A_23: &[Among] = &[
    Among::new("b", -1, 1),
    Among::new("c", -1, 2),
    Among::new("d", -1, 3),
    Among::new("ğ", -1, 4),
];

const G_VOWEL: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 8, 0, 0, 0, 0, 0, 0, 1,
];

const G_U: &[u8] = &[
    1, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 1,
];

const G_VOWEL1: &[u8] = &[
    1, 64, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
];

const G_VOWEL2: &[u8] = &[17, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 130];

const G_VOWEL3: &[u8] = &[
    1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
];

const G_VOWEL4: &[u8] = &[17];

const G_VOWEL5: &[u8] = &[65];

const G_VOWEL6: &[u8] = &[65];

/// The Snowball Turkish stemmer, Lucene's
/// `org.tartarus.snowball.ext.TurkishStemmer`.
#[derive(Clone, Debug)]
pub struct TurkishStemmer {
    program: Program,
    b_continue_stemming_noun_suffixes: bool,
}

impl TurkishStemmer {
    /// Creates the stemmer, as `new TurkishStemmer()`.
    pub fn new() -> Self {
        TurkishStemmer {
            program: Program::new(),
            b_continue_stemming_noun_suffixes: false,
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
        self.r_remove_proper_noun_suffix();
        if !self.r_more_than_one_syllable_word() {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.r_stem_nominal_verb_suffixes();
        self.program.set_cursor(self.program.limit() - v_1);
        if !self.b_continue_stemming_noun_suffixes {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_stem_noun_suffixes();
        self.program.set_cursor(self.program.limit() - v_2);
        self.program.set_cursor(self.program.limit_backward());
        return self.r_postlude();
    }

    /// Loads `term`, stems it, and returns the stem, as `SnowballFilter` does.
    pub fn stem_str(term: &str) -> String {
        let mut stemmer = Self::new();
        stemmer.set_current(term);
        stemmer.stem();
        stemmer.get_current()
    }

    /// Lucene's `r_append_U_to_stems_ending_with_d_or_g`.
    fn r_append_u_to_stems_ending_with_d_or_g(&mut self) -> bool {
        self.program.set_ket();
        self.program.set_bra();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.eq_s_b("d")) {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            if !(self.program.eq_s_b("g")) {
                return false;
            }
        }
        if !self.program.go_out_grouping_b(G_VOWEL, 97, 305) {
            return false;
        }
        'lab2: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab3: {
                'lab4: {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    'lab5: {
                        if !(self.program.eq_s_b("a")) {
                            break 'lab5;
                        }
                        break 'lab4;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                    if !(self.program.eq_s_b("ı")) {
                        break 'lab3;
                    }
                }
                self.program.slice_from("ı");
                break 'lab2;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab6: {
                'lab7: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    'lab8: {
                        if !(self.program.eq_s_b("e")) {
                            break 'lab8;
                        }
                        break 'lab7;
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                    if !(self.program.eq_s_b("i")) {
                        break 'lab6;
                    }
                }
                self.program.slice_from("i");
                break 'lab2;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab9: {
                'lab10: {
                    #[allow(unused_mut)]
                    let mut v_5: isize = self.program.limit() - self.program.cursor();
                    'lab11: {
                        if !(self.program.eq_s_b("o")) {
                            break 'lab11;
                        }
                        break 'lab10;
                    }
                    self.program.set_cursor(self.program.limit() - v_5);
                    if !(self.program.eq_s_b("u")) {
                        break 'lab9;
                    }
                }
                self.program.slice_from("u");
                break 'lab2;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab12: {
                #[allow(unused_mut)]
                let mut v_6: isize = self.program.limit() - self.program.cursor();
                'lab13: {
                    if !(self.program.eq_s_b("ö")) {
                        break 'lab13;
                    }
                    break 'lab12;
                }
                self.program.set_cursor(self.program.limit() - v_6);
                if !(self.program.eq_s_b("ü")) {
                    return false;
                }
            }
            self.program.slice_from("ü");
        }
        return true;
    }

    /// Lucene's `r_check_vowel_harmony`.
    fn r_check_vowel_harmony(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        if !self.program.go_out_grouping_b(G_VOWEL, 97, 305) {
            return false;
        }
        'lab0: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.eq_s_b("a")) {
                    break 'lab1;
                }
                if !self.program.go_out_grouping_b(G_VOWEL1, 97, 305) {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab2: {
                if !(self.program.eq_s_b("e")) {
                    break 'lab2;
                }
                if !self.program.go_out_grouping_b(G_VOWEL2, 101, 252) {
                    break 'lab2;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab3: {
                if !(self.program.eq_s_b("ı")) {
                    break 'lab3;
                }
                if !self.program.go_out_grouping_b(G_VOWEL3, 97, 305) {
                    break 'lab3;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab4: {
                if !(self.program.eq_s_b("i")) {
                    break 'lab4;
                }
                if !self.program.go_out_grouping_b(G_VOWEL4, 101, 105) {
                    break 'lab4;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab5: {
                if !(self.program.eq_s_b("o")) {
                    break 'lab5;
                }
                if !self.program.go_out_grouping_b(G_VOWEL5, 111, 117) {
                    break 'lab5;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab6: {
                if !(self.program.eq_s_b("ö")) {
                    break 'lab6;
                }
                if !self.program.go_out_grouping_b(G_VOWEL6, 246, 252) {
                    break 'lab6;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab7: {
                if !(self.program.eq_s_b("u")) {
                    break 'lab7;
                }
                if !self.program.go_out_grouping_b(G_VOWEL5, 111, 117) {
                    break 'lab7;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            if !(self.program.eq_s_b("ü")) {
                return false;
            }
            if !self.program.go_out_grouping_b(G_VOWEL6, 246, 252) {
                return false;
            }
        }
        self.program.set_cursor(self.program.limit() - v_1);
        return true;
    }

    /// Lucene's `r_is_reserved_word`.
    fn r_is_reserved_word(&mut self) -> bool {
        if !(self.program.eq_s_b("ad")) {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            if !(self.program.eq_s_b("soy")) {
                self.program.set_cursor(self.program.limit() - v_1);
                break 'lab0;
            }
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        return true;
    }

    /// Lucene's `r_mark_DA`.
    fn r_mark_da(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_6) != 0;
    }

    /// Lucene's `r_mark_DAn`.
    fn r_mark_dan(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_8) != 0;
    }

    /// Lucene's `r_mark_DUr`.
    fn r_mark_dur(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_18) != 0;
    }

    /// Lucene's `r_mark_cAsInA`.
    fn r_mark_casina(&mut self) -> bool {
        return self.program.find_among_b(A_19) != 0;
    }

    /// Lucene's `r_mark_ki`.
    fn r_mark_ki(&mut self) -> bool {
        return self.program.eq_s_b("ki");
    }

    /// Lucene's `r_mark_lAr`.
    fn r_mark_lar(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_16) != 0;
    }

    /// Lucene's `r_mark_lArI`.
    fn r_mark_lari(&mut self) -> bool {
        return self.program.find_among_b(A_1) != 0;
    }

    /// Lucene's `r_mark_nA`.
    fn r_mark_na(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_5) != 0;
    }

    /// Lucene's `r_mark_nU`.
    fn r_mark_nu(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_2) != 0;
    }

    /// Lucene's `r_mark_nUn`.
    fn r_mark_nun(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_3) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_n_consonant();
    }

    /// Lucene's `r_mark_nUz`.
    fn r_mark_nuz(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_17) != 0;
    }

    /// Lucene's `r_mark_ncA`.
    fn r_mark_nca(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_11) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_n_consonant();
    }

    /// Lucene's `r_mark_ndA`.
    fn r_mark_nda(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_7) != 0;
    }

    /// Lucene's `r_mark_ndAn`.
    fn r_mark_ndan(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_9) != 0;
    }

    /// Lucene's `r_mark_possessives`.
    fn r_mark_possessives(&mut self) -> bool {
        if self.program.find_among_b(A_0) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_u_vowel();
    }

    /// Lucene's `r_mark_sU`.
    fn r_mark_su(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if !(self.program.in_grouping_b(G_U, 105, 305)) {
            return false;
        }
        return self.r_mark_suffix_with_optional_s_consonant();
    }

    /// Lucene's `r_mark_sUn`.
    fn r_mark_sun(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        return self.program.find_among_b(A_13) != 0;
    }

    /// Lucene's `r_mark_sUnUz`.
    fn r_mark_sunuz(&mut self) -> bool {
        return self.program.find_among_b(A_15) != 0;
    }

    /// Lucene's `r_mark_suffix_with_optional_U_vowel`.
    fn r_mark_suffix_with_optional_u_vowel(&mut self) -> bool {
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.in_grouping_b(G_U, 105, 305)) {
                    break 'lab1;
                }
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                if !(self.program.out_grouping_b(G_VOWEL, 97, 305)) {
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !(self.program.in_grouping_b(G_U, 105, 305)) {
                        break 'lab2;
                    }
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_3);
            }
            #[allow(unused_mut)]
            let mut v_4: isize = self.program.limit() - self.program.cursor();
            if self.program.cursor() <= self.program.limit_backward() {
                return false;
            }
            self.program.dec_cursor();
            if !(self.program.out_grouping_b(G_VOWEL, 97, 305)) {
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_4);
        }
        return true;
    }

    /// Lucene's `r_mark_suffix_with_optional_n_consonant`.
    fn r_mark_suffix_with_optional_n_consonant(&mut self) -> bool {
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.eq_s_b("n")) {
                    break 'lab1;
                }
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                if !(self.program.in_grouping_b(G_VOWEL, 97, 305)) {
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !(self.program.eq_s_b("n")) {
                        break 'lab2;
                    }
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_3);
            }
            #[allow(unused_mut)]
            let mut v_4: isize = self.program.limit() - self.program.cursor();
            if self.program.cursor() <= self.program.limit_backward() {
                return false;
            }
            self.program.dec_cursor();
            if !(self.program.in_grouping_b(G_VOWEL, 97, 305)) {
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_4);
        }
        return true;
    }

    /// Lucene's `r_mark_suffix_with_optional_s_consonant`.
    fn r_mark_suffix_with_optional_s_consonant(&mut self) -> bool {
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.eq_s_b("s")) {
                    break 'lab1;
                }
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                if !(self.program.in_grouping_b(G_VOWEL, 97, 305)) {
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !(self.program.eq_s_b("s")) {
                        break 'lab2;
                    }
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_3);
            }
            #[allow(unused_mut)]
            let mut v_4: isize = self.program.limit() - self.program.cursor();
            if self.program.cursor() <= self.program.limit_backward() {
                return false;
            }
            self.program.dec_cursor();
            if !(self.program.in_grouping_b(G_VOWEL, 97, 305)) {
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_4);
        }
        return true;
    }

    /// Lucene's `r_mark_suffix_with_optional_y_consonant`.
    fn r_mark_suffix_with_optional_y_consonant(&mut self) -> bool {
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !(self.program.eq_s_b("y")) {
                    break 'lab1;
                }
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                if !(self.program.in_grouping_b(G_VOWEL, 97, 305)) {
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !(self.program.eq_s_b("y")) {
                        break 'lab2;
                    }
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_3);
            }
            #[allow(unused_mut)]
            let mut v_4: isize = self.program.limit() - self.program.cursor();
            if self.program.cursor() <= self.program.limit_backward() {
                return false;
            }
            self.program.dec_cursor();
            if !(self.program.in_grouping_b(G_VOWEL, 97, 305)) {
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_4);
        }
        return true;
    }

    /// Lucene's `r_mark_yA`.
    fn r_mark_ya(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_4) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_yDU`.
    fn r_mark_ydu(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_20) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_yU`.
    fn r_mark_yu(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if !(self.program.in_grouping_b(G_U, 105, 305)) {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_yUm`.
    fn r_mark_yum(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_12) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_yUz`.
    fn r_mark_yuz(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_14) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_yken`.
    fn r_mark_yken(&mut self) -> bool {
        if !(self.program.eq_s_b("ken")) {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_ylA`.
    fn r_mark_yla(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_10) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_ymUs_`.
    fn r_mark_ymus_(&mut self) -> bool {
        if !self.r_check_vowel_harmony() {
            return false;
        }
        if self.program.find_among_b(A_22) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_mark_ysA`.
    fn r_mark_ysa(&mut self) -> bool {
        if self.program.find_among_b(A_21) == 0 {
            return false;
        }
        return self.r_mark_suffix_with_optional_y_consonant();
    }

    /// Lucene's `r_more_than_one_syllable_word`.
    fn r_more_than_one_syllable_word(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        #[allow(unused_mut)]
        let mut v_2: isize = 2;
        '__loop1: while v_2 > 0 {
            if !self.program.go_out_grouping(G_VOWEL, 97, 305) {
                return false;
            }
            self.program.inc_cursor();
            v_2 -= 1;
        }
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_post_process_last_consonants`.
    fn r_post_process_last_consonants(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_23);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("p");
            }
            2 => {
                self.program.slice_from("ç");
            }
            3 => {
                self.program.slice_from("t");
            }
            4 => {
                self.program.slice_from("k");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_postlude`.
    fn r_postlude(&mut self) -> bool {
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if !self.r_is_reserved_word() {
                    break 'lab0;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_1);
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_append_u_to_stems_ending_with_d_or_g();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_post_process_last_consonants();
        self.program.set_cursor(self.program.limit() - v_3);
        self.program.set_cursor(self.program.limit_backward());
        return true;
    }

    /// Lucene's `r_remove_proper_noun_suffix`.
    fn r_remove_proper_noun_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            self.program.set_bra();
            'golab1: loop {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab2: {
                    {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab3: {
                            if !(self.program.eq_s("'")) {
                                break 'lab3;
                            }
                            break 'lab2;
                        }
                        self.program.set_cursor(v_3);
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
            self.program.set_ket();
            self.program.slice_del();
        }
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.cursor();
        'lab4: {
            {
                #[allow(unused_mut)]
                let mut c: isize = self.program.cursor() + 2;
                if c > self.program.limit() {
                    break 'lab4;
                }
                self.program.set_cursor(c);
            }
            'golab5: loop {
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.cursor();
                'lab6: {
                    if !(self.program.eq_s("'")) {
                        break 'lab6;
                    }
                    self.program.set_cursor(v_5);
                    break 'golab5;
                }
                self.program.set_cursor(v_5);
                if self.program.cursor() >= self.program.limit() {
                    break 'lab4;
                }
                self.program.inc_cursor();
            }
            self.program.set_bra();
            self.program.set_cursor(self.program.limit());
            self.program.set_ket();
            self.program.slice_del();
        }
        self.program.set_cursor(v_4);
        return true;
    }

    /// Lucene's `r_stem_nominal_verb_suffixes`.
    fn r_stem_nominal_verb_suffixes(&mut self) -> bool {
        self.program.set_ket();
        self.b_continue_stemming_noun_suffixes = true;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                'lab2: {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab3: {
                        if !self.r_mark_ymus_() {
                            break 'lab3;
                        }
                        break 'lab2;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    'lab4: {
                        if !self.r_mark_ydu() {
                            break 'lab4;
                        }
                        break 'lab2;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    'lab5: {
                        if !self.r_mark_ysa() {
                            break 'lab5;
                        }
                        break 'lab2;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                    if !self.r_mark_yken() {
                        break 'lab1;
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab6: {
                if !self.r_mark_casina() {
                    break 'lab6;
                }
                'lab7: {
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    'lab8: {
                        if !self.r_mark_sunuz() {
                            break 'lab8;
                        }
                        break 'lab7;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                    'lab9: {
                        if !self.r_mark_lar() {
                            break 'lab9;
                        }
                        break 'lab7;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                    'lab10: {
                        if !self.r_mark_yum() {
                            break 'lab10;
                        }
                        break 'lab7;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                    'lab11: {
                        if !self.r_mark_sun() {
                            break 'lab11;
                        }
                        break 'lab7;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                    'lab12: {
                        if !self.r_mark_yuz() {
                            break 'lab12;
                        }
                        break 'lab7;
                    }
                    self.program.set_cursor(self.program.limit() - v_3);
                }
                if !self.r_mark_ymus_() {
                    break 'lab6;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab13: {
                if !self.r_mark_lar() {
                    break 'lab13;
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_4: isize = self.program.limit() - self.program.cursor();
                'lab14: {
                    self.program.set_ket();
                    'lab15: {
                        #[allow(unused_mut)]
                        let mut v_5: isize = self.program.limit() - self.program.cursor();
                        'lab16: {
                            if !self.r_mark_dur() {
                                break 'lab16;
                            }
                            break 'lab15;
                        }
                        self.program.set_cursor(self.program.limit() - v_5);
                        'lab17: {
                            if !self.r_mark_ydu() {
                                break 'lab17;
                            }
                            break 'lab15;
                        }
                        self.program.set_cursor(self.program.limit() - v_5);
                        'lab18: {
                            if !self.r_mark_ysa() {
                                break 'lab18;
                            }
                            break 'lab15;
                        }
                        self.program.set_cursor(self.program.limit() - v_5);
                        if !self.r_mark_ymus_() {
                            self.program.set_cursor(self.program.limit() - v_4);
                            break 'lab14;
                        }
                    }
                }
                self.b_continue_stemming_noun_suffixes = false;
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab19: {
                if !self.r_mark_nuz() {
                    break 'lab19;
                }
                'lab20: {
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.limit() - self.program.cursor();
                    'lab21: {
                        if !self.r_mark_ydu() {
                            break 'lab21;
                        }
                        break 'lab20;
                    }
                    self.program.set_cursor(self.program.limit() - v_6);
                    if !self.r_mark_ysa() {
                        break 'lab19;
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab22: {
                'lab23: {
                    #[allow(unused_mut)]
                    let mut v_7: isize = self.program.limit() - self.program.cursor();
                    'lab24: {
                        if !self.r_mark_sunuz() {
                            break 'lab24;
                        }
                        break 'lab23;
                    }
                    self.program.set_cursor(self.program.limit() - v_7);
                    'lab25: {
                        if !self.r_mark_yuz() {
                            break 'lab25;
                        }
                        break 'lab23;
                    }
                    self.program.set_cursor(self.program.limit() - v_7);
                    'lab26: {
                        if !self.r_mark_sun() {
                            break 'lab26;
                        }
                        break 'lab23;
                    }
                    self.program.set_cursor(self.program.limit() - v_7);
                    if !self.r_mark_yum() {
                        break 'lab22;
                    }
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_8: isize = self.program.limit() - self.program.cursor();
                'lab27: {
                    self.program.set_ket();
                    if !self.r_mark_ymus_() {
                        self.program.set_cursor(self.program.limit() - v_8);
                        break 'lab27;
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            if !self.r_mark_dur() {
                return false;
            }
            self.program.set_bra();
            self.program.slice_del();
            #[allow(unused_mut)]
            let mut v_9: isize = self.program.limit() - self.program.cursor();
            'lab28: {
                self.program.set_ket();
                'lab29: {
                    #[allow(unused_mut)]
                    let mut v_10: isize = self.program.limit() - self.program.cursor();
                    'lab30: {
                        if !self.r_mark_sunuz() {
                            break 'lab30;
                        }
                        break 'lab29;
                    }
                    self.program.set_cursor(self.program.limit() - v_10);
                    'lab31: {
                        if !self.r_mark_lar() {
                            break 'lab31;
                        }
                        break 'lab29;
                    }
                    self.program.set_cursor(self.program.limit() - v_10);
                    'lab32: {
                        if !self.r_mark_yum() {
                            break 'lab32;
                        }
                        break 'lab29;
                    }
                    self.program.set_cursor(self.program.limit() - v_10);
                    'lab33: {
                        if !self.r_mark_sun() {
                            break 'lab33;
                        }
                        break 'lab29;
                    }
                    self.program.set_cursor(self.program.limit() - v_10);
                    'lab34: {
                        if !self.r_mark_yuz() {
                            break 'lab34;
                        }
                        break 'lab29;
                    }
                    self.program.set_cursor(self.program.limit() - v_10);
                }
                if !self.r_mark_ymus_() {
                    self.program.set_cursor(self.program.limit() - v_9);
                    break 'lab28;
                }
            }
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_stem_noun_suffixes`.
    fn r_stem_noun_suffixes(&mut self) -> bool {
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                if !self.r_mark_lar() {
                    break 'lab1;
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !self.r_stem_suffix_chain_before_ki() {
                        self.program.set_cursor(self.program.limit() - v_2);
                        break 'lab2;
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab3: {
                self.program.set_ket();
                if !self.r_mark_nca() {
                    break 'lab3;
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab4: {
                    'lab5: {
                        #[allow(unused_mut)]
                        let mut v_4: isize = self.program.limit() - self.program.cursor();
                        'lab6: {
                            self.program.set_ket();
                            if !self.r_mark_lari() {
                                break 'lab6;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            break 'lab5;
                        }
                        self.program.set_cursor(self.program.limit() - v_4);
                        'lab7: {
                            self.program.set_ket();
                            'lab8: {
                                #[allow(unused_mut)]
                                let mut v_5: isize = self.program.limit() - self.program.cursor();
                                'lab9: {
                                    if !self.r_mark_possessives() {
                                        break 'lab9;
                                    }
                                    break 'lab8;
                                }
                                self.program.set_cursor(self.program.limit() - v_5);
                                if !self.r_mark_su() {
                                    break 'lab7;
                                }
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            #[allow(unused_mut)]
                            let mut v_6: isize = self.program.limit() - self.program.cursor();
                            'lab10: {
                                self.program.set_ket();
                                if !self.r_mark_lar() {
                                    self.program.set_cursor(self.program.limit() - v_6);
                                    break 'lab10;
                                }
                                self.program.set_bra();
                                self.program.slice_del();
                                if !self.r_stem_suffix_chain_before_ki() {
                                    self.program.set_cursor(self.program.limit() - v_6);
                                    break 'lab10;
                                }
                            }
                            break 'lab5;
                        }
                        self.program.set_cursor(self.program.limit() - v_4);
                        self.program.set_ket();
                        if !self.r_mark_lar() {
                            self.program.set_cursor(self.program.limit() - v_3);
                            break 'lab4;
                        }
                        self.program.set_bra();
                        self.program.slice_del();
                        if !self.r_stem_suffix_chain_before_ki() {
                            self.program.set_cursor(self.program.limit() - v_3);
                            break 'lab4;
                        }
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab11: {
                self.program.set_ket();
                'lab12: {
                    #[allow(unused_mut)]
                    let mut v_7: isize = self.program.limit() - self.program.cursor();
                    'lab13: {
                        if !self.r_mark_nda() {
                            break 'lab13;
                        }
                        break 'lab12;
                    }
                    self.program.set_cursor(self.program.limit() - v_7);
                    if !self.r_mark_na() {
                        break 'lab11;
                    }
                }
                'lab14: {
                    #[allow(unused_mut)]
                    let mut v_8: isize = self.program.limit() - self.program.cursor();
                    'lab15: {
                        if !self.r_mark_lari() {
                            break 'lab15;
                        }
                        self.program.set_bra();
                        self.program.slice_del();
                        break 'lab14;
                    }
                    self.program.set_cursor(self.program.limit() - v_8);
                    'lab16: {
                        if !self.r_mark_su() {
                            break 'lab16;
                        }
                        self.program.set_bra();
                        self.program.slice_del();
                        #[allow(unused_mut)]
                        let mut v_9: isize = self.program.limit() - self.program.cursor();
                        'lab17: {
                            self.program.set_ket();
                            if !self.r_mark_lar() {
                                self.program.set_cursor(self.program.limit() - v_9);
                                break 'lab17;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            if !self.r_stem_suffix_chain_before_ki() {
                                self.program.set_cursor(self.program.limit() - v_9);
                                break 'lab17;
                            }
                        }
                        break 'lab14;
                    }
                    self.program.set_cursor(self.program.limit() - v_8);
                    if !self.r_stem_suffix_chain_before_ki() {
                        break 'lab11;
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab18: {
                self.program.set_ket();
                'lab19: {
                    #[allow(unused_mut)]
                    let mut v_10: isize = self.program.limit() - self.program.cursor();
                    'lab20: {
                        if !self.r_mark_ndan() {
                            break 'lab20;
                        }
                        break 'lab19;
                    }
                    self.program.set_cursor(self.program.limit() - v_10);
                    if !self.r_mark_nu() {
                        break 'lab18;
                    }
                }
                'lab21: {
                    #[allow(unused_mut)]
                    let mut v_11: isize = self.program.limit() - self.program.cursor();
                    'lab22: {
                        if !self.r_mark_su() {
                            break 'lab22;
                        }
                        self.program.set_bra();
                        self.program.slice_del();
                        #[allow(unused_mut)]
                        let mut v_12: isize = self.program.limit() - self.program.cursor();
                        'lab23: {
                            self.program.set_ket();
                            if !self.r_mark_lar() {
                                self.program.set_cursor(self.program.limit() - v_12);
                                break 'lab23;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            if !self.r_stem_suffix_chain_before_ki() {
                                self.program.set_cursor(self.program.limit() - v_12);
                                break 'lab23;
                            }
                        }
                        break 'lab21;
                    }
                    self.program.set_cursor(self.program.limit() - v_11);
                    if !self.r_mark_lari() {
                        break 'lab18;
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab24: {
                self.program.set_ket();
                if !self.r_mark_dan() {
                    break 'lab24;
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_13: isize = self.program.limit() - self.program.cursor();
                'lab25: {
                    self.program.set_ket();
                    'lab26: {
                        #[allow(unused_mut)]
                        let mut v_14: isize = self.program.limit() - self.program.cursor();
                        'lab27: {
                            if !self.r_mark_possessives() {
                                break 'lab27;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            #[allow(unused_mut)]
                            let mut v_15: isize = self.program.limit() - self.program.cursor();
                            'lab28: {
                                self.program.set_ket();
                                if !self.r_mark_lar() {
                                    self.program.set_cursor(self.program.limit() - v_15);
                                    break 'lab28;
                                }
                                self.program.set_bra();
                                self.program.slice_del();
                                if !self.r_stem_suffix_chain_before_ki() {
                                    self.program.set_cursor(self.program.limit() - v_15);
                                    break 'lab28;
                                }
                            }
                            break 'lab26;
                        }
                        self.program.set_cursor(self.program.limit() - v_14);
                        'lab29: {
                            if !self.r_mark_lar() {
                                break 'lab29;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            #[allow(unused_mut)]
                            let mut v_16: isize = self.program.limit() - self.program.cursor();
                            'lab30: {
                                if !self.r_stem_suffix_chain_before_ki() {
                                    self.program.set_cursor(self.program.limit() - v_16);
                                    break 'lab30;
                                }
                            }
                            break 'lab26;
                        }
                        self.program.set_cursor(self.program.limit() - v_14);
                        if !self.r_stem_suffix_chain_before_ki() {
                            self.program.set_cursor(self.program.limit() - v_13);
                            break 'lab25;
                        }
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab31: {
                self.program.set_ket();
                'lab32: {
                    #[allow(unused_mut)]
                    let mut v_17: isize = self.program.limit() - self.program.cursor();
                    'lab33: {
                        if !self.r_mark_nun() {
                            break 'lab33;
                        }
                        break 'lab32;
                    }
                    self.program.set_cursor(self.program.limit() - v_17);
                    if !self.r_mark_yla() {
                        break 'lab31;
                    }
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_18: isize = self.program.limit() - self.program.cursor();
                'lab34: {
                    'lab35: {
                        #[allow(unused_mut)]
                        let mut v_19: isize = self.program.limit() - self.program.cursor();
                        'lab36: {
                            self.program.set_ket();
                            if !self.r_mark_lar() {
                                break 'lab36;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            if !self.r_stem_suffix_chain_before_ki() {
                                break 'lab36;
                            }
                            break 'lab35;
                        }
                        self.program.set_cursor(self.program.limit() - v_19);
                        'lab37: {
                            self.program.set_ket();
                            'lab38: {
                                #[allow(unused_mut)]
                                let mut v_20: isize = self.program.limit() - self.program.cursor();
                                'lab39: {
                                    if !self.r_mark_possessives() {
                                        break 'lab39;
                                    }
                                    break 'lab38;
                                }
                                self.program.set_cursor(self.program.limit() - v_20);
                                if !self.r_mark_su() {
                                    break 'lab37;
                                }
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            #[allow(unused_mut)]
                            let mut v_21: isize = self.program.limit() - self.program.cursor();
                            'lab40: {
                                self.program.set_ket();
                                if !self.r_mark_lar() {
                                    self.program.set_cursor(self.program.limit() - v_21);
                                    break 'lab40;
                                }
                                self.program.set_bra();
                                self.program.slice_del();
                                if !self.r_stem_suffix_chain_before_ki() {
                                    self.program.set_cursor(self.program.limit() - v_21);
                                    break 'lab40;
                                }
                            }
                            break 'lab35;
                        }
                        self.program.set_cursor(self.program.limit() - v_19);
                        if !self.r_stem_suffix_chain_before_ki() {
                            self.program.set_cursor(self.program.limit() - v_18);
                            break 'lab34;
                        }
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab41: {
                self.program.set_ket();
                if !self.r_mark_lari() {
                    break 'lab41;
                }
                self.program.set_bra();
                self.program.slice_del();
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab42: {
                if !self.r_stem_suffix_chain_before_ki() {
                    break 'lab42;
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab43: {
                self.program.set_ket();
                'lab44: {
                    #[allow(unused_mut)]
                    let mut v_22: isize = self.program.limit() - self.program.cursor();
                    'lab45: {
                        if !self.r_mark_da() {
                            break 'lab45;
                        }
                        break 'lab44;
                    }
                    self.program.set_cursor(self.program.limit() - v_22);
                    'lab46: {
                        if !self.r_mark_yu() {
                            break 'lab46;
                        }
                        break 'lab44;
                    }
                    self.program.set_cursor(self.program.limit() - v_22);
                    if !self.r_mark_ya() {
                        break 'lab43;
                    }
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_23: isize = self.program.limit() - self.program.cursor();
                'lab47: {
                    self.program.set_ket();
                    'lab48: {
                        #[allow(unused_mut)]
                        let mut v_24: isize = self.program.limit() - self.program.cursor();
                        'lab49: {
                            if !self.r_mark_possessives() {
                                break 'lab49;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            #[allow(unused_mut)]
                            let mut v_25: isize = self.program.limit() - self.program.cursor();
                            'lab50: {
                                self.program.set_ket();
                                if !self.r_mark_lar() {
                                    self.program.set_cursor(self.program.limit() - v_25);
                                    break 'lab50;
                                }
                            }
                            break 'lab48;
                        }
                        self.program.set_cursor(self.program.limit() - v_24);
                        if !self.r_mark_lar() {
                            self.program.set_cursor(self.program.limit() - v_23);
                            break 'lab47;
                        }
                    }
                    self.program.set_bra();
                    self.program.slice_del();
                    self.program.set_ket();
                    if !self.r_stem_suffix_chain_before_ki() {
                        self.program.set_cursor(self.program.limit() - v_23);
                        break 'lab47;
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            'lab51: {
                #[allow(unused_mut)]
                let mut v_26: isize = self.program.limit() - self.program.cursor();
                'lab52: {
                    if !self.r_mark_possessives() {
                        break 'lab52;
                    }
                    break 'lab51;
                }
                self.program.set_cursor(self.program.limit() - v_26);
                if !self.r_mark_su() {
                    return false;
                }
            }
            self.program.set_bra();
            self.program.slice_del();
            #[allow(unused_mut)]
            let mut v_27: isize = self.program.limit() - self.program.cursor();
            'lab53: {
                self.program.set_ket();
                if !self.r_mark_lar() {
                    self.program.set_cursor(self.program.limit() - v_27);
                    break 'lab53;
                }
                self.program.set_bra();
                self.program.slice_del();
                if !self.r_stem_suffix_chain_before_ki() {
                    self.program.set_cursor(self.program.limit() - v_27);
                    break 'lab53;
                }
            }
        }
        return true;
    }

    /// Lucene's `r_stem_suffix_chain_before_ki`.
    fn r_stem_suffix_chain_before_ki(&mut self) -> bool {
        self.program.set_ket();
        if !self.r_mark_ki() {
            return false;
        }
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !self.r_mark_da() {
                    break 'lab1;
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    self.program.set_ket();
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.limit() - self.program.cursor();
                        'lab4: {
                            if !self.r_mark_lar() {
                                break 'lab4;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            #[allow(unused_mut)]
                            let mut v_4: isize = self.program.limit() - self.program.cursor();
                            'lab5: {
                                if !self.r_stem_suffix_chain_before_ki() {
                                    self.program.set_cursor(self.program.limit() - v_4);
                                    break 'lab5;
                                }
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_3);
                        if !self.r_mark_possessives() {
                            self.program.set_cursor(self.program.limit() - v_2);
                            break 'lab2;
                        }
                        self.program.set_bra();
                        self.program.slice_del();
                        #[allow(unused_mut)]
                        let mut v_5: isize = self.program.limit() - self.program.cursor();
                        'lab6: {
                            self.program.set_ket();
                            if !self.r_mark_lar() {
                                self.program.set_cursor(self.program.limit() - v_5);
                                break 'lab6;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            if !self.r_stem_suffix_chain_before_ki() {
                                self.program.set_cursor(self.program.limit() - v_5);
                                break 'lab6;
                            }
                        }
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab7: {
                if !self.r_mark_nun() {
                    break 'lab7;
                }
                self.program.set_bra();
                self.program.slice_del();
                #[allow(unused_mut)]
                let mut v_6: isize = self.program.limit() - self.program.cursor();
                'lab8: {
                    self.program.set_ket();
                    'lab9: {
                        #[allow(unused_mut)]
                        let mut v_7: isize = self.program.limit() - self.program.cursor();
                        'lab10: {
                            if !self.r_mark_lari() {
                                break 'lab10;
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            break 'lab9;
                        }
                        self.program.set_cursor(self.program.limit() - v_7);
                        'lab11: {
                            self.program.set_ket();
                            'lab12: {
                                #[allow(unused_mut)]
                                let mut v_8: isize = self.program.limit() - self.program.cursor();
                                'lab13: {
                                    if !self.r_mark_possessives() {
                                        break 'lab13;
                                    }
                                    break 'lab12;
                                }
                                self.program.set_cursor(self.program.limit() - v_8);
                                if !self.r_mark_su() {
                                    break 'lab11;
                                }
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            #[allow(unused_mut)]
                            let mut v_9: isize = self.program.limit() - self.program.cursor();
                            'lab14: {
                                self.program.set_ket();
                                if !self.r_mark_lar() {
                                    self.program.set_cursor(self.program.limit() - v_9);
                                    break 'lab14;
                                }
                                self.program.set_bra();
                                self.program.slice_del();
                                if !self.r_stem_suffix_chain_before_ki() {
                                    self.program.set_cursor(self.program.limit() - v_9);
                                    break 'lab14;
                                }
                            }
                            break 'lab9;
                        }
                        self.program.set_cursor(self.program.limit() - v_7);
                        if !self.r_stem_suffix_chain_before_ki() {
                            self.program.set_cursor(self.program.limit() - v_6);
                            break 'lab8;
                        }
                    }
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            if !self.r_mark_nda() {
                return false;
            }
            'lab15: {
                #[allow(unused_mut)]
                let mut v_10: isize = self.program.limit() - self.program.cursor();
                'lab16: {
                    if !self.r_mark_lari() {
                        break 'lab16;
                    }
                    self.program.set_bra();
                    self.program.slice_del();
                    break 'lab15;
                }
                self.program.set_cursor(self.program.limit() - v_10);
                'lab17: {
                    if !self.r_mark_su() {
                        break 'lab17;
                    }
                    self.program.set_bra();
                    self.program.slice_del();
                    #[allow(unused_mut)]
                    let mut v_11: isize = self.program.limit() - self.program.cursor();
                    'lab18: {
                        self.program.set_ket();
                        if !self.r_mark_lar() {
                            self.program.set_cursor(self.program.limit() - v_11);
                            break 'lab18;
                        }
                        self.program.set_bra();
                        self.program.slice_del();
                        if !self.r_stem_suffix_chain_before_ki() {
                            self.program.set_cursor(self.program.limit() - v_11);
                            break 'lab18;
                        }
                    }
                    break 'lab15;
                }
                self.program.set_cursor(self.program.limit() - v_10);
                if !self.r_stem_suffix_chain_before_ki() {
                    return false;
                }
            }
        }
        return true;
    }
}

impl Default for TurkishStemmer {
    fn default() -> Self {
        TurkishStemmer::new()
    }
}
