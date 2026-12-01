//! The Snowball Tamil stemmer, Lucene's
//! `org.tartarus.snowball.ext.TamilStemmer`.
//!
//! Generated from Lucene's `TamilStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::tamil`. The `Among`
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
    Among::new("வு", -1, 3),
    Among::new("வூ", -1, 4),
    Among::new("வொ", -1, 2),
    Among::new("வோ", -1, 1),
];

const A_1: &[Among] = &[
    Among::new("க", -1, -1),
    Among::new("ங", -1, -1),
    Among::new("ச", -1, -1),
    Among::new("ஞ", -1, -1),
    Among::new("த", -1, -1),
    Among::new("ந", -1, -1),
    Among::new("ப", -1, -1),
    Among::new("ம", -1, -1),
    Among::new("ய", -1, -1),
    Among::new("வ", -1, -1),
];

const A_2: &[Among] = &[
    Among::new("ி", -1, -1),
    Among::new("ீ", -1, -1),
    Among::new("ை", -1, -1),
];

const A_3: &[Among] = &[
    Among::new("ா", -1, -1),
    Among::new("ி", -1, -1),
    Among::new("ீ", -1, -1),
    Among::new("ு", -1, -1),
    Among::new("ூ", -1, -1),
    Among::new("ெ", -1, -1),
    Among::new("ே", -1, -1),
    Among::new("ை", -1, -1),
];

const A_4: &[Among] = &[
    Among::new("", -1, 2),
    Among::new("ை", 0, 1),
    Among::new("்", 0, 1),
];

const A_5: &[Among] = &[
    Among::new("ந்த", -1, 1),
    Among::new("ய", -1, 1),
    Among::new("வ", -1, 1),
    Among::new("னு", -1, 8),
    Among::new("ுக்", -1, 7),
    Among::new("ுக்க்", -1, 7),
    Among::new("ட்க்", -1, 3),
    Among::new("ற்க்", -1, 4),
    Among::new("ங்", -1, 9),
    Among::new("ட்ட்", -1, 5),
    Among::new("த்த்", -1, 6),
    Among::new("ந்த்", -1, 1),
    Among::new("ந்", -1, 1),
    Among::new("ட்ப்", -1, 3),
    Among::new("ய்", -1, 2),
    Among::new("ன்ற்", -1, 4),
    Among::new("வ்", -1, 1),
];

const A_6: &[Among] = &[
    Among::new("க", -1, -1),
    Among::new("ச", -1, -1),
    Among::new("ட", -1, -1),
    Among::new("த", -1, -1),
    Among::new("ப", -1, -1),
    Among::new("ற", -1, -1),
];

const A_7: &[Among] = &[
    Among::new("க", -1, -1),
    Among::new("ச", -1, -1),
    Among::new("ட", -1, -1),
    Among::new("த", -1, -1),
    Among::new("ப", -1, -1),
    Among::new("ற", -1, -1),
];

const A_8: &[Among] = &[
    Among::new("ஞ", -1, -1),
    Among::new("ண", -1, -1),
    Among::new("ந", -1, -1),
    Among::new("ன", -1, -1),
    Among::new("ம", -1, -1),
    Among::new("ய", -1, -1),
    Among::new("ர", -1, -1),
    Among::new("ல", -1, -1),
    Among::new("ள", -1, -1),
    Among::new("ழ", -1, -1),
    Among::new("வ", -1, -1),
];

const A_9: &[Among] = &[
    Among::new("ா", -1, -1),
    Among::new("ி", -1, -1),
    Among::new("ீ", -1, -1),
    Among::new("ு", -1, -1),
    Among::new("ூ", -1, -1),
    Among::new("ெ", -1, -1),
    Among::new("ே", -1, -1),
    Among::new("ை", -1, -1),
    Among::new("்", -1, -1),
];

const A_10: &[Among] = &[
    Among::new("அ", -1, -1),
    Among::new("இ", -1, -1),
    Among::new("உ", -1, -1),
];

