//! The Snowball Arabic stemmer, Lucene's
//! `org.tartarus.snowball.ext.ArabicStemmer`.
//!
//! Generated from Lucene's `ArabicStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::arabic`. The `Among`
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
    Among::new("ـ", -1, 1),
    Among::new("ً", -1, 1),
    Among::new("ٌ", -1, 1),
    Among::new("ٍ", -1, 1),
    Among::new("َ", -1, 1),
    Among::new("ُ", -1, 1),
    Among::new("ِ", -1, 1),
    Among::new("ّ", -1, 1),
    Among::new("ْ", -1, 1),
    Among::new("٠", -1, 2),
    Among::new("١", -1, 3),
    Among::new("٢", -1, 4),
    Among::new("٣", -1, 5),
    Among::new("٤", -1, 6),
    Among::new("٥", -1, 7),
    Among::new("٦", -1, 8),
    Among::new("٧", -1, 9),
    Among::new("٨", -1, 10),
    Among::new("٩", -1, 11),
    Among::new("ﺀ", -1, 12),
    Among::new("ﺁ", -1, 16),
    Among::new("ﺂ", -1, 16),
    Among::new("ﺃ", -1, 13),
    Among::new("ﺄ", -1, 13),
    Among::new("ﺅ", -1, 17),
    Among::new("ﺆ", -1, 17),
    Among::new("ﺇ", -1, 14),
    Among::new("ﺈ", -1, 14),
    Among::new("ﺉ", -1, 15),
    Among::new("ﺊ", -1, 15),
    Among::new("ﺋ", -1, 15),
    Among::new("ﺌ", -1, 15),
    Among::new("ﺍ", -1, 18),
    Among::new("ﺎ", -1, 18),
    Among::new("ﺏ", -1, 19),
    Among::new("ﺐ", -1, 19),
    Among::new("ﺑ", -1, 19),
    Among::new("ﺒ", -1, 19),
    Among::new("ﺓ", -1, 20),
    Among::new("ﺔ", -1, 20),
    Among::new("ﺕ", -1, 21),
    Among::new("ﺖ", -1, 21),
    Among::new("ﺗ", -1, 21),
    Among::new("ﺘ", -1, 21),
    Among::new("ﺙ", -1, 22),
    Among::new("ﺚ", -1, 22),
    Among::new("ﺛ", -1, 22),
    Among::new("ﺜ", -1, 22),
    Among::new("ﺝ", -1, 23),
    Among::new("ﺞ", -1, 23),
    Among::new("ﺟ", -1, 23),
    Among::new("ﺠ", -1, 23),
    Among::new("ﺡ", -1, 24),
    Among::new("ﺢ", -1, 24),
    Among::new("ﺣ", -1, 24),
    Among::new("ﺤ", -1, 24),
    Among::new("ﺥ", -1, 25),
    Among::new("ﺦ", -1, 25),
    Among::new("ﺧ", -1, 25),
    Among::new("ﺨ", -1, 25),
    Among::new("ﺩ", -1, 26),
    Among::new("ﺪ", -1, 26),
    Among::new("ﺫ", -1, 27),
    Among::new("ﺬ", -1, 27),
    Among::new("ﺭ", -1, 28),
    Among::new("ﺮ", -1, 28),
    Among::new("ﺯ", -1, 29),
    Among::new("ﺰ", -1, 29),
    Among::new("ﺱ", -1, 30),
    Among::new("ﺲ", -1, 30),
    Among::new("ﺳ", -1, 30),
    Among::new("ﺴ", -1, 30),
    Among::new("ﺵ", -1, 31),
    Among::new("ﺶ", -1, 31),
    Among::new("ﺷ", -1, 31),
    Among::new("ﺸ", -1, 31),
    Among::new("ﺹ", -1, 32),
    Among::new("ﺺ", -1, 32),
    Among::new("ﺻ", -1, 32),
    Among::new("ﺼ", -1, 32),
    Among::new("ﺽ", -1, 33),
    Among::new("ﺾ", -1, 33),
    Among::new("ﺿ", -1, 33),
    Among::new("ﻀ", -1, 33),
    Among::new("ﻁ", -1, 34),
    Among::new("ﻂ", -1, 34),
    Among::new("ﻃ", -1, 34),
    Among::new("ﻄ", -1, 34),
    Among::new("ﻅ", -1, 35),
    Among::new("ﻆ", -1, 35),
    Among::new("ﻇ", -1, 35),
    Among::new("ﻈ", -1, 35),
    Among::new("ﻉ", -1, 36),
    Among::new("ﻊ", -1, 36),
    Among::new("ﻋ", -1, 36),
    Among::new("ﻌ", -1, 36),
    Among::new("ﻍ", -1, 37),
    Among::new("ﻎ", -1, 37),
    Among::new("ﻏ", -1, 37),
    Among::new("ﻐ", -1, 37),
    Among::new("ﻑ", -1, 38),
    Among::new("ﻒ", -1, 38),
    Among::new("ﻓ", -1, 38),
    Among::new("ﻔ", -1, 38),
    Among::new("ﻕ", -1, 39),
    Among::new("ﻖ", -1, 39),
    Among::new("ﻗ", -1, 39),
    Among::new("ﻘ", -1, 39),
    Among::new("ﻙ", -1, 40),
    Among::new("ﻚ", -1, 40),
    Among::new("ﻛ", -1, 40),
    Among::new("ﻜ", -1, 40),
    Among::new("ﻝ", -1, 41),
    Among::new("ﻞ", -1, 41),
    Among::new("ﻟ", -1, 41),
    Among::new("ﻠ", -1, 41),
    Among::new("ﻡ", -1, 42),
    Among::new("ﻢ", -1, 42),
    Among::new("ﻣ", -1, 42),
    Among::new("ﻤ", -1, 42),
    Among::new("ﻥ", -1, 43),
    Among::new("ﻦ", -1, 43),
    Among::new("ﻧ", -1, 43),
    Among::new("ﻨ", -1, 43),
    Among::new("ﻩ", -1, 44),
    Among::new("ﻪ", -1, 44),
    Among::new("ﻫ", -1, 44),
    Among::new("ﻬ", -1, 44),
    Among::new("ﻭ", -1, 45),
    Among::new("ﻮ", -1, 45),
    Among::new("ﻯ", -1, 46),
    Among::new("ﻰ", -1, 46),
    Among::new("ﻱ", -1, 47),
    Among::new("ﻲ", -1, 47),
    Among::new("ﻳ", -1, 47),
    Among::new("ﻴ", -1, 47),
    Among::new("ﻵ", -1, 51),
    Among::new("ﻶ", -1, 51),
    Among::new("ﻷ", -1, 49),
    Among::new("ﻸ", -1, 49),
    Among::new("ﻹ", -1, 50),
    Among::new("ﻺ", -1, 50),
    Among::new("ﻻ", -1, 48),
    Among::new("ﻼ", -1, 48),
];

