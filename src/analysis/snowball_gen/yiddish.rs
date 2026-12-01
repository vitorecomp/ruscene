//! The Snowball Yiddish stemmer, Lucene's
//! `org.tartarus.snowball.ext.YiddishStemmer`.
//!
//! Generated from Lucene's `YiddishStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::yiddish`. The `Among`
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
    Among::new("וו", -1, 1),
    Among::new("וי", -1, 2),
    Among::new("יי", -1, 3),
    Among::new("ך", -1, 4),
    Among::new("ם", -1, 5),
    Among::new("ן", -1, 6),
    Among::new("ף", -1, 7),
    Among::new("ץ", -1, 8),
];

const A_1: &[Among] = &[
    Among::new("אדורכ", -1, 1),
    Among::new("אהינ", -1, 1),
    Among::new("אהער", -1, 1),
    Among::new("אהײמ", -1, 1),
    Among::new("אומ", -1, 1),
    Among::new("אונטער", -1, 1),
    Among::new("איבער", -1, 1),
    Among::new("אנ", -1, 1),
    Among::new("אנט", 7, 1),
    Among::new("אנטקעגנ", 8, 1),
    Among::new("אנידער", 7, 1),
    Among::new("אפ", -1, 1),
    Among::new("אפיר", 11, 1),
    Among::new("אקעגנ", -1, 1),
    Among::new("אראפ", -1, 1),
    Among::new("ארומ", -1, 1),
    Among::new("ארונטער", -1, 1),
    Among::new("אריבער", -1, 1),
    Among::new("ארױס", -1, 1),
    Among::new("ארױפ", -1, 1),
    Among::new("ארײנ", -1, 1),
    Among::new("אװעק", -1, 1),
    Among::new("אױס", -1, 1),
    Among::new("אױפ", -1, 1),
    Among::new("אײנ", -1, 1),
    Among::new("בא", -1, 1),
    Among::new("בײ", -1, 1),
    Among::new("דורכ", -1, 1),
    Among::new("דער", -1, 1),
    Among::new("מיט", -1, 1),
    Among::new("נאכ", -1, 1),
    Among::new("פאר", -1, 1),
    Among::new("פארבײ", 31, 1),
    Among::new("פארױס", 31, 1),
    Among::new("פונאנדער", -1, 1),
    Among::new("צו", -1, 1),
    Among::new("צוזאמענ", 35, 1),
    Among::new("צונױפ", 35, 1),
    Among::new("צוריק", 35, 1),
    Among::new("צע", -1, 1),
];

const A_2: &[Among] = &[
    Among::new("דזש", -1, -1),
    Among::new("שטר", -1, -1),
    Among::new("שטש", -1, -1),
    Among::new("שפר", -1, -1),
];

const A_3: &[Among] = &[
    Among::new("קליב", -1, 9),
    Among::new("ריב", -1, 10),
    Among::new("טריב", 1, 7),
    Among::new("שריב", 1, 15),
    Among::new("הױב", -1, 23),
    Among::new("שװיג", -1, 12),
    Among::new("גאנג", -1, 1),
    Among::new("זונג", -1, 18),
    Among::new("שלונג", -1, 21),
    Among::new("צװונג", -1, 20),
    Among::new("בױג", -1, 22),
    Among::new("בונד", -1, 16),
    Among::new("װיז", -1, 6),
    Among::new("ביט", -1, 4),
    Among::new("ליט", -1, 8),
    Among::new("מיט", -1, 3),
    Among::new("שניט", -1, 14),
    Among::new("נומ", -1, 2),
    Among::new("שטאנ", -1, 25),
    Among::new("ביס", -1, 5),
    Among::new("שמיס", -1, 13),
    Among::new("ריס", -1, 11),
    Among::new("טרונק", -1, 19),
    Among::new("פארלױר", -1, 24),
    Among::new("שװױר", -1, 26),
    Among::new("װוטש", -1, 17),
];

