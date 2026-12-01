//! The Snowball Basque stemmer, Lucene's
//! `org.tartarus.snowball.ext.BasqueStemmer`.
//!
//! Generated from Lucene's `BasqueStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::basque`. The `Among`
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
    Among::new("idea", -1, 1),
    Among::new("bidea", 0, 1),
    Among::new("kidea", 0, 1),
    Among::new("pidea", 0, 1),
    Among::new("kundea", -1, 1),
    Among::new("galea", -1, 1),
    Among::new("tailea", -1, 1),
    Among::new("tzailea", -1, 1),
    Among::new("gunea", -1, 1),
    Among::new("kunea", -1, 1),
    Among::new("tzaga", -1, 1),
    Among::new("gaia", -1, 1),
    Among::new("aldia", -1, 1),
    Among::new("taldia", 12, 1),
    Among::new("karia", -1, 1),
    Among::new("garria", -1, 2),
    Among::new("karria", -1, 1),
    Among::new("ka", -1, 1),
    Among::new("tzaka", 17, 1),
    Among::new("la", -1, 1),
    Among::new("mena", -1, 1),
    Among::new("pena", -1, 1),
    Among::new("kina", -1, 1),
    Among::new("ezina", -1, 1),
    Among::new("tezina", 23, 1),
    Among::new("kuna", -1, 1),
    Among::new("tuna", -1, 1),
    Among::new("kizuna", -1, 1),
    Among::new("era", -1, 1),
    Among::new("bera", 28, 1),
    Among::new("arabera", 29, -1),
    Among::new("kera", 28, 1),
    Among::new("pera", 28, 1),
    Among::new("orra", -1, 1),
    Among::new("korra", 33, 1),
    Among::new("dura", -1, 1),
    Among::new("gura", -1, 1),
    Among::new("kura", -1, 1),
    Among::new("tura", -1, 1),
    Among::new("eta", -1, 1),
    Among::new("keta", 39, 1),
    Among::new("gailua", -1, 1),
    Among::new("eza", -1, 1),
    Among::new("erreza", 42, 1),
    Among::new("tza", -1, 2),
    Among::new("gaitza", 44, 1),
    Among::new("kaitza", 44, 1),
    Among::new("kuntza", 44, 1),
    Among::new("ide", -1, 1),
    Among::new("bide", 48, 1),
    Among::new("kide", 48, 1),
    Among::new("pide", 48, 1),
    Among::new("kunde", -1, 1),
    Among::new("tzake", -1, 1),
    Among::new("tzeke", -1, 1),
    Among::new("le", -1, 1),
    Among::new("gale", 55, 1),
    Among::new("taile", 55, 1),
    Among::new("tzaile", 55, 1),
    Among::new("gune", -1, 1),
    Among::new("kune", -1, 1),
    Among::new("tze", -1, 1),
    Among::new("atze", 61, 1),
    Among::new("gai", -1, 1),
    Among::new("aldi", -1, 1),
    Among::new("taldi", 64, 1),
    Among::new("ki", -1, 1),
    Among::new("ari", -1, 1),
    Among::new("kari", 67, 1),
    Among::new("lari", 67, 1),
    Among::new("tari", 67, 1),
    Among::new("etari", 70, 1),
    Among::new("garri", -1, 2),
    Among::new("karri", -1, 1),
    Among::new("arazi", -1, 1),
    Among::new("tarazi", 74, 1),
    Among::new("an", -1, 1),
    Among::new("ean", 76, 1),
    Among::new("rean", 77, 1),
    Among::new("kan", 76, 1),
    Among::new("etan", 76, 1),
    Among::new("atseden", -1, -1),
    Among::new("men", -1, 1),
    Among::new("pen", -1, 1),
    Among::new("kin", -1, 1),
    Among::new("rekin", 84, 1),
    Among::new("ezin", -1, 1),
    Among::new("tezin", 86, 1),
    Among::new("tun", -1, 1),
    Among::new("kizun", -1, 1),
    Among::new("go", -1, 1),
    Among::new("ago", 90, 1),
    Among::new("tio", -1, 1),
    Among::new("dako", -1, 1),
    Among::new("or", -1, 1),
    Among::new("kor", 94, 1),
    Among::new("tzat", -1, 1),
    Among::new("du", -1, 1),
    Among::new("gailu", -1, 1),
    Among::new("tu", -1, 1),
    Among::new("atu", 99, 1),
    Among::new("aldatu", 100, 1),
    Among::new("tatu", 100, 1),
    Among::new("baditu", 99, -1),
    Among::new("ez", -1, 1),
    Among::new("errez", 104, 1),
    Among::new("tzez", 104, 1),
    Among::new("gaitz", -1, 1),
    Among::new("kaitz", -1, 1),
];

