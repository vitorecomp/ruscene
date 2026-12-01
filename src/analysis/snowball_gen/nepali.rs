//! The Snowball Nepali stemmer, Lucene's
//! `org.tartarus.snowball.ext.NepaliStemmer`.
//!
//! Generated from Lucene's `NepaliStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::nepali`. The `Among`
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
    Among::new("लाइ", -1, 1),
    Among::new("लाई", -1, 1),
    Among::new("सँग", -1, 1),
    Among::new("संग", -1, 1),
    Among::new("मार्फत", -1, 1),
    Among::new("रत", -1, 1),
    Among::new("का", -1, 2),
    Among::new("मा", -1, 1),
    Among::new("द्वारा", -1, 1),
    Among::new("कि", -1, 2),
    Among::new("पछि", -1, 1),
    Among::new("की", -1, 2),
    Among::new("ले", -1, 1),
    Among::new("कै", -1, 2),
    Among::new("सँगै", -1, 1),
    Among::new("मै", -1, 1),
    Among::new("को", -1, 2),
];

const A_1: &[Among] = &[
    Among::new("ँ", -1, 1),
    Among::new("ं", -1, 1),
    Among::new("ै", -1, 2),
];

const A_2: &[Among] = &[
    Among::new("थिए", -1, 1),
    Among::new("छ", -1, 1),
    Among::new("इछ", 1, 1),
    Among::new("एछ", 1, 1),
    Among::new("िछ", 1, 1),
    Among::new("ेछ", 1, 1),
    Among::new("नेछ", 5, 1),
    Among::new("हुनेछ", 6, 1),
    Among::new("इन्छ", 1, 1),
    Among::new("िन्छ", 1, 1),
    Among::new("हुन्छ", 1, 1),
    Among::new("एका", -1, 1),
    Among::new("इएका", 11, 1),
    Among::new("िएका", 11, 1),
    Among::new("ेका", -1, 1),
    Among::new("नेका", 14, 1),
    Among::new("दा", -1, 1),
    Among::new("इदा", 16, 1),
    Among::new("िदा", 16, 1),
    Among::new("देखि", -1, 1),
    Among::new("माथि", -1, 1),
    Among::new("एकी", -1, 1),
    Among::new("इएकी", 21, 1),
    Among::new("िएकी", 21, 1),
    Among::new("ेकी", -1, 1),
    Among::new("देखी", -1, 1),
    Among::new("थी", -1, 1),
    Among::new("दी", -1, 1),
    Among::new("छु", -1, 1),
    Among::new("एछु", 28, 1),
    Among::new("ेछु", 28, 1),
    Among::new("नेछु", 30, 1),
    Among::new("नु", -1, 1),
    Among::new("हरु", -1, 1),
    Among::new("हरू", -1, 1),
    Among::new("छे", -1, 1),
    Among::new("थे", -1, 1),
    Among::new("ने", -1, 1),
    Among::new("एकै", -1, 1),
    Among::new("ेकै", -1, 1),
    Among::new("नेकै", 39, 1),
    Among::new("दै", -1, 1),
    Among::new("इदै", 41, 1),
    Among::new("िदै", 41, 1),
    Among::new("एको", -1, 1),
    Among::new("इएको", 44, 1),
    Among::new("िएको", 44, 1),
    Among::new("ेको", -1, 1),
    Among::new("नेको", 47, 1),
    Among::new("दो", -1, 1),
    Among::new("इदो", 49, 1),
    Among::new("िदो", 49, 1),
    Among::new("यो", -1, 1),
    Among::new("इयो", 52, 1),
    Among::new("भयो", 52, 1),
    Among::new("ियो", 52, 1),
    Among::new("थियो", 55, 1),
    Among::new("दियो", 55, 1),
    Among::new("थ्यो", 52, 1),
    Among::new("छौ", -1, 1),
    Among::new("इछौ", 59, 1),
    Among::new("एछौ", 59, 1),
    Among::new("िछौ", 59, 1),
    Among::new("ेछौ", 59, 1),
    Among::new("नेछौ", 63, 1),
    Among::new("यौ", -1, 1),
    Among::new("थियौ", 65, 1),
    Among::new("छ्यौ", 65, 1),
    Among::new("थ्यौ", 65, 1),
    Among::new("छन्", -1, 1),
    Among::new("इछन्", 69, 1),
    Among::new("एछन्", 69, 1),
    Among::new("िछन्", 69, 1),
    Among::new("ेछन्", 69, 1),
    Among::new("नेछन्", 73, 1),
    Among::new("लान्", -1, 1),
    Among::new("छिन्", -1, 1),
    Among::new("थिन्", -1, 1),
    Among::new("पर्", -1, 1),
    Among::new("इस्", -1, 1),
    Among::new("थिइस्", 79, 1),
    Among::new("छस्", -1, 1),
    Among::new("इछस्", 81, 1),
    Among::new("एछस्", 81, 1),
    Among::new("िछस्", 81, 1),
    Among::new("ेछस्", 81, 1),
    Among::new("नेछस्", 85, 1),
    Among::new("िस्", -1, 1),
    Among::new("थिस्", 87, 1),
    Among::new("छेस्", -1, 1),
    Among::new("होस्", -1, 1),
];

/// The Snowball Nepali stemmer, Lucene's
/// `org.tartarus.snowball.ext.NepaliStemmer`.
#[derive(Clone, Debug)]
pub struct NepaliStemmer {
    program: Program,
}

impl NepaliStemmer {
    /// Creates the stemmer, as `new NepaliStemmer()`.
    pub fn new() -> Self {
        NepaliStemmer {
            program: Program::new(),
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
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.r_remove_category_1();
        self.program.set_cursor(self.program.limit() - v_1);
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                self.r_remove_category_2();
                self.program.set_cursor(self.program.limit() - v_3);
                if !self.r_remove_category_3() {
                    break 'lab0;
                }
                continue '__loop1;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            break;
        }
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

    /// Lucene's `r_remove_category_1`.
    fn r_remove_category_1(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_0);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => 'lab0: {
                #[allow(unused_mut)]
                let mut v_1: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    if !(self.program.eq_s_b("ए")) {
                        break 'lab1;
                    }
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                'lab2: {
                    if !(self.program.eq_s_b("े")) {
                        break 'lab2;
                    }
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_1);
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_remove_category_2`.
    fn r_remove_category_2(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_1);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                'lab0: {
                    #[allow(unused_mut)]
                    let mut v_1: isize = self.program.limit() - self.program.cursor();
                    'lab1: {
                        if !(self.program.eq_s_b("यौ")) {
                            break 'lab1;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                    'lab2: {
                        if !(self.program.eq_s_b("छौ")) {
                            break 'lab2;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                    'lab3: {
                        if !(self.program.eq_s_b("नौ")) {
                            break 'lab3;
                        }
                        break 'lab0;
                    }
                    self.program.set_cursor(self.program.limit() - v_1);
                    if !(self.program.eq_s_b("थे")) {
                        return false;
                    }
                }
                self.program.slice_del();
            }
            2 => {
                if !(self.program.eq_s_b("त्र")) {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_remove_category_3`.
    fn r_remove_category_3(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_2) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }
}

impl Default for NepaliStemmer {
    fn default() -> Self {
        NepaliStemmer::new()
    }
}