const A_11: &[Among] = &[
    Among::new("க", -1, -1),
    Among::new("ங", -1, -1),
    Among::new("ச", -1, -1),
    Among::new("ஞ", -1, -1),
    Among::new("த", -1, -1),
    Among::new("ந", -1, -1),
    Among::new("ப", -1, -1),
    Among::new("ம", -1, -1),
    Among::new("ய", -1, -1),
    Among::new("வ", -1, -1),
];

const A_12: &[Among] = &[
    Among::new("க", -1, -1),
    Among::new("ச", -1, -1),
    Among::new("ட", -1, -1),
    Among::new("த", -1, -1),
    Among::new("ப", -1, -1),
    Among::new("ற", -1, -1),
];

const A_13: &[Among] = &[
    Among::new("கள்", -1, 4),
    Among::new("ுங்கள்", 0, 1),
    Among::new("ட்கள்", 0, 3),
    Among::new("ற்கள்", 0, 2),
];

const A_14: &[Among] = &[
    Among::new("ா", -1, -1),
    Among::new("ே", -1, -1),
    Among::new("ோ", -1, -1),
];

const A_15: &[Among] = &[Among::new("பி", -1, -1), Among::new("வி", -1, -1)];

const A_16: &[Among] = &[
    Among::new("ா", -1, -1),
    Among::new("ி", -1, -1),
    Among::new("ீ", -1, -1),
    Among::new("ு", -1, -1),
    Among::new("ூ", -1, -1),
    Among::new("ெ", -1, -1),
    Among::new("ே", -1, -1),
    Among::new("ை", -1, -1),
];

const A_17: &[Among] = &[
    Among::new("பட்ட", -1, 3),
    Among::new("பட்டண", -1, 3),
    Among::new("தான", -1, 3),
    Among::new("படிதான", 2, 3),
    Among::new("ென", -1, 1),
    Among::new("ாகிய", -1, 1),
    Among::new("குரிய", -1, 3),
    Among::new("ுடைய", -1, 1),
    Among::new("ல்ல", -1, 2),
    Among::new("ுள்ள", -1, 1),
    Among::new("ாகி", -1, 1),
    Among::new("படி", -1, 3),
    Among::new("ின்றி", -1, 1),
    Among::new("பற்றி", -1, 3),
    Among::new("படு", -1, 3),
    Among::new("விடு", -1, 3),
    Among::new("பட்டு", -1, 3),
    Among::new("விட்டு", -1, 3),
    Among::new("பட்டது", -1, 3),
    Among::new("ென்று", -1, 1),
    Among::new("ுடை", -1, 1),
    Among::new("ில்லை", -1, 1),
    Among::new("ுடன்", -1, 1),
    Among::new("ிடம்", -1, 1),
    Among::new("ெல்லாம்", -1, 3),
    Among::new("ெனும்", -1, 1),
];

const A_18: &[Among] = &[
    Among::new("ா", -1, -1),
    Among::new("ி", -1, -1),
    Among::new("ீ", -1, -1),
    Among::new("ு", -1, -1),
    Among::new("ூ", -1, -1),
    Among::new("ெ", -1, -1),
    Among::new("ே", -1, -1),
    Among::new("ை", -1, -1),
];

const A_19: &[Among] = &[
    Among::new("ா", -1, -1),
    Among::new("ி", -1, -1),
    Among::new("ீ", -1, -1),
    Among::new("ு", -1, -1),
    Among::new("ூ", -1, -1),
    Among::new("ெ", -1, -1),
    Among::new("ே", -1, -1),
    Among::new("ை", -1, -1),
];