const A_4: &[Among] = &[
    Among::new("ונג", -1, 1),
    Among::new("סטו", -1, 1),
    Among::new("ט", -1, 1),
    Among::new("בראכט", 2, 31),
    Among::new("סט", 2, 1),
    Among::new("יסט", 4, 33),
    Among::new("עט", 2, 1),
    Among::new("שאפט", 2, 1),
    Among::new("הײט", 2, 1),
    Among::new("קײט", 2, 1),
    Among::new("יקײט", 9, 1),
    Among::new("לעכ", -1, 1),
    Among::new("עלעכ", 11, 1),
    Among::new("יזמ", -1, 1),
    Among::new("ימ", -1, 1),
    Among::new("עמ", -1, 1),
    Among::new("ענעמ", 15, 3),
    Among::new("טענעמ", 16, 4),
    Among::new("נ", -1, 1),
    Among::new("קליבנ", 18, 14),
    Among::new("ריבנ", 18, 15),
    Among::new("טריבנ", 20, 12),
    Among::new("שריבנ", 20, 7),
    Among::new("הױבנ", 18, 27),
    Among::new("שװיגנ", 18, 17),
    Among::new("זונגנ", 18, 22),
    Among::new("שלונגנ", 18, 25),
    Among::new("צװונגנ", 18, 24),
    Among::new("בױגנ", 18, 26),
    Among::new("בונדנ", 18, 20),
    Among::new("װיזנ", 18, 11),
    Among::new("טנ", 18, 4),
    Among::new("GEביטנ", 31, 9),
    Among::new("GEליטנ", 31, 13),
    Among::new("GEמיטנ", 31, 8),
    Among::new("שניטנ", 31, 19),
    Among::new("סטנ", 31, 1),
    Among::new("יסטנ", 36, 1),
    Among::new("עטנ", 31, 1),
    Among::new("GEביסנ", 18, 10),
    Among::new("שמיסנ", 18, 18),
    Among::new("GEריסנ", 18, 16),
    Among::new("ענ", 18, 1),
    Among::new("גאנגענ", 42, 5),
    Among::new("עלענ", 42, 1),
    Among::new("נומענ", 42, 6),
    Among::new("יזמענ", 42, 1),
    Among::new("שטאנענ", 42, 29),
    Among::new("טרונקנ", 18, 23),
    Among::new("פארלױרנ", 18, 28),
    Among::new("שװױרנ", 18, 30),
    Among::new("װוטשנ", 18, 21),
    Among::new("גײנ", 18, 5),
    Among::new("ס", -1, 1),
    Among::new("טס", 53, 4),
    Among::new("עטס", 54, 1),
    Among::new("נס", 53, 1),
    Among::new("טנס", 56, 4),
    Among::new("ענס", 56, 3),
    Among::new("עס", 53, 1),
    Among::new("יעס", 59, 2),
    Among::new("עלעס", 59, 1),
    Among::new("ערס", 53, 1),
    Among::new("ענערס", 62, 1),
    Among::new("ע", -1, 1),
    Among::new("טע", 64, 4),
    Among::new("סטע", 65, 1),
    Among::new("עטע", 65, 1),
    Among::new("יע", 64, -1),
    Among::new("עלע", 64, 1),
    Among::new("ענע", 64, 3),
    Among::new("טענע", 70, 4),
    Among::new("ער", -1, 1),
    Among::new("טער", 72, 4),
    Among::new("סטער", 73, 1),
    Among::new("עטער", 73, 1),
    Among::new("ענער", 72, 3),
    Among::new("טענער", 76, 4),
    Among::new("ות", -1, 32),
];

const A_5: &[Among] = &[
    Among::new("ונג", -1, 1),
    Among::new("שאפט", -1, 1),
    Among::new("הײט", -1, 1),
    Among::new("קײט", -1, 1),
    Among::new("יקײט", 3, 1),
    Among::new("ל", -1, 2),
];

const A_6: &[Among] = &[
    Among::new("יג", -1, 1),
    Among::new("יק", -1, 1),
    Among::new("דיק", 1, 1),
    Among::new("נדיק", 2, 1),
    Among::new("ענדיק", 3, 1),
    Among::new("בליק", 1, -1),
    Among::new("גליק", 1, -1),
    Among::new("ניק", 1, 1),
    Among::new("יש", -1, 1),
];

const G_NIKED: &[u8] = &[255, 155, 6];