const A_1: &[Among] = &[
    Among::new("ada", -1, 1),
    Among::new("kada", 0, 1),
    Among::new("anda", -1, 1),
    Among::new("denda", -1, 1),
    Among::new("gabea", -1, 1),
    Among::new("kabea", -1, 1),
    Among::new("aldea", -1, 1),
    Among::new("kaldea", 6, 1),
    Among::new("taldea", 6, 1),
    Among::new("ordea", -1, 1),
    Among::new("zalea", -1, 1),
    Among::new("tzalea", 10, 1),
    Among::new("gilea", -1, 1),
    Among::new("emea", -1, 1),
    Among::new("kumea", -1, 1),
    Among::new("nea", -1, 1),
    Among::new("enea", 15, 1),
    Among::new("zionea", 15, 1),
    Among::new("unea", 15, 1),
    Among::new("gunea", 18, 1),
    Among::new("pea", -1, 1),
    Among::new("aurrea", -1, 1),
    Among::new("tea", -1, 1),
    Among::new("kotea", 22, 1),
    Among::new("artea", 22, 1),
    Among::new("ostea", 22, 1),
    Among::new("etxea", -1, 1),
    Among::new("ga", -1, 1),
    Among::new("anga", 27, 1),
    Among::new("gaia", -1, 1),
    Among::new("aldia", -1, 1),
    Among::new("taldia", 30, 1),
    Among::new("handia", -1, 1),
    Among::new("mendia", -1, 1),
    Among::new("geia", -1, 1),
    Among::new("egia", -1, 1),
    Among::new("degia", 35, 1),
    Among::new("tegia", 35, 1),
    Among::new("nahia", -1, 1),
    Among::new("ohia", -1, 1),
    Among::new("kia", -1, 1),
    Among::new("tokia", 40, 1),
    Among::new("oia", -1, 1),
    Among::new("koia", 42, 1),
    Among::new("aria", -1, 1),
    Among::new("karia", 44, 1),
    Among::new("laria", 44, 1),
    Among::new("taria", 44, 1),
    Among::new("eria", -1, 1),
    Among::new("keria", 48, 1),
    Among::new("teria", 48, 1),
    Among::new("garria", -1, 2),
    Among::new("larria", -1, 1),
    Among::new("kirria", -1, 1),
    Among::new("duria", -1, 1),
    Among::new("asia", -1, 1),
    Among::new("tia", -1, 1),
    Among::new("ezia", -1, 1),
    Among::new("bizia", -1, 1),
    Among::new("ontzia", -1, 1),
    Among::new("ka", -1, 1),
    Among::new("joka", 60, 3),
    Among::new("aurka", 60, -1),
    Among::new("ska", 60, 1),
    Among::new("xka", 60, 1),
    Among::new("zka", 60, 1),
    Among::new("gibela", -1, 1),
    Among::new("gela", -1, 1),
    Among::new("kaila", -1, 1),
    Among::new("skila", -1, 1),
    Among::new("tila", -1, 1),
    Among::new("ola", -1, 1),
    Among::new("na", -1, 1),
    Among::new("kana", 72, 1),
    Among::new("ena", 72, 1),
    Among::new("garrena", 74, 1),
    Among::new("gerrena", 74, 1),
    Among::new("urrena", 74, 1),
    Among::new("zaina", 72, 1),
    Among::new("tzaina", 78, 1),
    Among::new("kina", 72, 1),
    Among::new("mina", 72, 1),
    Among::new("garna", 72, 1),
    Among::new("una", 72, 1),
    Among::new("duna", 83, 1),
    Among::new("asuna", 83, 1),
    Among::new("tasuna", 85, 1),
    Among::new("ondoa", -1, 1),
    Among::new("kondoa", 87, 1),
    Among::new("ngoa", -1, 1),
    Among::new("zioa", -1, 1),
    Among::new("koa", -1, 1),
    Among::new("takoa", 91, 1),
    Among::new("zkoa", 91, 1),
    Among::new("noa", -1, 1),
    Among::new("zinoa", 94, 1),
    Among::new("aroa", -1, 1),
    Among::new("taroa", 96, 1),
    Among::new("zaroa", 96, 1),
    Among::new("eroa", -1, 1),
    Among::new("oroa", -1, 1),
    Among::new("osoa", -1, 1),
    Among::new("toa", -1, 1),
    Among::new("ttoa", 102, 1),
    Among::new("ztoa", 102, 1),
    Among::new("txoa", -1, 1),
    Among::new("tzoa", -1, 1),
    Among::new("ñoa", -1, 1),
    Among::new("ra", -1, 1),
    Among::new("ara", 108, 1),
    Among::new("dara", 109, 1),
    Among::new("liara", 109, 1),
    Among::new("tiara", 109, 1),
    Among::new("tara", 109, 1),
    Among::new("etara", 113, 1),
    Among::new("tzara", 109, 1),
    Among::new("bera", 108, 1),
    Among::new("kera", 108, 1),
    Among::new("pera", 108, 1),
    Among::new("ora", 108, 2),
    Among::new("tzarra", 108, 1),
    Among::new("korra", 108, 1),
    Among::new("tra", 108, 1),
    Among::new("sa", -1, 1),
    Among::new("osa", 123, 1),
    Among::new("ta", -1, 1),
    Among::new("eta", 125, 1),
    Among::new("keta", 126, 1),
    Among::new("sta", 125, 1),
    Among::new("dua", -1, 1),
    Among::new("mendua", 129, 1),
    Among::new("ordua", 129, 1),
    Among::new("lekua", -1, 1),
    Among::new("burua", -1, 1),
    Among::new("durua", -1, 1),
    Among::new("tsua", -1, 1),
    Among::new("tua", -1, 1),
    Among::new("mentua", 136, 1),
    Among::new("estua", 136, 1),
    Among::new("txua", -1, 1),
    Among::new("zua", -1, 1),
    Among::new("tzua", 140, 1),
    Among::new("za", -1, 1),
    Among::new("eza", 142, 1),
    Among::new("eroza", 142, 1),
    Among::new("tza", 142, 2),
    Among::new("koitza", 145, 1),
    Among::new("antza", 145, 1),
    Among::new("gintza", 145, 1),
    Among::new("kintza", 145, 1),
    Among::new("kuntza", 145, 1),
    Among::new("gabe", -1, 1),
    Among::new("kabe", -1, 1),
    Among::new("kide", -1, 1),
    Among::new("alde", -1, 1),
    Among::new("kalde", 154, 1),
    Among::new("talde", 154, 1),
    Among::new("orde", -1, 1),
    Among::new("ge", -1, 1),
    Among::new("zale", -1, 1),
    Among::new("tzale", 159, 1),
    Among::new("gile", -1, 1),
    Among::new("eme", -1, 1),
    Among::new("kume", -1, 1),
    Among::new("ne", -1, 1),
    Among::new("zione", 164, 1),
    Among::new("une", 164, 1),
    Among::new("gune", 166, 1),
    Among::new("pe", -1, 1),
    Among::new("aurre", -1, 1),
    Among::new("te", -1, 1),
    Among::new("kote", 170, 1),
    Among::new("arte", 170, 1),
    Among::new("oste", 170, 1),
    Among::new("etxe", -1, 1),
    Among::new("gai", -1, 1),
    Among::new("di", -1, 1),
    Among::new("aldi", 176, 1),
    Among::new("taldi", 177, 1),
    Among::new("geldi", 176, -1),
    Among::new("handi", 176, 1),
    Among::new("mendi", 176, 1),
    Among::new("gei", -1, 1),
    Among::new("egi", -1, 1),
    Among::new("degi", 183, 1),
    Among::new("tegi", 183, 1),
    Among::new("nahi", -1, 1),
    Among::new("ohi", -1, 1),
    Among::new("ki", -1, 1),
    Among::new("toki", 188, 1),
    Among::new("oi", -1, 1),
    Among::new("goi", 190, 1),
    Among::new("koi", 190, 1),
    Among::new("ari", -1, 1),
    Among::new("kari", 193, 1),
    Among::new("lari", 193, 1),
    Among::new("tari", 193, 1),
    Among::new("garri", -1, 2),
    Among::new("larri", -1, 1),
    Among::new("kirri", -1, 1),
    Among::new("duri", -1, 1),
    Among::new("asi", -1, 1),
    Among::new("ti", -1, 1),
    Among::new("ontzi", -1, 1),
    Among::new("ñi", -1, 1),
    Among::new("ak", -1, 1),
    Among::new("ek", -1, 1),
    Among::new("tarik", -1, 1),
    Among::new("gibel", -1, 1),
    Among::new("ail", -1, 1),
    Among::new("kail", 209, 1),
    Among::new("kan", -1, 1),
    Among::new("tan", -1, 1),
    Among::new("etan", 212, 1),
    Among::new("en", -1, 4),
    Among::new("ren", 214, 2),
    Among::new("garren", 215, 1),
    Among::new("gerren", 215, 1),
    Among::new("urren", 215, 1),
    Among::new("ten", 214, 4),
    Among::new("tzen", 214, 4),
    Among::new("zain", -1, 1),
    Among::new("tzain", 221, 1),
    Among::new("kin", -1, 1),
    Among::new("min", -1, 1),
    Among::new("dun", -1, 1),
    Among::new("asun", -1, 1),
    Among::new("tasun", 226, 1),
    Among::new("aizun", -1, 1),
    Among::new("ondo", -1, 1),
    Among::new("kondo", 229, 1),
    Among::new("go", -1, 1),
    Among::new("ngo", 231, 1),
    Among::new("zio", -1, 1),
    Among::new("ko", -1, 1),
    Among::new("trako", 234, 5),
    Among::new("tako", 234, 1),
    Among::new("etako", 236, 1),
    Among::new("eko", 234, 1),
    Among::new("tariko", 234, 1),
    Among::new("sko", 234, 1),
    Among::new("tuko", 234, 1),
    Among::new("minutuko", 241, 6),
    Among::new("zko", 234, 1),
    Among::new("no", -1, 1),
    Among::new("zino", 244, 1),
    Among::new("ro", -1, 1),
    Among::new("aro", 246, 1),
    Among::new("igaro", 247, -1),
    Among::new("taro", 247, 1),
    Among::new("zaro", 247, 1),
    Among::new("ero", 246, 1),
    Among::new("giro", 246, 1),
    Among::new("oro", 246, 1),
    Among::new("oso", -1, 1),
    Among::new("to", -1, 1),
    Among::new("tto", 255, 1),
    Among::new("zto", 255, 1),
    Among::new("txo", -1, 1),
    Among::new("tzo", -1, 1),
    Among::new("gintzo", 259, 1),
    Among::new("ño", -1, 1),
    Among::new("zp", -1, 1),
    Among::new("ar", -1, 1),
    Among::new("dar", 263, 1),
    Among::new("behar", 263, 1),
    Among::new("zehar", 263, -1),
    Among::new("liar", 263, 1),
    Among::new("tiar", 263, 1),
    Among::new("tar", 263, 1),
    Among::new("tzar", 263, 1),
    Among::new("or", -1, 2),
    Among::new("kor", 271, 1),
    Among::new("os", -1, 1),
    Among::new("ket", -1, 1),
    Among::new("du", -1, 1),
    Among::new("mendu", 275, 1),
    Among::new("ordu", 275, 1),
    Among::new("leku", -1, 1),
    Among::new("buru", -1, 2),
    Among::new("duru", -1, 1),
    Among::new("tsu", -1, 1),
    Among::new("tu", -1, 1),
    Among::new("tatu", 282, 4),
    Among::new("mentu", 282, 1),
    Among::new("estu", 282, 1),
    Among::new("txu", -1, 1),
    Among::new("zu", -1, 1),
    Among::new("tzu", 287, 1),
    Among::new("gintzu", 288, 1),
    Among::new("z", -1, 1),
    Among::new("ez", 290, 1),
    Among::new("eroz", 290, 1),
    Among::new("tz", 290, 1),
    Among::new("koitz", 293, 1),
];