const A_20: &[Among] = &[
    Among::new("விட", -1, 2),
    Among::new("ீ", -1, 7),
    Among::new("ொடு", -1, 2),
    Among::new("ோடு", -1, 2),
    Among::new("து", -1, 6),
    Among::new("ிருந்து", 4, 2),
    Among::new("ின்று", -1, 2),
    Among::new("ுடை", -1, 2),
    Among::new("னை", -1, 1),
    Among::new("கண்", -1, 1),
    Among::new("ின்", -1, 3),
    Among::new("முன்", -1, 1),
    Among::new("ிடம்", -1, 4),
    Among::new("ிற்", -1, 2),
    Among::new("மேற்", -1, 1),
    Among::new("ல்", -1, 5),
    Among::new("ாமல்", 15, 2),
    Among::new("ால்", 15, 2),
    Among::new("ில்", 15, 2),
    Among::new("மேல்", 15, 1),
    Among::new("ுள்", -1, 2),
    Among::new("கீழ்", -1, 1),
];

const A_21: &[Among] = &[
    Among::new("க", -1, -1),
    Among::new("ச", -1, -1),
    Among::new("ட", -1, -1),
    Among::new("த", -1, -1),
    Among::new("ப", -1, -1),
    Among::new("ற", -1, -1),
];

const A_22: &[Among] = &[
    Among::new("க", -1, -1),
    Among::new("ச", -1, -1),
    Among::new("ட", -1, -1),
    Among::new("த", -1, -1),
    Among::new("ப", -1, -1),
    Among::new("ற", -1, -1),
];

const A_23: &[Among] = &[
    Among::new("அ", -1, -1),
    Among::new("ஆ", -1, -1),
    Among::new("இ", -1, -1),
    Among::new("ஈ", -1, -1),
    Among::new("உ", -1, -1),
    Among::new("ஊ", -1, -1),
    Among::new("எ", -1, -1),
    Among::new("ஏ", -1, -1),
    Among::new("ஐ", -1, -1),
    Among::new("ஒ", -1, -1),
    Among::new("ஓ", -1, -1),
    Among::new("ஔ", -1, -1),
];

const A_24: &[Among] = &[
    Among::new("ா", -1, -1),
    Among::new("ி", -1, -1),
    Among::new("ீ", -1, -1),
    Among::new("ு", -1, -1),
    Among::new("ூ", -1, -1),
    Among::new("ெ", -1, -1),
    Among::new("ே", -1, -1),
    Among::new("ை", -1, -1),
];

const A_25: &[Among] = &[
    Among::new("க", -1, 1),
    Among::new("த", -1, 1),
    Among::new("ன", -1, 1),
    Among::new("ப", -1, 1),
    Among::new("ய", -1, 1),
    Among::new("ா", -1, 5),
    Among::new("கு", -1, 6),
    Among::new("படு", -1, 1),
    Among::new("து", -1, 3),
    Among::new("ிற்று", -1, 1),
    Among::new("னை", -1, 1),
    Among::new("வை", -1, 1),
    Among::new("னன்", -1, 1),
    Among::new("பன்", -1, 1),
    Among::new("வன்", -1, 2),
    Among::new("ான்", -1, 4),
    Among::new("னான்", 15, 1),
    Among::new("மின்", -1, 1),
    Among::new("னென்", -1, 1),
    Among::new("ேன்", -1, 5),
    Among::new("னம்", -1, 1),
    Among::new("பம்", -1, 1),
    Among::new("ாம்", -1, 5),
    Among::new("கும்", -1, 1),
    Among::new("டும்", -1, 5),
    Among::new("தும்", -1, 1),
    Among::new("றும்", -1, 1),
    Among::new("ெம்", -1, 5),
    Among::new("ேம்", -1, 5),
    Among::new("ோம்", -1, 5),
    Among::new("ாய்", -1, 5),
    Among::new("னர்", -1, 1),
    Among::new("பர்", -1, 1),
    Among::new("ீயர்", -1, 5),
    Among::new("வர்", -1, 1),
    Among::new("ார்", -1, 5),
    Among::new("னார்", 35, 1),
    Among::new("மார்", 35, 1),
    Among::new("கொண்டிர்", -1, 1),
    Among::new("னிர்", -1, 5),
    Among::new("ீர்", -1, 5),
    Among::new("னள்", -1, 1),
    Among::new("பள்", -1, 1),
    Among::new("வள்", -1, 1),
    Among::new("ாள்", -1, 5),
    Among::new("னாள்", 44, 1),
];