const A_1: &[Among] = &[
    Among::new("آ", -1, 1),
    Among::new("أ", -1, 1),
    Among::new("ؤ", -1, 1),
    Among::new("إ", -1, 1),
    Among::new("ئ", -1, 1),
];

const A_2: &[Among] = &[
    Among::new("آ", -1, 1),
    Among::new("أ", -1, 1),
    Among::new("ؤ", -1, 2),
    Among::new("إ", -1, 1),
    Among::new("ئ", -1, 3),
];

const A_3: &[Among] = &[
    Among::new("ال", -1, 2),
    Among::new("بال", -1, 1),
    Among::new("كال", -1, 1),
    Among::new("لل", -1, 2),
];

const A_4: &[Among] = &[
    Among::new("أآ", -1, 2),
    Among::new("أأ", -1, 1),
    Among::new("أؤ", -1, 1),
    Among::new("أإ", -1, 4),
    Among::new("أا", -1, 3),
];

const A_5: &[Among] = &[Among::new("ف", -1, 1), Among::new("و", -1, 1)];

const A_6: &[Among] = &[
    Among::new("ال", -1, 2),
    Among::new("بال", -1, 1),
    Among::new("كال", -1, 1),
    Among::new("لل", -1, 2),
];

const A_7: &[Among] = &[
    Among::new("ب", -1, 1),
    Among::new("با", 0, -1),
    Among::new("بب", 0, 2),
    Among::new("كك", -1, 3),
];