const A_2: &[Among] = &[
    Among::new("zlea", -1, 2),
    Among::new("keria", -1, 1),
    Among::new("la", -1, 1),
    Among::new("era", -1, 1),
    Among::new("dade", -1, 1),
    Among::new("tade", -1, 1),
    Among::new("date", -1, 1),
    Among::new("tate", -1, 1),
    Among::new("gi", -1, 1),
    Among::new("ki", -1, 1),
    Among::new("ik", -1, 1),
    Among::new("lanik", 10, 1),
    Among::new("rik", 10, 1),
    Among::new("larik", 12, 1),
    Among::new("ztik", 10, 1),
    Among::new("go", -1, 1),
    Among::new("ro", -1, 1),
    Among::new("ero", 16, 1),
    Among::new("to", -1, 1),
];

const G_V: &[u8] = &[17, 65, 16];

/// The Snowball Basque stemmer, Lucene's
/// `org.tartarus.snowball.ext.BasqueStemmer`.
#[derive(Clone, Debug)]
pub struct BasqueStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
    i_pv: isize,
}

impl BasqueStemmer {
    /// Creates the stemmer, as `new BasqueStemmer()`.
    pub fn new() -> Self {
        BasqueStemmer {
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
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if !self.r_aditzak() {
                    break 'lab0;
                }
                continue '__loop1;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            break;
        }
        '__loop2: loop {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                if !self.r_izenak() {
                    break 'lab1;
                }
                continue '__loop2;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            break;
        }
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_adjetiboak();
        self.program.set_cursor(self.program.limit() - v_3);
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

    /// Lucene's `r_R2`.
    fn r_r2(&mut self) -> bool {
        return self.i_p2 <= self.program.cursor();
    }

    /// Lucene's `r_RV`.
    fn r_rv(&mut self) -> bool {
        return self.i_pv <= self.program.cursor();
    }

    /// Lucene's `r_aditzak`.
    fn r_aditzak(&mut self) -> bool {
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
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_adjetiboak`.
    fn r_adjetiboak(&mut self) -> bool {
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
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("z");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_izenak`.
    fn r_izenak(&mut self) -> bool {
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
                if !self.r_rv() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            3 => {
                self.program.slice_from("jok");
            }
            4 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
            }
            5 => {
                self.program.slice_from("tra");
            }
            6 => {
                self.program.slice_from("minutu");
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
                    if !(self.program.in_grouping(G_V, 97, 117)) {
                        break 'lab2;
                    }
                    'lab3: {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab4: {
                            if !(self.program.out_grouping(G_V, 97, 117)) {
                                break 'lab4;
                            }
                            if !self.program.go_out_grouping(G_V, 97, 117) {
                                break 'lab4;
                            }
                            self.program.inc_cursor();
                            break 'lab3;
                        }
                        self.program.set_cursor(v_3);
                        if !(self.program.in_grouping(G_V, 97, 117)) {
                            break 'lab2;
                        }
                        if !self.program.go_in_grouping(G_V, 97, 117) {
                            break 'lab2;
                        }
                        self.program.inc_cursor();
                    }
                    break 'lab1;
                }
                self.program.set_cursor(v_2);
                if !(self.program.out_grouping(G_V, 97, 117)) {
                    break 'lab0;
                }
                'lab5: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.cursor();
                    'lab6: {
                        if !(self.program.out_grouping(G_V, 97, 117)) {
                            break 'lab6;
                        }
                        if !self.program.go_out_grouping(G_V, 97, 117) {
                            break 'lab6;
                        }
                        self.program.inc_cursor();
                        break 'lab5;
                    }
                    self.program.set_cursor(v_4);
                    if !(self.program.in_grouping(G_V, 97, 117)) {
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
            if !self.program.go_out_grouping(G_V, 97, 117) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 117) {
                break 'lab7;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 117) {
                break 'lab7;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 117) {
                break 'lab7;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_5);
        return true;
    }
}

impl Default for BasqueStemmer {
    fn default() -> Self {
        BasqueStemmer::new()
    }
}