const A_26: &[Among] = &[
    Among::new("கிற", -1, -1),
    Among::new("கின்ற", -1, -1),
    Among::new("ாநின்ற", -1, -1),
    Among::new("கிற்", -1, -1),
    Among::new("கின்ற்", -1, -1),
    Among::new("ாநின்ற்", -1, -1),
];

/// The Snowball Tamil stemmer, Lucene's
/// `org.tartarus.snowball.ext.TamilStemmer`.
#[derive(Clone, Debug)]
pub struct TamilStemmer {
    program: Program,
    b_found_vetrumai_urupu: bool,
}

impl TamilStemmer {
    /// Creates the stemmer, as `new TamilStemmer()`.
    pub fn new() -> Self {
        TamilStemmer {
            program: Program::new(),
            b_found_vetrumai_urupu: false,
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
        self.b_found_vetrumai_urupu = false;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_fix_ending();
        self.program.set_cursor(v_1);
        if !self.r_has_min_length() {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        self.r_remove_question_prefixes();
        self.program.set_cursor(v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.cursor();
        self.r_remove_pronoun_prefixes();
        self.program.set_cursor(v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.cursor();
        self.r_remove_question_suffixes();
        self.program.set_cursor(v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.cursor();
        self.r_remove_um();
        self.program.set_cursor(v_5);
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.cursor();
        self.r_remove_common_word_endings();
        self.program.set_cursor(v_6);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.cursor();
        self.r_remove_vetrumai_urupukal();
        self.program.set_cursor(v_7);
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.cursor();
        self.r_remove_plural_suffix();
        self.program.set_cursor(v_8);
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.cursor();
        self.r_remove_command_suffixes();
        self.program.set_cursor(v_9);
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.cursor();
        self.r_remove_tense_suffixes();
        self.program.set_cursor(v_10);
        return true;
    }

    /// Loads `term`, stems it, and returns the stem, as `SnowballFilter` does.
    pub fn stem_str(term: &str) -> String {
        let mut stemmer = Self::new();
        stemmer.set_current(term);
        stemmer.stem();
        stemmer.get_current()
    }

    /// Lucene's `r_fix_ending`.
    fn r_fix_ending(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.length() <= 3 {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                among_var = self.program.find_among_b(A_5);
                if among_var == 0 {
                    break 'lab1;
                }
                self.program.set_bra();
                match among_var {
                    1 => {
                        self.program.slice_del();
                    }
                    2 => {
                        #[allow(unused_mut)]
                        let mut v_2: isize = self.program.limit() - self.program.cursor();
                        if self.program.find_among_b(A_2) == 0 {
                            break 'lab1;
                        }
                        self.program.set_cursor(self.program.limit() - v_2);
                        self.program.slice_del();
                    }
                    3 => {
                        self.program.slice_from("ள்");
                    }
                    4 => {
                        self.program.slice_from("ல்");
                    }
                    5 => {
                        self.program.slice_from("டு");
                    }
                    6 => {
                        if !self.b_found_vetrumai_urupu {
                            break 'lab1;
                        }
                        {
                            #[allow(unused_mut)]
                            let mut v_3: isize = self.program.limit() - self.program.cursor();
                            'lab2: {
                                if !(self.program.eq_s_b("ை")) {
                                    break 'lab2;
                                }
                                break 'lab1;
                            }
                            self.program.set_cursor(self.program.limit() - v_3);
                        }
                        self.program.slice_from("ம்");
                    }
                    7 => {
                        self.program.slice_from("்");
                    }
                    8 => {
                        {
                            #[allow(unused_mut)]
                            let mut v_4: isize = self.program.limit() - self.program.cursor();
                            'lab3: {
                                if self.program.find_among_b(A_3) == 0 {
                                    break 'lab3;
                                }
                                break 'lab1;
                            }
                            self.program.set_cursor(self.program.limit() - v_4);
                        }
                        self.program.slice_del();
                    }
                    9 => {
                        among_var = self.program.find_among_b(A_4);
                        match among_var {
                            1 => {
                                self.program.slice_del();
                            }
                            2 => {
                                self.program.slice_from("ம்");
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            if !(self.program.eq_s_b("்")) {
                return false;
            }
            'lab4: {
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.limit() - self.program.cursor();
                'lab5: {
                    if self.program.find_among_b(A_6) == 0 {
                        break 'lab5;
                    }
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.limit() - self.program.cursor();
                    'lab6: {
                        if !(self.program.eq_s_b("்")) {
                            self.program.set_cursor(self.program.limit() - v_6);
                            break 'lab6;
                        }
                        if self.program.find_among_b(A_7) == 0 {
                            self.program.set_cursor(self.program.limit() - v_6);
                            break 'lab6;
                        }
                    }
                    self.program.set_bra();
                    self.program.slice_del();
                    break 'lab4;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                'lab7: {
                    if self.program.find_among_b(A_8) == 0 {
                        break 'lab7;
                    }
                    self.program.set_bra();
                    if !(self.program.eq_s_b("்")) {
                        break 'lab7;
                    }
                    self.program.slice_del();
                    break 'lab4;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                #[allow(unused_mut)]
                let mut v_7: isize = self.program.limit() - self.program.cursor();
                if self.program.find_among_b(A_9) == 0 {
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_7);
                self.program.set_bra();
                self.program.slice_del();
            }
        }
        self.program.set_cursor(self.program.limit_backward());
        return true;
    }

    /// Lucene's `r_fix_endings`.
    fn r_fix_endings(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab1: {
                    if !self.r_fix_ending() {
                        break 'lab1;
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

    /// Lucene's `r_fix_va_start`.
    fn r_fix_va_start(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_0);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                self.program.slice_from("ஓ");
            }
            2 => {
                self.program.slice_from("ஒ");
            }
            3 => {
                self.program.slice_from("உ");
            }
            4 => {
                self.program.slice_from("ஊ");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_has_min_length`.
    fn r_has_min_length(&mut self) -> bool {
        return self.program.length() > 4;
    }

    /// Lucene's `r_remove_command_suffixes`.
    fn r_remove_command_suffixes(&mut self) -> bool {
        if !self.r_has_min_length() {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        self.program.set_ket();
        if self.program.find_among_b(A_15) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.program.set_cursor(self.program.limit_backward());
        return true;
    }

    /// Lucene's `r_remove_common_word_endings`.
    fn r_remove_common_word_endings(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if !self.r_has_min_length() {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        self.program.set_ket();
        among_var = self.program.find_among_b(A_17);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("்");
            }
            2 => {
                {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if self.program.find_among_b(A_16) == 0 {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                }
                self.program.slice_from("்");
            }
            3 => {
                self.program.slice_del();
            }
            _ => {}
        }
        self.program.set_cursor(self.program.limit_backward());
        self.r_fix_endings();
        return true;
    }

    /// Lucene's `r_remove_plural_suffix`.
    fn r_remove_plural_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        self.program.set_ket();
        among_var = self.program.find_among_b(A_13);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => 'lab0: {
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    if self.program.find_among_b(A_12) == 0 {
                        break 'lab1;
                    }
                    self.program.slice_from("ுங்");
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                self.program.slice_from("்");
            }
            2 => {
                self.program.slice_from("ல்");
            }
            3 => {
                self.program.slice_from("ள்");
            }
            4 => {
                self.program.slice_del();
            }
            _ => {}
        }
        self.program.set_cursor(self.program.limit_backward());
        return true;
    }

    /// Lucene's `r_remove_pronoun_prefixes`.
    fn r_remove_pronoun_prefixes(&mut self) -> bool {
        self.program.set_bra();
        if self.program.find_among(A_10) == 0 {
            return false;
        }
        if self.program.find_among(A_11) == 0 {
            return false;
        }
        if !(self.program.eq_s("்")) {
            return false;
        }
        self.program.set_ket();
        self.program.slice_del();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_fix_va_start();
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_remove_question_prefixes`.
    fn r_remove_question_prefixes(&mut self) -> bool {
        self.program.set_bra();
        if !(self.program.eq_s("எ")) {
            return false;
        }
        if self.program.find_among(A_1) == 0 {
            return false;
        }
        if !(self.program.eq_s("்")) {
            return false;
        }
        self.program.set_ket();
        self.program.slice_del();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_fix_va_start();
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_remove_question_suffixes`.
    fn r_remove_question_suffixes(&mut self) -> bool {
        if !self.r_has_min_length() {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if self.program.find_among_b(A_14) == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            self.program.slice_from("்");
        }
        self.program.set_cursor(self.program.limit() - v_1);
        self.program.set_cursor(self.program.limit_backward());
        self.r_fix_endings();
        return true;
    }

    /// Lucene's `r_remove_tense_suffix`.
    fn r_remove_tense_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut b_found_a_match: bool = false;
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        b_found_a_match = false;
        if !self.r_has_min_length() {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            self.program.set_ket();
            among_var = self.program.find_among_b(A_25);
            if among_var == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            match among_var {
                1 => {
                    self.program.slice_del();
                }
                2 => {
                    {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.limit() - self.program.cursor();
                        'lab1: {
                            if self.program.find_among_b(A_23) == 0 {
                                break 'lab1;
                            }
                            break 'lab0;
                        }
                        self.program.set_cursor(self.program.limit() - v_3);
                    }
                    self.program.slice_del();
                }
                3 => {
                    {
                        #[allow(unused_mut)]
                        let mut v_4: isize = self.program.limit() - self.program.cursor();
                        'lab2: {
                            if self.program.find_among_b(A_24) == 0 {
                                break 'lab2;
                            }
                            break 'lab0;
                        }
                        self.program.set_cursor(self.program.limit() - v_4);
                    }
                    self.program.slice_del();
                }
                4 => {
                    {
                        #[allow(unused_mut)]
                        let mut v_5: isize = self.program.limit() - self.program.cursor();
                        'lab3: {
                            if !(self.program.eq_s_b("ச")) {
                                break 'lab3;
                            }
                            break 'lab0;
                        }
                        self.program.set_cursor(self.program.limit() - v_5);
                    }
                    self.program.slice_from("்");
                }
                5 => {
                    self.program.slice_from("்");
                }
                6 => {
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.limit() - self.program.cursor();
                    if !(self.program.eq_s_b("்")) {
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_6);
                    self.program.slice_del();
                }
                _ => {}
            }
            b_found_a_match = true;
            self.program.set_cursor(self.program.limit() - v_2);
        }
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        'lab4: {
            self.program.set_ket();
            if self.program.find_among_b(A_26) == 0 {
                break 'lab4;
            }
            self.program.set_bra();
            self.program.slice_del();
            b_found_a_match = true;
        }
        self.program.set_cursor(self.program.limit() - v_7);
        self.program.set_cursor(self.program.limit_backward());
        self.r_fix_endings();
        return b_found_a_match;
    }

    /// Lucene's `r_remove_tense_suffixes`.
    fn r_remove_tense_suffixes(&mut self) -> bool {
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                if !self.r_remove_tense_suffix() {
                    break 'lab0;
                }
                continue '__loop1;
            }
            self.program.set_cursor(v_1);
            break;
        }
        return true;
    }

    /// Lucene's `r_remove_um`.
    fn r_remove_um(&mut self) -> bool {
        if !self.r_has_min_length() {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        self.program.set_ket();
        if !(self.program.eq_s_b("ும்")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_from("்");
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_fix_ending();
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_remove_vetrumai_urupukal`.
    fn r_remove_vetrumai_urupukal(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.b_found_vetrumai_urupu = false;
        if !self.r_has_min_length() {
            return false;
        }
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                self.program.set_ket();
                among_var = self.program.find_among_b(A_20);
                if among_var == 0 {
                    break 'lab1;
                }
                self.program.set_bra();
                match among_var {
                    1 => {
                        self.program.slice_del();
                    }
                    2 => {
                        self.program.slice_from("்");
                    }
                    3 => {
                        {
                            #[allow(unused_mut)]
                            let mut v_3: isize = self.program.limit() - self.program.cursor();
                            'lab2: {
                                if !(self.program.eq_s_b("ம")) {
                                    break 'lab2;
                                }
                                break 'lab1;
                            }
                            self.program.set_cursor(self.program.limit() - v_3);
                        }
                        self.program.slice_from("்");
                    }
                    4 => {
                        if self.program.length() < 7 {
                            break 'lab1;
                        }
                        self.program.slice_from("்");
                    }
                    5 => {
                        {
                            #[allow(unused_mut)]
                            let mut v_4: isize = self.program.limit() - self.program.cursor();
                            'lab3: {
                                if self.program.find_among_b(A_18) == 0 {
                                    break 'lab3;
                                }
                                break 'lab1;
                            }
                            self.program.set_cursor(self.program.limit() - v_4);
                        }
                        self.program.slice_from("்");
                    }
                    6 => {
                        {
                            #[allow(unused_mut)]
                            let mut v_5: isize = self.program.limit() - self.program.cursor();
                            'lab4: {
                                if self.program.find_among_b(A_19) == 0 {
                                    break 'lab4;
                                }
                                break 'lab1;
                            }
                            self.program.set_cursor(self.program.limit() - v_5);
                        }
                        self.program.slice_del();
                    }
                    7 => {
                        self.program.slice_from("ி");
                    }
                    _ => {}
                }
                self.program.set_cursor(self.program.limit() - v_2);
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            #[allow(unused_mut)]
            let mut v_6: isize = self.program.limit() - self.program.cursor();
            self.program.set_ket();
            if !(self.program.eq_s_b("ை")) {
                return false;
            }
            'lab5: {
                #[allow(unused_mut)]
                let mut v_7: isize = self.program.limit() - self.program.cursor();
                'lab6: {
                    {
                        #[allow(unused_mut)]
                        let mut v_8: isize = self.program.limit() - self.program.cursor();
                        'lab7: {
                            if self.program.find_among_b(A_21) == 0 {
                                break 'lab7;
                            }
                            break 'lab6;
                        }
                        self.program.set_cursor(self.program.limit() - v_8);
                    }
                    break 'lab5;
                }
                self.program.set_cursor(self.program.limit() - v_7);
                #[allow(unused_mut)]
                let mut v_9: isize = self.program.limit() - self.program.cursor();
                if self.program.find_among_b(A_22) == 0 {
                    return false;
                }
                if !(self.program.eq_s_b("்")) {
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_9);
            }
            self.program.set_bra();
            self.program.slice_from("்");
            self.program.set_cursor(self.program.limit() - v_6);
        }
        self.b_found_vetrumai_urupu = true;
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.limit() - self.program.cursor();
        'lab8: {
            self.program.set_ket();
            if !(self.program.eq_s_b("ின்")) {
                break 'lab8;
            }
            self.program.set_bra();
            self.program.slice_from("்");
        }
        self.program.set_cursor(self.program.limit() - v_10);
        self.program.set_cursor(self.program.limit_backward());
        self.r_fix_endings();
        return true;
    }
}

impl Default for TamilStemmer {
    fn default() -> Self {
        TamilStemmer::new()
    }
}