const G_VOWEL: &[u8] = &[33, 2, 4, 0, 6];

const G_CONSONANT: &[u8] = &[239, 254, 253, 131];

/// The Snowball Yiddish stemmer, Lucene's
/// `org.tartarus.snowball.ext.YiddishStemmer`.
#[derive(Clone, Debug)]
pub struct YiddishStemmer {
    program: Program,
    i_p1: isize,
}

impl YiddishStemmer {
    /// Creates the stemmer, as `new YiddishStemmer()`.
    pub fn new() -> Self {
        YiddishStemmer {
            program: Program::new(),
            i_p1: 0,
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
        self.r_prelude();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        self.r_mark_regions();
        self.program.set_cursor(v_1);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        self.r_standard_suffix();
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

    /// Lucene's `r_R1`.
    fn r_r1(&mut self) -> bool {
        return self.i_p1 <= self.program.cursor();
    }

    /// Lucene's `r_R1plus3`.
    fn r_r1plus3(&mut self) -> bool {
        return self.i_p1 <= (self.program.cursor() + 3);
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut i_x: isize = 0;
        self.i_p1 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            self.program.set_bra();
            if !(self.program.eq_s("גע")) {
                self.program.set_cursor(v_1);
                break 'lab0;
            }
            self.program.set_ket();
            {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab1: {
                    'lab2: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab3: {
                            if !(self.program.eq_s("לט")) {
                                break 'lab3;
                            }
                            break 'lab2;
                        }
                        self.program.set_cursor(v_3);
                        'lab4: {
                            if !(self.program.eq_s("בנ")) {
                                break 'lab4;
                            }
                            break 'lab2;
                        }
                        self.program.set_cursor(v_3);
                        if self.program.cursor() < self.program.limit() {
                            break 'lab1;
                        }
                    }
                    self.program.set_cursor(v_1);
                    break 'lab0;
                }
                self.program.set_cursor(v_2);
            }
            self.program.slice_from("GE");
        }
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.cursor();
        'lab5: {
            if self.program.find_among(A_1) == 0 {
                self.program.set_cursor(v_4);
                break 'lab5;
            }
            'lab6: {
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.cursor();
                'lab7: {
                    #[allow(unused_mut)]
                    let mut v_6: isize = self.program.cursor();
                    'lab8: {
                        #[allow(unused_mut)]
                        let mut v_7: isize = self.program.cursor();
                        'lab9: {
                            if !(self.program.eq_s("צוגנ")) {
                                break 'lab9;
                            }
                            break 'lab8;
                        }
                        self.program.set_cursor(v_7);
                        'lab10: {
                            if !(self.program.eq_s("צוקט")) {
                                break 'lab10;
                            }
                            break 'lab8;
                        }
                        self.program.set_cursor(v_7);
                        if !(self.program.eq_s("צוקנ")) {
                            break 'lab7;
                        }
                    }
                    if self.program.cursor() < self.program.limit() {
                        break 'lab7;
                    }
                    self.program.set_cursor(v_6);
                    break 'lab6;
                }
                self.program.set_cursor(v_5);
                'lab11: {
                    #[allow(unused_mut)]
                    let mut v_8: isize = self.program.cursor();
                    if !(self.program.eq_s("געבנ")) {
                        break 'lab11;
                    }
                    self.program.set_cursor(v_8);
                    break 'lab6;
                }
                self.program.set_cursor(v_5);
                'lab12: {
                    self.program.set_bra();
                    if !(self.program.eq_s("גע")) {
                        break 'lab12;
                    }
                    self.program.set_ket();
                    self.program.slice_from("GE");
                    break 'lab6;
                }
                self.program.set_cursor(v_5);
                self.program.set_bra();
                if !(self.program.eq_s("צו")) {
                    self.program.set_cursor(v_4);
                    break 'lab5;
                }
                self.program.set_ket();
                self.program.slice_from("TSU");
            }
        }
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.cursor();
        {
            #[allow(unused_mut)]
            let mut c: isize = self.program.cursor() + 3;
            if c > self.program.limit() {
                return false;
            }
            self.program.set_cursor(c);
        }
        i_x = self.program.cursor();
        self.program.set_cursor(v_9);
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.cursor();
        'lab13: {
            if self.program.find_among(A_2) == 0 {
                self.program.set_cursor(v_10);
                break 'lab13;
            }
        }
        {
            #[allow(unused_mut)]
            let mut v_11: isize = self.program.cursor();
            'lab14: {
                if !(self.program.in_grouping(G_CONSONANT, 1489, 1520)) {
                    break 'lab14;
                }
                if !(self.program.in_grouping(G_CONSONANT, 1489, 1520)) {
                    break 'lab14;
                }
                if !(self.program.in_grouping(G_CONSONANT, 1489, 1520)) {
                    break 'lab14;
                }
                self.i_p1 = self.program.cursor();
                return false;
            }
            self.program.set_cursor(v_11);
        }
        if !self.program.go_out_grouping(G_VOWEL, 1488, 1522) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_VOWEL, 1488, 1522) {
            return false;
        }
        self.i_p1 = self.program.cursor();
        'lab15: {
            if self.i_p1 >= i_x {
                break 'lab15;
            }
            self.i_p1 = i_x;
        }
        return true;
    }

    /// Lucene's `r_prelude`.
    fn r_prelude(&mut self) -> bool {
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
                                    {
                                        #[allow(unused_mut)]
                                        let mut v_4: isize = self.program.cursor();
                                        'lab4: {
                                            if !(self.program.eq_s("ּ")) {
                                                break 'lab4;
                                            }
                                            break 'lab3;
                                        }
                                        self.program.set_cursor(v_4);
                                    }
                                    self.program.slice_from("װ");
                                }
                                2 => {
                                    {
                                        #[allow(unused_mut)]
                                        let mut v_5: isize = self.program.cursor();
                                        'lab5: {
                                            if !(self.program.eq_s("ִ")) {
                                                break 'lab5;
                                            }
                                            break 'lab3;
                                        }
                                        self.program.set_cursor(v_5);
                                    }
                                    self.program.slice_from("ױ");
                                }
                                3 => {
                                    {
                                        #[allow(unused_mut)]
                                        let mut v_6: isize = self.program.cursor();
                                        'lab6: {
                                            if !(self.program.eq_s("ִ")) {
                                                break 'lab6;
                                            }
                                            break 'lab3;
                                        }
                                        self.program.set_cursor(v_6);
                                    }
                                    self.program.slice_from("ײ");
                                }
                                4 => {
                                    self.program.slice_from("כ");
                                }
                                5 => {
                                    self.program.slice_from("מ");
                                }
                                6 => {
                                    self.program.slice_from("נ");
                                }
                                7 => {
                                    self.program.slice_from("פ");
                                }
                                8 => {
                                    self.program.slice_from("צ");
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
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.cursor();
        'lab7: {
            '__loop2: loop {
                #[allow(unused_mut)]
                let mut v_8: isize = self.program.cursor();
                'lab8: {
                    'golab9: loop {
                        #[allow(unused_mut)]
                        let mut v_9: isize = self.program.cursor();
                        'lab10: {
                            self.program.set_bra();
                            if !(self.program.in_grouping(G_NIKED, 1456, 1474)) {
                                break 'lab10;
                            }
                            self.program.set_ket();
                            self.program.slice_del();
                            self.program.set_cursor(v_9);
                            break 'golab9;
                        }
                        self.program.set_cursor(v_9);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab8;
                        }
                        self.program.inc_cursor();
                    }
                    continue '__loop2;
                }
                self.program.set_cursor(v_8);
                break;
            }
        }
        self.program.set_cursor(v_7);
        return true;
    }

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            among_var = self.program.find_among_b(A_4);
            if among_var == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            match among_var {
                1 => {
                    if !self.r_r1() {
                        break 'lab0;
                    }
                    self.program.slice_del();
                }
                2 => {
                    if !self.r_r1() {
                        break 'lab0;
                    }
                    self.program.slice_from("יע");
                }
                3 => {
                    if !self.r_r1() {
                        break 'lab0;
                    }
                    self.program.slice_del();
                    self.program.set_ket();
                    among_var = self.program.find_among_b(A_3);
                    if among_var == 0 {
                        break 'lab0;
                    }
                    self.program.set_bra();
                    match among_var {
                        1 => {
                            self.program.slice_from("גײ");
                        }
                        2 => {
                            self.program.slice_from("נעמ");
                        }
                        3 => {
                            self.program.slice_from("מײד");
                        }
                        4 => {
                            self.program.slice_from("בײט");
                        }
                        5 => {
                            self.program.slice_from("בײס");
                        }
                        6 => {
                            self.program.slice_from("װײז");
                        }
                        7 => {
                            self.program.slice_from("טרײב");
                        }
                        8 => {
                            self.program.slice_from("לײט");
                        }
                        9 => {
                            self.program.slice_from("קלײב");
                        }
                        10 => {
                            self.program.slice_from("רײב");
                        }
                        11 => {
                            self.program.slice_from("רײס");
                        }
                        12 => {
                            self.program.slice_from("שװײג");
                        }
                        13 => {
                            self.program.slice_from("שמײס");
                        }
                        14 => {
                            self.program.slice_from("שנײד");
                        }
                        15 => {
                            self.program.slice_from("שרײב");
                        }
                        16 => {
                            self.program.slice_from("בינד");
                        }
                        17 => {
                            self.program.slice_from("װיטש");
                        }
                        18 => {
                            self.program.slice_from("זינג");
                        }
                        19 => {
                            self.program.slice_from("טרינק");
                        }
                        20 => {
                            self.program.slice_from("צװינג");
                        }
                        21 => {
                            self.program.slice_from("שלינג");
                        }
                        22 => {
                            self.program.slice_from("בײג");
                        }
                        23 => {
                            self.program.slice_from("הײב");
                        }
                        24 => {
                            self.program.slice_from("פארליר");
                        }
                        25 => {
                            self.program.slice_from("שטײ");
                        }
                        26 => {
                            self.program.slice_from("שװער");
                        }
                        _ => {}
                    }
                }
                4 => {
                    'lab1: {
                        #[allow(unused_mut)]
                        let mut v_2: isize = self.program.limit() - self.program.cursor();
                        'lab2: {
                            if !self.r_r1() {
                                break 'lab2;
                            }
                            self.program.slice_del();
                            break 'lab1;
                        }
                        self.program.set_cursor(self.program.limit() - v_2);
                        self.program.slice_from("ט");
                    }
                    self.program.set_ket();
                    if !(self.program.eq_s_b("בראכ")) {
                        break 'lab0;
                    }
                    #[allow(unused_mut)]
                    let mut v_3: isize = self.program.limit() - self.program.cursor();
                    'lab3: {
                        if !(self.program.eq_s_b("גע")) {
                            self.program.set_cursor(self.program.limit() - v_3);
                            break 'lab3;
                        }
                    }
                    self.program.set_bra();
                    self.program.slice_from("ברענג");
                }
                5 => {
                    self.program.slice_from("גײ");
                }
                6 => {
                    self.program.slice_from("נעמ");
                }
                7 => {
                    self.program.slice_from("שרײב");
                }
                8 => {
                    self.program.slice_from("מײד");
                }
                9 => {
                    self.program.slice_from("בײט");
                }
                10 => {
                    self.program.slice_from("בײס");
                }
                11 => {
                    self.program.slice_from("װײז");
                }
                12 => {
                    self.program.slice_from("טרײב");
                }
                13 => {
                    self.program.slice_from("לײט");
                }
                14 => {
                    self.program.slice_from("קלײב");
                }
                15 => {
                    self.program.slice_from("רײב");
                }
                16 => {
                    self.program.slice_from("רײס");
                }
                17 => {
                    self.program.slice_from("שװײג");
                }
                18 => {
                    self.program.slice_from("שמײס");
                }
                19 => {
                    self.program.slice_from("שנײד");
                }
                20 => {
                    self.program.slice_from("בינד");
                }
                21 => {
                    self.program.slice_from("װיטש");
                }
                22 => {
                    self.program.slice_from("זינג");
                }
                23 => {
                    self.program.slice_from("טרינק");
                }
                24 => {
                    self.program.slice_from("צװינג");
                }
                25 => {
                    self.program.slice_from("שלינג");
                }
                26 => {
                    self.program.slice_from("בײג");
                }
                27 => {
                    self.program.slice_from("הײב");
                }
                28 => {
                    self.program.slice_from("פארליר");
                }
                29 => {
                    self.program.slice_from("שטײ");
                }
                30 => {
                    self.program.slice_from("שװער");
                }
                31 => {
                    self.program.slice_from("ברענג");
                }
                32 => {
                    if !self.r_r1() {
                        break 'lab0;
                    }
                    self.program.slice_from("ה");
                }
                33 => 'lab4: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    'lab5: {
                        'lab6: {
                            #[allow(unused_mut)]
                            let mut v_5: isize = self.program.limit() - self.program.cursor();
                            'lab7: {
                                if !(self.program.eq_s_b("ג")) {
                                    break 'lab7;
                                }
                                break 'lab6;
                            }
                            self.program.set_cursor(self.program.limit() - v_5);
                            if !(self.program.eq_s_b("ש")) {
                                break 'lab5;
                            }
                        }
                        #[allow(unused_mut)]
                        let mut v_6: isize = self.program.limit() - self.program.cursor();
                        'lab8: {
                            if !self.r_r1plus3() {
                                self.program.set_cursor(self.program.limit() - v_6);
                                break 'lab8;
                            }
                            self.program.slice_from("יס");
                        }
                        break 'lab4;
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                    if !self.r_r1() {
                        break 'lab0;
                    }
                    self.program.slice_del();
                }
                _ => {}
            }
        }
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        'lab9: {
            self.program.set_ket();
            among_var = self.program.find_among_b(A_5);
            if among_var == 0 {
                break 'lab9;
            }
            self.program.set_bra();
            match among_var {
                1 => {
                    if !self.r_r1() {
                        break 'lab9;
                    }
                    self.program.slice_del();
                }
                2 => {
                    if !self.r_r1() {
                        break 'lab9;
                    }
                    if !(self.program.in_grouping_b(G_CONSONANT, 1489, 1520)) {
                        break 'lab9;
                    }
                    self.program.slice_del();
                }
                _ => {}
            }
        }
        self.program.set_cursor(self.program.limit() - v_7);
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.limit() - self.program.cursor();
        'lab10: {
            self.program.set_ket();
            among_var = self.program.find_among_b(A_6);
            if among_var == 0 {
                break 'lab10;
            }
            self.program.set_bra();
            match among_var {
                1 => {
                    if !self.r_r1() {
                        break 'lab10;
                    }
                    self.program.slice_del();
                }
                _ => {}
            }
        }
        self.program.set_cursor(self.program.limit() - v_8);
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.limit() - self.program.cursor();
        'lab11: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_10: isize = self.program.limit() - self.program.cursor();
                'lab12: {
                    'golab13: loop {
                        #[allow(unused_mut)]
                        let mut v_11: isize = self.program.limit() - self.program.cursor();
                        'lab14: {
                            self.program.set_ket();
                            'lab15: {
                                #[allow(unused_mut)]
                                let mut v_12: isize = self.program.limit() - self.program.cursor();
                                'lab16: {
                                    if !(self.program.eq_s_b("GE")) {
                                        break 'lab16;
                                    }
                                    break 'lab15;
                                }
                                self.program.set_cursor(self.program.limit() - v_12);
                                if !(self.program.eq_s_b("TSU")) {
                                    break 'lab14;
                                }
                            }
                            self.program.set_bra();
                            self.program.slice_del();
                            self.program.set_cursor(self.program.limit() - v_11);
                            break 'golab13;
                        }
                        self.program.set_cursor(self.program.limit() - v_11);
                        if self.program.cursor() <= self.program.limit_backward() {
                            break 'lab12;
                        }
                        self.program.dec_cursor();
                    }
                    continue '__loop1;
                }
                self.program.set_cursor(self.program.limit() - v_10);
                break;
            }
        }
        self.program.set_cursor(self.program.limit() - v_9);
        return true;
    }
}

impl Default for YiddishStemmer {
    fn default() -> Self {
        YiddishStemmer::new()
    }
}