const A_8: &[Among] = &[
    Among::new("سأ", -1, 4),
    Among::new("ست", -1, 2),
    Among::new("سن", -1, 3),
    Among::new("سي", -1, 1),
];

const A_9: &[Among] = &[
    Among::new("تست", -1, 1),
    Among::new("نست", -1, 1),
    Among::new("يست", -1, 1),
];

const A_10: &[Among] = &[
    Among::new("كما", -1, 3),
    Among::new("هما", -1, 3),
    Among::new("نا", -1, 2),
    Among::new("ها", -1, 2),
    Among::new("ك", -1, 1),
    Among::new("كم", -1, 2),
    Among::new("هم", -1, 2),
    Among::new("هن", -1, 2),
    Among::new("ه", -1, 1),
    Among::new("ي", -1, 1),
];

const A_11: &[Among] = &[
    Among::new("ا", -1, 1),
    Among::new("و", -1, 1),
    Among::new("ي", -1, 1),
];

const A_12: &[Among] = &[
    Among::new("كما", -1, 3),
    Among::new("هما", -1, 3),
    Among::new("نا", -1, 2),
    Among::new("ها", -1, 2),
    Among::new("ك", -1, 1),
    Among::new("كم", -1, 2),
    Among::new("هم", -1, 2),
    Among::new("كن", -1, 2),
    Among::new("هن", -1, 2),
    Among::new("ه", -1, 1),
    Among::new("كمو", -1, 3),
    Among::new("ني", -1, 2),
];

const A_13: &[Among] = &[
    Among::new("ا", -1, 1),
    Among::new("تا", 0, 2),
    Among::new("تما", 0, 4),
    Among::new("نا", 0, 2),
    Among::new("ت", -1, 1),
    Among::new("ن", -1, 1),
    Among::new("ان", 5, 3),
    Among::new("تن", 5, 2),
    Among::new("ون", 5, 3),
    Among::new("ين", 5, 3),
    Among::new("ي", -1, 1),
];

const A_14: &[Among] = &[Among::new("وا", -1, 1), Among::new("تم", -1, 1)];

const A_15: &[Among] = &[Among::new("و", -1, 1), Among::new("تمو", 0, 2)];

/// The Snowball Arabic stemmer, Lucene's
/// `org.tartarus.snowball.ext.ArabicStemmer`.
#[derive(Clone, Debug)]
pub struct ArabicStemmer {
    program: Program,
    b_is_defined: bool,
    b_is_verb: bool,
    b_is_noun: bool,
}

