//! The Snowball Lithuanian stemmer, Lucene's
//! `org.tartarus.snowball.ext.LithuanianStemmer`.
//!
//! Generated from Lucene's `LithuanianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::lithuanian`. The `Among`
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
    Among::new("a", -1, -1),
    Among::new("ia", 0, -1),
    Among::new("osna", 0, -1),
    Among::new("iosna", 2, -1),
    Among::new("uosna", 2, -1),
    Among::new("iuosna", 4, -1),
    Among::new("ysna", 0, -1),
    Among::new("ėsna", 0, -1),
    Among::new("e", -1, -1),
    Among::new("ie", 8, -1),
    Among::new("enie", 9, -1),
    Among::new("oje", 8, -1),
    Among::new("ioje", 11, -1),
    Among::new("uje", 8, -1),
    Among::new("iuje", 13, -1),
    Among::new("yje", 8, -1),
    Among::new("enyje", 15, -1),
    Among::new("ėje", 8, -1),
    Among::new("ame", 8, -1),
    Among::new("iame", 18, -1),
    Among::new("sime", 8, -1),
    Among::new("ome", 8, -1),
    Among::new("ėme", 8, -1),
    Among::new("tumėme", 22, -1),
    Among::new("ose", 8, -1),
    Among::new("iose", 24, -1),
    Among::new("uose", 24, -1),
    Among::new("iuose", 26, -1),
    Among::new("yse", 8, -1),
    Among::new("enyse", 28, -1),
    Among::new("ėse", 8, -1),
    Among::new("ate", 8, -1),
    Among::new("iate", 31, -1),
    Among::new("ite", 8, -1),
    Among::new("kite", 33, -1),
    Among::new("site", 33, -1),
    Among::new("ote", 8, -1),
    Among::new("tute", 8, -1),
    Among::new("ėte", 8, -1),
    Among::new("tumėte", 38, -1),
    Among::new("i", -1, -1),
    Among::new("ai", 40, -1),
    Among::new("iai", 41, -1),
    Among::new("ei", 40, -1),
    Among::new("tumei", 43, -1),
    Among::new("ki", 40, -1),
    Among::new("imi", 40, -1),
    Among::new("umi", 40, -1),
    Among::new("iumi", 47, -1),
    Among::new("si", 40, -1),
    Among::new("asi", 49, -1),
    Among::new("iasi", 50, -1),
    Among::new("esi", 49, -1),
    Among::new("iesi", 52, -1),
    Among::new("siesi", 53, -1),
    Among::new("isi", 49, -1),
    Among::new("aisi", 55, -1),
    Among::new("eisi", 55, -1),
    Among::new("tumeisi", 57, -1),
    Among::new("uisi", 55, -1),
    Among::new("osi", 49, -1),
    Among::new("ėjosi", 60, -1),
    Among::new("uosi", 60, -1),
    Among::new("iuosi", 62, -1),
    Among::new("siuosi", 63, -1),
    Among::new("usi", 49, -1),
    Among::new("ausi", 65, -1),
    Among::new("čiausi", 66, -1),
    Among::new("ąsi", 49, -1),
    Among::new("ėsi", 49, -1),
    Among::new("ųsi", 49, -1),
    Among::new("tųsi", 70, -1),
    Among::new("ti", 40, -1),
    Among::new("enti", 72, -1),
    Among::new("inti", 72, -1),
    Among::new("oti", 72, -1),
    Among::new("ioti", 75, -1),
    Among::new("uoti", 75, -1),
    Among::new("iuoti", 77, -1),
    Among::new("auti", 72, -1),
    Among::new("iauti", 79, -1),
    Among::new("yti", 72, -1),
    Among::new("ėti", 72, -1),
    Among::new("telėti", 82, -1),
    Among::new("inėti", 82, -1),
    Among::new("terėti", 82, -1),
    Among::new("ui", 40, -1),
    Among::new("iui", 86, -1),
    Among::new("eniui", 87, -1),
    Among::new("oj", -1, -1),
    Among::new("ėj", -1, -1),
    Among::new("k", -1, -1),
    Among::new("am", -1, -1),
    Among::new("iam", 92, -1),
    Among::new("iem", -1, -1),
    Among::new("im", -1, -1),
    Among::new("sim", 95, -1),
    Among::new("om", -1, -1),
    Among::new("tum", -1, -1),
    Among::new("ėm", -1, -1),
    Among::new("tumėm", 99, -1),
    Among::new("an", -1, -1),
    Among::new("on", -1, -1),
    Among::new("ion", 102, -1),
    Among::new("un", -1, -1),
    Among::new("iun", 104, -1),
    Among::new("ėn", -1, -1),
    Among::new("o", -1, -1),
    Among::new("io", 107, -1),
    Among::new("enio", 108, -1),
    Among::new("ėjo", 107, -1),
    Among::new("uo", 107, -1),
    Among::new("s", -1, -1),
    Among::new("as", 112, -1),
    Among::new("ias", 113, -1),
    Among::new("es", 112, -1),
    Among::new("ies", 115, -1),
    Among::new("is", 112, -1),
    Among::new("ais", 117, -1),
    Among::new("iais", 118, -1),
    Among::new("tumeis", 117, -1),
    Among::new("imis", 117, -1),
    Among::new("enimis", 121, -1),
    Among::new("omis", 117, -1),
    Among::new("iomis", 123, -1),
    Among::new("umis", 117, -1),
    Among::new("ėmis", 117, -1),
    Among::new("enis", 117, -1),
    Among::new("asis", 117, -1),
    Among::new("ysis", 117, -1),
    Among::new("ams", 112, -1),
    Among::new("iams", 130, -1),
    Among::new("iems", 112, -1),
    Among::new("ims", 112, -1),
    Among::new("enims", 133, -1),
    Among::new("oms", 112, -1),
    Among::new("ioms", 135, -1),
    Among::new("ums", 112, -1),
    Among::new("ėms", 112, -1),
    Among::new("ens", 112, -1),
    Among::new("os", 112, -1),
    Among::new("ios", 140, -1),
    Among::new("uos", 140, -1),
    Among::new("iuos", 142, -1),
    Among::new("us", 112, -1),
    Among::new("aus", 144, -1),
    Among::new("iaus", 145, -1),
    Among::new("ius", 144, -1),
    Among::new("ys", 112, -1),
    Among::new("enys", 148, -1),
    Among::new("ąs", 112, -1),
    Among::new("iąs", 150, -1),
    Among::new("ės", 112, -1),
    Among::new("amės", 152, -1),
    Among::new("iamės", 153, -1),
    Among::new("imės", 152, -1),
    Among::new("kimės", 155, -1),
    Among::new("simės", 155, -1),
    Among::new("omės", 152, -1),
    Among::new("ėmės", 152, -1),
    Among::new("tumėmės", 159, -1),
    Among::new("atės", 152, -1),
    Among::new("iatės", 161, -1),
    Among::new("sitės", 152, -1),
    Among::new("otės", 152, -1),
    Among::new("ėtės", 152, -1),
    Among::new("tumėtės", 165, -1),
    Among::new("įs", 112, -1),
    Among::new("ūs", 112, -1),
    Among::new("tųs", 112, -1),
    Among::new("at", -1, -1),
    Among::new("iat", 170, -1),
    Among::new("it", -1, -1),
    Among::new("sit", 172, -1),
    Among::new("ot", -1, -1),
    Among::new("ėt", -1, -1),
    Among::new("tumėt", 175, -1),
    Among::new("u", -1, -1),
    Among::new("au", 177, -1),
    Among::new("iau", 178, -1),
    Among::new("čiau", 179, -1),
    Among::new("iu", 177, -1),
    Among::new("eniu", 181, -1),
    Among::new("siu", 181, -1),
    Among::new("y", -1, -1),
    Among::new("ą", -1, -1),
    Among::new("ią", 185, -1),
    Among::new("ė", -1, -1),
    Among::new("ę", -1, -1),
    Among::new("į", -1, -1),
    Among::new("enį", 189, -1),
    Among::new("ų", -1, -1),
    Among::new("ių", 191, -1),
];

const A_1: &[Among] = &[
    Among::new("ing", -1, -1),
    Among::new("aj", -1, -1),
    Among::new("iaj", 1, -1),
    Among::new("iej", -1, -1),
    Among::new("oj", -1, -1),
    Among::new("ioj", 4, -1),
    Among::new("uoj", 4, -1),
    Among::new("iuoj", 6, -1),
    Among::new("auj", -1, -1),
    Among::new("ąj", -1, -1),
    Among::new("iąj", 9, -1),
    Among::new("ėj", -1, -1),
    Among::new("ųj", -1, -1),
    Among::new("iųj", 12, -1),
    Among::new("ok", -1, -1),
    Among::new("iok", 14, -1),
    Among::new("iuk", -1, -1),
    Among::new("uliuk", 16, -1),
    Among::new("učiuk", 16, -1),
    Among::new("išk", -1, -1),
    Among::new("iul", -1, -1),
    Among::new("yl", -1, -1),
    Among::new("ėl", -1, -1),
    Among::new("am", -1, -1),
    Among::new("dam", 23, -1),
    Among::new("jam", 23, -1),
    Among::new("zgan", -1, -1),
    Among::new("ain", -1, -1),
    Among::new("esn", -1, -1),
    Among::new("op", -1, -1),
    Among::new("iop", 29, -1),
    Among::new("ias", -1, -1),
    Among::new("ies", -1, -1),
    Among::new("ais", -1, -1),
    Among::new("iais", 33, -1),
    Among::new("os", -1, -1),
    Among::new("ios", 35, -1),
    Among::new("uos", 35, -1),
    Among::new("iuos", 37, -1),
    Among::new("aus", -1, -1),
    Among::new("iaus", 39, -1),
    Among::new("ąs", -1, -1),
    Among::new("iąs", 41, -1),
    Among::new("ęs", -1, -1),
    Among::new("utėait", -1, -1),
    Among::new("ant", -1, -1),
    Among::new("iant", 45, -1),
    Among::new("siant", 46, -1),
    Among::new("int", -1, -1),
    Among::new("ot", -1, -1),
    Among::new("uot", 49, -1),
    Among::new("iuot", 50, -1),
    Among::new("yt", -1, -1),
    Among::new("ėt", -1, -1),
    Among::new("ykšt", -1, -1),
    Among::new("iau", -1, -1),
    Among::new("dav", -1, -1),
    Among::new("sv", -1, -1),
    Among::new("šv", -1, -1),
    Among::new("ykšč", -1, -1),
    Among::new("ę", -1, -1),
    Among::new("ėję", 60, -1),
];