impl ArabicStemmer {
    /// Creates the stemmer, as `new ArabicStemmer()`.
    pub fn new() -> Self {
        ArabicStemmer {
            program: Program::new(),
            b_is_defined: false,
            b_is_verb: false,
            b_is_noun: false,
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
        self.b_is_noun = true;
        self.b_is_verb = true;
        self.b_is_defined = false;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_checks1();
        self.program.set_cursor(v_1);
        self.r_normalize_pre();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !self.b_is_verb {
                        break 'lab2;
                    }
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_4: isize = self.program.limit() - self.program.cursor();
                        'lab4: {
                            {
                                #[allow(unused_mut)]
                                let mut v_5: isize = 1;
                                '__loop1: loop {
                                    #[allow(unused_mut)]
                                    let mut v_6: isize =
                                        self.program.limit() - self.program.cursor();
                                    'lab5: {
                                        if !self.r_suffix_verb_step1() {
                                            break 'lab5;
                                        }
                                        v_5 -= 1;
                                        continue '__loop1;
                                    }
                                    self.program.set_cursor(self.program.limit() - v_6);
                                    break;
                                }
                                if v_5 > 0 {
                                    break 'lab4;
                                }
                            }
                            'lab6: {
                                #[allow(unused_mut)]
                                let mut v_7: isize = self.program.limit() - self.program.cursor();
                                'lab7: {
                                    if !self.r_suffix_verb_step2a() {
                                        break 'lab7;
                                    }
                                    break 'lab6;
                                }
                                self.program.set_cursor(self.program.limit() - v_7);
                                'lab8: {
                                    if !self.r_suffix_verb_step2c() {
                                        break 'lab8;
                                    }
                                    break 'lab6;
                                }
                                self.program.set_cursor(self.program.limit() - v_7);
                                if self.program.cursor() <= self.program.limit_backward() {
                                    break 'lab4;
                                }
                                self.program.dec_cursor();
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_4);
                        'lab9: {
                            if !self.r_suffix_verb_step2b() {
                                break 'lab9;
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(self.program.limit() - v_4);
                        if !self.r_suffix_verb_step2a() {
                            break 'lab2;
                        }
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                'lab10: {
                    if !self.b_is_noun {
                        break 'lab10;
                    }
                    #[allow(unused_mut)]
                    let mut v_8: isize = self.program.limit() - self.program.cursor();
                    'lab11: {
                        'lab12: {
                            #[allow(unused_mut)]
                            let mut v_9: isize = self.program.limit() - self.program.cursor();
                            'lab13: {
                                if !self.r_suffix_noun_step2c2() {
                                    break 'lab13;
                                }
                                break 'lab12;
                            }
                            self.program.set_cursor(self.program.limit() - v_9);
                            'lab14: {
                                if self.b_is_defined {
                                    break 'lab14;
                                }
                                if !self.r_suffix_noun_step1a() {
                                    break 'lab14;
                                }
                                'lab15: {
                                    #[allow(unused_mut)]
                                    let mut v_10: isize =
                                        self.program.limit() - self.program.cursor();
                                    'lab16: {
                                        if !self.r_suffix_noun_step2a() {
                                            break 'lab16;
                                        }
                                        break 'lab15;
                                    }
                                    self.program.set_cursor(self.program.limit() - v_10);
                                    'lab17: {
                                        if !self.r_suffix_noun_step2b() {
                                            break 'lab17;
                                        }
                                        break 'lab15;
                                    }
                                    self.program.set_cursor(self.program.limit() - v_10);
                                    'lab18: {
                                        if !self.r_suffix_noun_step2c1() {
                                            break 'lab18;
                                        }
                                        break 'lab15;
                                    }
                                    self.program.set_cursor(self.program.limit() - v_10);
                                    if self.program.cursor() <= self.program.limit_backward() {
                                        break 'lab14;
                                    }
                                    self.program.dec_cursor();
                                }
                                break 'lab12;
                            }
                            self.program.set_cursor(self.program.limit() - v_9);
                            'lab19: {
                                if !self.r_suffix_noun_step1b() {
                                    break 'lab19;
                                }
                                'lab20: {
                                    #[allow(unused_mut)]
                                    let mut v_11: isize =
                                        self.program.limit() - self.program.cursor();
                                    'lab21: {
                                        if !self.r_suffix_noun_step2a() {
                                            break 'lab21;
                                        }
                                        break 'lab20;
                                    }
                                    self.program.set_cursor(self.program.limit() - v_11);
                                    'lab22: {
                                        if !self.r_suffix_noun_step2b() {
                                            break 'lab22;
                                        }
                                        break 'lab20;
                                    }
                                    self.program.set_cursor(self.program.limit() - v_11);
                                    if !self.r_suffix_noun_step2c1() {
                                        break 'lab19;
                                    }
                                }
                                break 'lab12;
                            }
                            self.program.set_cursor(self.program.limit() - v_9);
                            'lab23: {
                                if self.b_is_defined {
                                    break 'lab23;
                                }
                                if !self.r_suffix_noun_step2a() {
                                    break 'lab23;
                                }
                                break 'lab12;
                            }
                            self.program.set_cursor(self.program.limit() - v_9);
                            if !self.r_suffix_noun_step2b() {
                                self.program.set_cursor(self.program.limit() - v_8);
                                break 'lab11;
                            }
                        }
                    }
                    if !self.r_suffix_noun_step3() {
                        break 'lab10;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                if !self.r_suffix_all_alef_maqsura() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_2);
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_12: isize = self.program.cursor();
        'lab24: {
            #[allow(unused_mut)]
            let mut v_13: isize = self.program.cursor();
            'lab25: {
                if !self.r_prefix_step1() {
                    self.program.set_cursor(v_13);
                    break 'lab25;
                }
            }
            #[allow(unused_mut)]
            let mut v_14: isize = self.program.cursor();
            'lab26: {
                if !self.r_prefix_step2() {
                    self.program.set_cursor(v_14);
                    break 'lab26;
                }
            }
            'lab27: {
                #[allow(unused_mut)]
                let mut v_15: isize = self.program.cursor();
                'lab28: {
                    if !self.r_prefix_step3a_noun() {
                        break 'lab28;
                    }
                    break 'lab27;
                }
                self.program.set_cursor(v_15);
                'lab29: {
                    if !self.b_is_noun {
                        break 'lab29;
                    }
                    if !self.r_prefix_step3b_noun() {
                        break 'lab29;
                    }
                    break 'lab27;
                }
                self.program.set_cursor(v_15);
                if !self.b_is_verb {
                    break 'lab24;
                }
                #[allow(unused_mut)]
                let mut v_16: isize = self.program.cursor();
                'lab30: {
                    if !self.r_prefix_step3_verb() {
                        self.program.set_cursor(v_16);
                        break 'lab30;
                    }
                }
                if !self.r_prefix_step4_verb() {
                    break 'lab24;
                }
            }
        }
        self.program.set_cursor(v_12);
        self.r_normalize_post();
        return true;
    }

    /// Loads `term`, stems it, and returns the stem, as `SnowballFilter` does.
    pub fn stem_str(term: &str) -> String {
        let mut stemmer = Self::new();
        stemmer.set_current(term);
        stemmer.stem();
        stemmer.get_current()
    }

    /// Lucene's `r_Checks1`.
    fn r_checks1(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_3);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                if self.program.length() <= 4 {
                    return false;
                }
                self.b_is_noun = true;
                self.b_is_verb = false;
                self.b_is_defined = true;
            }
            2 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.b_is_noun = true;
                self.b_is_verb = false;
                self.b_is_defined = true;
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Normalize_post`.
    fn r_normalize_post(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            self.program.set_limit_backward(self.program.cursor());
            self.program.set_cursor(self.program.limit());
            self.program.set_ket();
            if self.program.find_among_b(A_1) == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            self.program.slice_from("ء");
            self.program.set_cursor(self.program.limit_backward());
        }
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        'lab1: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.cursor();
                'lab2: {
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_4: isize = self.program.cursor();
                        'lab4: {
                            self.program.set_bra();
                            among_var = self.program.find_among(A_2);
                            if among_var == 0 {
                                break 'lab4;
                            }
                            self.program.set_ket();
                            match among_var {
                                1 => {
                                    self.program.slice_from("ا");
                                }
                                2 => {
                                    self.program.slice_from("و");
                                }
                                3 => {
                                    self.program.slice_from("ي");
                                }
                                _ => {}
                            }
                            break 'lab3;
                        }
                        self.program.set_cursor(v_4);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab2;
                        }
                        self.program.inc_cursor();
                    }
                    continue '__loop1;
                }
                self.program.set_cursor(v_3);
                break;
            }
        }
        self.program.set_cursor(v_2);
        return true;
    }

    /// Lucene's `r_Normalize_pre`.
    fn r_normalize_pre(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab1: {
                    'lab2: {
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
                                    self.program.slice_del();
                                }
                                2 => {
                                    self.program.slice_from("0");
                                }
                                3 => {
                                    self.program.slice_from("1");
                                }
                                4 => {
                                    self.program.slice_from("2");
                                }
                                5 => {
                                    self.program.slice_from("3");
                                }
                                6 => {
                                    self.program.slice_from("4");
                                }
                                7 => {
                                    self.program.slice_from("5");
                                }
                                8 => {
                                    self.program.slice_from("6");
                                }
                                9 => {
                                    self.program.slice_from("7");
                                }
                                10 => {
                                    self.program.slice_from("8");
                                }
                                11 => {
                                    self.program.slice_from("9");
                                }
                                12 => {
                                    self.program.slice_from("ء");
                                }
                                13 => {
                                    self.program.slice_from("أ");
                                }
                                14 => {
                                    self.program.slice_from("إ");
                                }
                                15 => {
                                    self.program.slice_from("ئ");
                                }
                                16 => {
                                    self.program.slice_from("آ");
                                }
                                17 => {
                                    self.program.slice_from("ؤ");
                                }
                                18 => {
                                    self.program.slice_from("ا");
                                }
                                19 => {
                                    self.program.slice_from("ب");
                                }
                                20 => {
                                    self.program.slice_from("ة");
                                }
                                21 => {
                                    self.program.slice_from("ت");
                                }
                                22 => {
                                    self.program.slice_from("ث");
                                }
                                23 => {
                                    self.program.slice_from("ج");
                                }
                                24 => {
                                    self.program.slice_from("ح");
                                }
                                25 => {
                                    self.program.slice_from("خ");
                                }
                                26 => {
                                    self.program.slice_from("د");
                                }
                                27 => {
                                    self.program.slice_from("ذ");
                                }
                                28 => {
                                    self.program.slice_from("ر");
                                }
                                29 => {
                                    self.program.slice_from("ز");
                                }
                                30 => {
                                    self.program.slice_from("س");
                                }
                                31 => {
                                    self.program.slice_from("ش");
                                }
                                32 => {
                                    self.program.slice_from("ص");
                                }
                                33 => {
                                    self.program.slice_from("ض");
                                }
                                34 => {
                                    self.program.slice_from("ط");
                                }
                                35 => {
                                    self.program.slice_from("ظ");
                                }
                                36 => {
                                    self.program.slice_from("ع");
                                }
                                37 => {
                                    self.program.slice_from("غ");
                                }
                                38 => {
                                    self.program.slice_from("ف");
                                }
                                39 => {
                                    self.program.slice_from("ق");
                                }
                                40 => {
                                    self.program.slice_from("ك");
                                }
                                41 => {
                                    self.program.slice_from("ل");
                                }
                                42 => {
                                    self.program.slice_from("م");
                                }
                                43 => {
                                    self.program.slice_from("ن");
                                }
                                44 => {
                                    self.program.slice_from("ه");
                                }
                                45 => {
                                    self.program.slice_from("و");
                                }
                                46 => {
                                    self.program.slice_from("ى");
                                }
                                47 => {
                                    self.program.slice_from("ي");
                                }
                                48 => {
                                    self.program.slice_from("لا");
                                }
                                49 => {
                                    self.program.slice_from("لأ");
                                }
                                50 => {
                                    self.program.slice_from("لإ");
                                }
                                51 => {
                                    self.program.slice_from("لآ");
                                }
                                _ => {}
                            }
                            break 'lab2;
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

    /// Lucene's `r_Prefix_Step1`.
    fn r_prefix_step1(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_4);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.program.slice_from("أ");
            }
            2 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.program.slice_from("آ");
            }
            3 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.program.slice_from("ا");
            }
            4 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.program.slice_from("إ");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Prefix_Step2`.
    fn r_prefix_step2(&mut self) -> bool {
        self.program.set_bra();
        if self.program.find_among(A_5) == 0 {
            return false;
        }
        self.program.set_ket();
        if self.program.length() <= 3 {
            return false;
        }
        {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                if !(self.program.eq_s("ا")) {
                    break 'lab0;
                }
                return false;
            }
            self.program.set_cursor(v_1);
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Prefix_Step3_Verb`.
    fn r_prefix_step3_verb(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_8);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                if self.program.length() <= 4 {
                    return false;
                }
                self.program.slice_from("ي");
            }
            2 => {
                if self.program.length() <= 4 {
                    return false;
                }
                self.program.slice_from("ت");
            }
            3 => {
                if self.program.length() <= 4 {
                    return false;
                }
                self.program.slice_from("ن");
            }
            4 => {
                if self.program.length() <= 4 {
                    return false;
                }
                self.program.slice_from("أ");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Prefix_Step3a_Noun`.
    fn r_prefix_step3a_noun(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_6);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                if self.program.length() <= 5 {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if self.program.length() <= 4 {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Prefix_Step3b_Noun`.
    fn r_prefix_step3b_noun(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_7);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        match among_var {
            1 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.program.slice_from("ب");
            }
            3 => {
                if self.program.length() <= 3 {
                    return false;
                }
                self.program.slice_from("ك");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Prefix_Step4_Verb`.
    fn r_prefix_step4_verb(&mut self) -> bool {
        self.program.set_bra();
        if self.program.find_among(A_9) == 0 {
            return false;
        }
        self.program.set_ket();
        if self.program.length() <= 4 {
            return false;
        }
        self.b_is_verb = true;
        self.b_is_noun = false;
        self.program.slice_from("است");
        return true;
    }

    /// Lucene's `r_Suffix_All_alef_maqsura`.
    fn r_suffix_all_alef_maqsura(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("ى")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_from("ي");
        return true;
    }

    /// Lucene's `r_Suffix_Noun_Step1a`.
    fn r_suffix_noun_step1a(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_10);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if self.program.length() < 4 {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if self.program.length() < 5 {
                    return false;
                }
                self.program.slice_del();
            }
            3 => {
                if self.program.length() < 6 {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Suffix_Noun_Step1b`.
    fn r_suffix_noun_step1b(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("ن")) {
            return false;
        }
        self.program.set_bra();
        if self.program.length() <= 5 {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Suffix_Noun_Step2a`.
    fn r_suffix_noun_step2a(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_11) == 0 {
            return false;
        }
        self.program.set_bra();
        if self.program.length() <= 4 {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Suffix_Noun_Step2b`.
    fn r_suffix_noun_step2b(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("ات")) {
            return false;
        }
        self.program.set_bra();
        if self.program.length() < 5 {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Suffix_Noun_Step2c1`.
    fn r_suffix_noun_step2c1(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("ت")) {
            return false;
        }
        self.program.set_bra();
        if self.program.length() < 4 {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Suffix_Noun_Step2c2`.
    fn r_suffix_noun_step2c2(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("ة")) {
            return false;
        }
        self.program.set_bra();
        if self.program.length() < 4 {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Suffix_Noun_Step3`.
    fn r_suffix_noun_step3(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("ي")) {
            return false;
        }
        self.program.set_bra();
        if self.program.length() < 3 {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Suffix_Verb_Step1`.
    fn r_suffix_verb_step1(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_12);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if self.program.length() < 4 {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if self.program.length() < 5 {
                    return false;
                }
                self.program.slice_del();
            }
            3 => {
                if self.program.length() < 6 {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Suffix_Verb_Step2a`.
    fn r_suffix_verb_step2a(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_13);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if self.program.length() < 4 {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if self.program.length() < 5 {
                    return false;
                }
                self.program.slice_del();
            }
            3 => {
                if self.program.length() <= 5 {
                    return false;
                }
                self.program.slice_del();
            }
            4 => {
                if self.program.length() < 6 {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Suffix_Verb_Step2b`.
    fn r_suffix_verb_step2b(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_14) == 0 {
            return false;
        }
        self.program.set_bra();
        if self.program.length() < 5 {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_Suffix_Verb_Step2c`.
    fn r_suffix_verb_step2c(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_15);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if self.program.length() < 4 {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if self.program.length() < 6 {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }
}

impl Default for ArabicStemmer {
    fn default() -> Self {
        ArabicStemmer::new()
    }
}