const A_2: &[Among] = &[
    Among::new("ojime", -1, 7),
    Among::new("ėjime", -1, 3),
    Among::new("avime", -1, 6),
    Among::new("okate", -1, 8),
    Among::new("aite", -1, 1),
    Among::new("uote", -1, 2),
    Among::new("asius", -1, 5),
    Among::new("okatės", -1, 8),
    Among::new("aitės", -1, 1),
    Among::new("uotės", -1, 2),
    Among::new("esiu", -1, 4),
];

const A_3: &[Among] = &[Among::new("č", -1, 1), Among::new("dž", -1, 2)];

const G_V: &[u8] = &[
    17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 0, 64, 1, 0, 64, 0, 0, 0, 0,
    0, 0, 0, 4, 4,
];

/// The Snowball Lithuanian stemmer, Lucene's
/// `org.tartarus.snowball.ext.LithuanianStemmer`.
#[derive(Clone, Debug)]
pub struct LithuanianStemmer {
    program: Program,
    i_p1: isize,
}

impl LithuanianStemmer {
    /// Creates the stemmer, as `new LithuanianStemmer()`.
    pub fn new() -> Self {
        LithuanianStemmer {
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
        self.i_p1 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.cursor();
            'lab1: {
                if !(self.program.eq_s("a")) {
                    self.program.set_cursor(v_2);
                    break 'lab1;
                }
                if self.program.length() <= 6 {
                    self.program.set_cursor(v_2);
                    break 'lab1;
                }
            }
            if !self.program.go_out_grouping(G_V, 97, 371) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 371) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_fix_conflicts();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_step1();
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_fix_chdz();
        self.program.set_cursor(self.program.limit() - v_5);
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.limit() - self.program.cursor();
        self.r_step2();
        self.program.set_cursor(self.program.limit() - v_6);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        self.r_fix_chdz();
        self.program.set_cursor(self.program.limit() - v_7);
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.limit() - self.program.cursor();
        self.r_fix_gd();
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

    /// Lucene's `r_fix_chdz`.
    fn r_fix_chdz(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_3);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("t");
            }
            2 => {
                self.program.slice_from("d");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_fix_conflicts`.
    fn r_fix_conflicts(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("aitė");
            }
            2 => {
                self.program.slice_from("uotė");
            }
            3 => {
                self.program.slice_from("ėjimas");
            }
            4 => {
                self.program.slice_from("esys");
            }
            5 => {
                self.program.slice_from("asys");
            }
            6 => {
                self.program.slice_from("avimas");
            }
            7 => {
                self.program.slice_from("ojimas");
            }
            8 => {
                self.program.slice_from("okatė");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_fix_gd`.
    fn r_fix_gd(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("gd")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_from("g");
        return true;
    }

    /// Lucene's `r_step1`.
    fn r_step1(&mut self) -> bool {
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        if self.program.find_among_b(A_0) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_step2`.
    fn r_step2(&mut self) -> bool {
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if self.program.cursor() < self.i_p1 {
                    break 'lab0;
                }
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit_backward();
                self.program.set_limit_backward(self.i_p1);
                self.program.set_ket();
                if self.program.find_among_b(A_1) == 0 {
                    self.program.set_limit_backward(v_2);
                    break 'lab0;
                }
                self.program.set_bra();
                self.program.set_limit_backward(v_2);
                self.program.slice_del();
                continue '__loop1;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            break;
        }
        return true;
    }
}

impl Default for LithuanianStemmer {
    fn default() -> Self {
        LithuanianStemmer::new()
    }
}
