//! The Snowball Estonian stemmer, Lucene's
//! `org.tartarus.snowball.ext.EstonianStemmer`.
//!
//! Generated from Lucene's `EstonianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::estonian`. The `Among`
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

const A_0: &[Among] = &[Among::new("gi", -1, 1), Among::new("ki", -1, 2)];

const A_1: &[Among] = &[
    Among::new("da", -1, 3),
    Among::new("mata", -1, 1),
    Among::new("b", -1, 3),
    Among::new("ksid", -1, 1),
    Among::new("nuksid", 3, 1),
    Among::new("me", -1, 3),
    Among::new("sime", 5, 1),
    Among::new("ksime", 6, 1),
    Among::new("nuksime", 7, 1),
    Among::new("akse", -1, 2),
    Among::new("dakse", 9, 1),
    Among::new("takse", 9, 1),
    Among::new("site", -1, 1),
    Among::new("ksite", 12, 1),
    Among::new("nuksite", 13, 1),
    Among::new("n", -1, 3),
    Among::new("sin", 15, 1),
    Among::new("ksin", 16, 1),
    Among::new("nuksin", 17, 1),
    Among::new("daks", -1, 1),
    Among::new("taks", -1, 1),
];

const A_2: &[Among] = &[
    Among::new("aa", -1, -1),
    Among::new("ee", -1, -1),
    Among::new("ii", -1, -1),
    Among::new("oo", -1, -1),
    Among::new("uu", -1, -1),
    Among::new("ää", -1, -1),
    Among::new("õõ", -1, -1),
    Among::new("öö", -1, -1),
    Among::new("üü", -1, -1),
];

const A_3: &[Among] = &[
    Among::new("lane", -1, 1),
    Among::new("line", -1, 3),
    Among::new("mine", -1, 2),
    Among::new("lasse", -1, 1),
    Among::new("lisse", -1, 3),
    Among::new("misse", -1, 2),
    Among::new("lasi", -1, 1),
    Among::new("lisi", -1, 3),
    Among::new("misi", -1, 2),
    Among::new("last", -1, 1),
    Among::new("list", -1, 3),
    Among::new("mist", -1, 2),
];

const A_4: &[Among] = &[
    Among::new("ga", -1, 1),
    Among::new("ta", -1, 1),
    Among::new("le", -1, 1),
    Among::new("sse", -1, 1),
    Among::new("l", -1, 1),
    Among::new("s", -1, 1),
    Among::new("ks", 5, 1),
    Among::new("t", -1, 2),
    Among::new("lt", 7, 1),
    Among::new("st", 7, 1),
];

const A_5: &[Among] = &[
    Among::new("", -1, 2),
    Among::new("las", 0, 1),
    Among::new("lis", 0, 1),
    Among::new("mis", 0, 1),
    Among::new("t", 0, -1),
];

const A_6: &[Among] = &[
    Among::new("d", -1, 4),
    Among::new("sid", 0, 2),
    Among::new("de", -1, 4),
    Among::new("ikkude", 2, 1),
    Among::new("ike", -1, 1),
    Among::new("ikke", -1, 1),
    Among::new("te", -1, 3),
];

const A_7: &[Among] = &[
    Among::new("va", -1, -1),
    Among::new("du", -1, -1),
    Among::new("nu", -1, -1),
    Among::new("tu", -1, -1),
];

const A_8: &[Among] = &[
    Among::new("kk", -1, 1),
    Among::new("pp", -1, 2),
    Among::new("tt", -1, 3),
];

const A_9: &[Among] = &[
    Among::new("ma", -1, 2),
    Among::new("mai", -1, 1),
    Among::new("m", -1, 1),
];

const A_10: &[Among] = &[
    Among::new("joob", -1, 1),
    Among::new("jood", -1, 1),
    Among::new("joodakse", 1, 1),
    Among::new("jooma", -1, 1),
    Among::new("joomata", 3, 1),
    Among::new("joome", -1, 1),
    Among::new("joon", -1, 1),
    Among::new("joote", -1, 1),
    Among::new("joovad", -1, 1),
    Among::new("juua", -1, 1),
    Among::new("juuakse", 9, 1),
    Among::new("jäi", -1, 12),
    Among::new("jäid", 11, 12),
    Among::new("jäime", 11, 12),
    Among::new("jäin", 11, 12),
    Among::new("jäite", 11, 12),
    Among::new("jääb", -1, 12),
    Among::new("jääd", -1, 12),
    Among::new("jääda", 17, 12),
    Among::new("jäädakse", 18, 12),
    Among::new("jäädi", 17, 12),
    Among::new("jääks", -1, 12),
    Among::new("jääksid", 21, 12),
    Among::new("jääksime", 21, 12),
    Among::new("jääksin", 21, 12),
    Among::new("jääksite", 21, 12),
    Among::new("jääma", -1, 12),
    Among::new("jäämata", 26, 12),
    Among::new("jääme", -1, 12),
    Among::new("jään", -1, 12),
    Among::new("jääte", -1, 12),
    Among::new("jäävad", -1, 12),
    Among::new("jõi", -1, 1),
    Among::new("jõid", 32, 1),
    Among::new("jõime", 32, 1),
    Among::new("jõin", 32, 1),
    Among::new("jõite", 32, 1),
    Among::new("keeb", -1, 4),
    Among::new("keed", -1, 4),
    Among::new("keedakse", 38, 4),
    Among::new("keeks", -1, 4),
    Among::new("keeksid", 40, 4),
    Among::new("keeksime", 40, 4),
    Among::new("keeksin", 40, 4),
    Among::new("keeksite", 40, 4),
    Among::new("keema", -1, 4),
    Among::new("keemata", 45, 4),
    Among::new("keeme", -1, 4),
    Among::new("keen", -1, 4),
    Among::new("kees", -1, 4),
    Among::new("keeta", -1, 4),
    Among::new("keete", -1, 4),
    Among::new("keevad", -1, 4),
    Among::new("käia", -1, 8),
    Among::new("käiakse", 53, 8),
    Among::new("käib", -1, 8),
    Among::new("käid", -1, 8),
    Among::new("käidi", 56, 8),
    Among::new("käiks", -1, 8),
    Among::new("käiksid", 58, 8),
    Among::new("käiksime", 58, 8),
    Among::new("käiksin", 58, 8),
    Among::new("käiksite", 58, 8),
    Among::new("käima", -1, 8),
    Among::new("käimata", 63, 8),
    Among::new("käime", -1, 8),
    Among::new("käin", -1, 8),
    Among::new("käis", -1, 8),
    Among::new("käite", -1, 8),
    Among::new("käivad", -1, 8),
    Among::new("laob", -1, 16),
    Among::new("laod", -1, 16),
    Among::new("laoks", -1, 16),
    Among::new("laoksid", 72, 16),
    Among::new("laoksime", 72, 16),
    Among::new("laoksin", 72, 16),
    Among::new("laoksite", 72, 16),
    Among::new("laome", -1, 16),
    Among::new("laon", -1, 16),
    Among::new("laote", -1, 16),
    Among::new("laovad", -1, 16),
    Among::new("loeb", -1, 14),
    Among::new("loed", -1, 14),
    Among::new("loeks", -1, 14),
    Among::new("loeksid", 83, 14),
    Among::new("loeksime", 83, 14),
    Among::new("loeksin", 83, 14),
    Among::new("loeksite", 83, 14),
    Among::new("loeme", -1, 14),
    Among::new("loen", -1, 14),
    Among::new("loete", -1, 14),
    Among::new("loevad", -1, 14),
    Among::new("loob", -1, 7),
    Among::new("lood", -1, 7),
    Among::new("loodi", 93, 7),
    Among::new("looks", -1, 7),
    Among::new("looksid", 95, 7),
    Among::new("looksime", 95, 7),
    Among::new("looksin", 95, 7),
    Among::new("looksite", 95, 7),
    Among::new("looma", -1, 7),
    Among::new("loomata", 100, 7),
    Among::new("loome", -1, 7),
    Among::new("loon", -1, 7),
    Among::new("loote", -1, 7),
    Among::new("loovad", -1, 7),
    Among::new("luua", -1, 7),
    Among::new("luuakse", 106, 7),
    Among::new("lõi", -1, 6),
    Among::new("lõid", 108, 6),
    Among::new("lõime", 108, 6),
    Among::new("lõin", 108, 6),
    Among::new("lõite", 108, 6),
    Among::new("lööb", -1, 5),
    Among::new("lööd", -1, 5),
    Among::new("löödakse", 114, 5),
    Among::new("löödi", 114, 5),
    Among::new("lööks", -1, 5),
    Among::new("lööksid", 117, 5),
    Among::new("lööksime", 117, 5),
    Among::new("lööksin", 117, 5),
    Among::new("lööksite", 117, 5),
    Among::new("lööma", -1, 5),
    Among::new("löömata", 122, 5),
    Among::new("lööme", -1, 5),
    Among::new("löön", -1, 5),
    Among::new("lööte", -1, 5),
    Among::new("löövad", -1, 5),
    Among::new("lüüa", -1, 5),
    Among::new("lüüakse", 128, 5),
    Among::new("müüa", -1, 13),
    Among::new("müüakse", 130, 13),
    Among::new("müüb", -1, 13),
    Among::new("müüd", -1, 13),
    Among::new("müüdi", 133, 13),
    Among::new("müüks", -1, 13),
    Among::new("müüksid", 135, 13),
    Among::new("müüksime", 135, 13),
    Among::new("müüksin", 135, 13),
    Among::new("müüksite", 135, 13),
    Among::new("müüma", -1, 13),
    Among::new("müümata", 140, 13),
    Among::new("müüme", -1, 13),
    Among::new("müün", -1, 13),
    Among::new("müüs", -1, 13),
    Among::new("müüte", -1, 13),
    Among::new("müüvad", -1, 13),
    Among::new("näeb", -1, 18),
    Among::new("näed", -1, 18),
    Among::new("näeks", -1, 18),
    Among::new("näeksid", 149, 18),
    Among::new("näeksime", 149, 18),
    Among::new("näeksin", 149, 18),
    Among::new("näeksite", 149, 18),
    Among::new("näeme", -1, 18),
    Among::new("näen", -1, 18),
    Among::new("näete", -1, 18),
    Among::new("näevad", -1, 18),
    Among::new("nägema", -1, 18),
    Among::new("nägemata", 158, 18),
    Among::new("näha", -1, 18),
    Among::new("nähakse", 160, 18),
    Among::new("nähti", -1, 18),
    Among::new("põeb", -1, 15),
    Among::new("põed", -1, 15),
    Among::new("põeks", -1, 15),
    Among::new("põeksid", 165, 15),
    Among::new("põeksime", 165, 15),
    Among::new("põeksin", 165, 15),
    Among::new("põeksite", 165, 15),
    Among::new("põeme", -1, 15),
    Among::new("põen", -1, 15),
    Among::new("põete", -1, 15),
    Among::new("põevad", -1, 15),
    Among::new("saab", -1, 2),
    Among::new("saad", -1, 2),
    Among::new("saada", 175, 2),
    Among::new("saadakse", 176, 2),
    Among::new("saadi", 175, 2),
    Among::new("saaks", -1, 2),
    Among::new("saaksid", 179, 2),
    Among::new("saaksime", 179, 2),
    Among::new("saaksin", 179, 2),
    Among::new("saaksite", 179, 2),
    Among::new("saama", -1, 2),
    Among::new("saamata", 184, 2),
    Among::new("saame", -1, 2),
    Among::new("saan", -1, 2),
    Among::new("saate", -1, 2),
    Among::new("saavad", -1, 2),
    Among::new("sai", -1, 2),
    Among::new("said", 190, 2),
    Among::new("saime", 190, 2),
    Among::new("sain", 190, 2),
    Among::new("saite", 190, 2),
    Among::new("sõi", -1, 9),
    Among::new("sõid", 195, 9),
    Among::new("sõime", 195, 9),
    Among::new("sõin", 195, 9),
    Among::new("sõite", 195, 9),
    Among::new("sööb", -1, 9),
    Among::new("sööd", -1, 9),
    Among::new("söödakse", 201, 9),
    Among::new("söödi", 201, 9),
    Among::new("sööks", -1, 9),
    Among::new("sööksid", 204, 9),
    Among::new("sööksime", 204, 9),
    Among::new("sööksin", 204, 9),
    Among::new("sööksite", 204, 9),
    Among::new("sööma", -1, 9),
    Among::new("söömata", 209, 9),
    Among::new("sööme", -1, 9),
    Among::new("söön", -1, 9),
    Among::new("sööte", -1, 9),
    Among::new("söövad", -1, 9),
    Among::new("süüa", -1, 9),
    Among::new("süüakse", 215, 9),
    Among::new("teeb", -1, 17),
    Among::new("teed", -1, 17),
    Among::new("teeks", -1, 17),
    Among::new("teeksid", 219, 17),
    Among::new("teeksime", 219, 17),
    Among::new("teeksin", 219, 17),
    Among::new("teeksite", 219, 17),
    Among::new("teeme", -1, 17),
    Among::new("teen", -1, 17),
    Among::new("teete", -1, 17),
    Among::new("teevad", -1, 17),
    Among::new("tegema", -1, 17),
    Among::new("tegemata", 228, 17),
    Among::new("teha", -1, 17),
    Among::new("tehakse", 230, 17),
    Among::new("tehti", -1, 17),
    Among::new("toob", -1, 10),
    Among::new("tood", -1, 10),
    Among::new("toodi", 234, 10),
    Among::new("tooks", -1, 10),
    Among::new("tooksid", 236, 10),
    Among::new("tooksime", 236, 10),
    Among::new("tooksin", 236, 10),
    Among::new("tooksite", 236, 10),
    Among::new("tooma", -1, 10),
    Among::new("toomata", 241, 10),
    Among::new("toome", -1, 10),
    Among::new("toon", -1, 10),
    Among::new("toote", -1, 10),
    Among::new("toovad", -1, 10),
    Among::new("tuua", -1, 10),
    Among::new("tuuakse", 247, 10),
    Among::new("tõi", -1, 10),
    Among::new("tõid", 249, 10),
    Among::new("tõime", 249, 10),
    Among::new("tõin", 249, 10),
    Among::new("tõite", 249, 10),
    Among::new("viia", -1, 3),
    Among::new("viiakse", 254, 3),
    Among::new("viib", -1, 3),
    Among::new("viid", -1, 3),
    Among::new("viidi", 257, 3),
    Among::new("viiks", -1, 3),
    Among::new("viiksid", 259, 3),
    Among::new("viiksime", 259, 3),
    Among::new("viiksin", 259, 3),
    Among::new("viiksite", 259, 3),
    Among::new("viima", -1, 3),
    Among::new("viimata", 264, 3),
    Among::new("viime", -1, 3),
    Among::new("viin", -1, 3),
    Among::new("viisime", -1, 3),
    Among::new("viisin", -1, 3),
    Among::new("viisite", -1, 3),
    Among::new("viite", -1, 3),
    Among::new("viivad", -1, 3),
    Among::new("võib", -1, 11),
    Among::new("võid", -1, 11),
    Among::new("võida", 274, 11),
    Among::new("võidakse", 275, 11),
    Among::new("võidi", 274, 11),
    Among::new("võiks", -1, 11),
    Among::new("võiksid", 278, 11),
    Among::new("võiksime", 278, 11),
    Among::new("võiksin", 278, 11),
    Among::new("võiksite", 278, 11),
    Among::new("võima", -1, 11),
    Among::new("võimata", 283, 11),
    Among::new("võime", -1, 11),
    Among::new("võin", -1, 11),
    Among::new("võis", -1, 11),
    Among::new("võite", -1, 11),
    Among::new("võivad", -1, 11),
];

const G_V1: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 48, 8,
];

const G_RV: &[u8] = &[17, 65, 16];

const G_KI: &[u8] = &[
    117, 66, 6, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    128, 0, 0, 0, 16,
];

const G_GI: &[u8] = &[
    21, 123, 243, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 48, 8,
];

/// The Snowball Estonian stemmer, Lucene's
/// `org.tartarus.snowball.ext.EstonianStemmer`.
#[derive(Clone, Debug)]
pub struct EstonianStemmer {
    program: Program,
    i_p1: isize,
}

impl EstonianStemmer {
    /// Creates the stemmer, as `new EstonianStemmer()`.
    pub fn new() -> Self {
        EstonianStemmer {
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
        {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                if !self.r_verb_exceptions() {
                    break 'lab0;
                }
                return false;
            }
            self.program.set_cursor(v_1);
        }
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        self.r_mark_regions();
        self.program.set_cursor(v_2);
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_emphasis();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        'lab1: {
            'lab2: {
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.limit() - self.program.cursor();
                'lab3: {
                    if !self.r_verb() {
                        break 'lab3;
                    }
                    break 'lab2;
                }
                self.program.set_cursor(self.program.limit() - v_5);
                self.r_substantive();
            }
        }
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.limit() - self.program.cursor();
        self.r_undouble_kpt();
        self.program.set_cursor(self.program.limit() - v_6);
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

    /// Lucene's `r_LONGV`.
    fn r_longv(&mut self) -> bool {
        return self.program.find_among_b(A_2) != 0;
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
        among_var = self.program.find_among_b(A_4);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => 'lab0: {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab1: {
                    if !(self.program.in_grouping_b(G_RV, 97, 117)) {
                        break 'lab1;
                    }
                    break 'lab0;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                if !self.r_longv() {
                    return false;
                }
            }
            2 => {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                {
                    #[allow(unused_mut)]
                    let mut c: isize = self.program.cursor() - 4;
                    if c < self.program.limit_backward() {
                        return false;
                    }
                    self.program.set_cursor(c);
                }
                self.program.set_cursor(self.program.limit() - v_3);
            }
            _ => {}
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_degrees`.
    fn r_degrees(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_9);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                if !(self.program.in_grouping_b(G_RV, 97, 117)) {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_emphasis`.
    fn r_emphasis(&mut self) -> bool {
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
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        {
            #[allow(unused_mut)]
            let mut c: isize = self.program.cursor() - 4;
            if c < self.program.limit_backward() {
                return false;
            }
            self.program.set_cursor(c);
        }
        self.program.set_cursor(self.program.limit() - v_2);
        match among_var {
            1 => {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                if !(self.program.in_grouping_b(G_GI, 97, 252)) {
                    return false;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if !self.r_longv() {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                }
                self.program.slice_del();
            }
            2 => {
                if !(self.program.in_grouping_b(G_KI, 98, 382)) {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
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
        if !(self.program.eq_s_b("i")) {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        if !(self.program.in_grouping_b(G_RV, 97, 117)) {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.i_p1 = self.program.limit();
        if !self.program.go_out_grouping(G_V1, 97, 252) {
            return false;
        }
        self.program.inc_cursor();
        if !self.program.go_in_grouping(G_V1, 97, 252) {
            return false;
        }
        self.program.inc_cursor();
        self.i_p1 = self.program.cursor();
        return true;
    }

    /// Lucene's `r_nu`.
    fn r_nu(&mut self) -> bool {
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        if self.program.find_among_b(A_7) == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_plural_three_first_cases`.
    fn r_plural_three_first_cases(&mut self) -> bool {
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
                self.program.slice_from("iku");
            }
            2 => {
                {
                    #[allow(unused_mut)]
                    let mut v_2: isize = self.program.limit() - self.program.cursor();
                    'lab0: {
                        if !self.r_longv() {
                            break 'lab0;
                        }
                        return false;
                    }
                    self.program.set_cursor(self.program.limit() - v_2);
                }
                self.program.slice_del();
            }
            3 => 'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    #[allow(unused_mut)]
                    let mut v_4: isize = self.program.limit() - self.program.cursor();
                    {
                        #[allow(unused_mut)]
                        let mut c: isize = self.program.cursor() - 4;
                        if c < self.program.limit_backward() {
                            break 'lab2;
                        }
                        self.program.set_cursor(c);
                    }
                    self.program.set_cursor(self.program.limit() - v_4);
                    among_var = self.program.find_among_b(A_5);
                    match among_var {
                        1 => {
                            self.program.slice_from("e");
                        }
                        2 => {
                            self.program.slice_del();
                        }
                        _ => {}
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                self.program.slice_from("t");
            }
            4 => {
                'lab3: {
                    #[allow(unused_mut)]
                    let mut v_5: isize = self.program.limit() - self.program.cursor();
                    'lab4: {
                        if !(self.program.in_grouping_b(G_RV, 97, 117)) {
                            break 'lab4;
                        }
                        break 'lab3;
                    }
                    self.program.set_cursor(self.program.limit() - v_5);
                    if !self.r_longv() {
                        return false;
                    }
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_special_noun_endings`.
    fn r_special_noun_endings(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_3);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                self.program.slice_from("lase");
            }
            2 => {
                self.program.slice_from("mise");
            }
            3 => {
                self.program.slice_from("lise");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_substantive`.
    fn r_substantive(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.r_special_noun_endings();
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_case_ending();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_plural_three_first_cases();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_degrees();
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_i_plural();
        self.program.set_cursor(self.program.limit() - v_5);
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.limit() - self.program.cursor();
        self.r_nu();
        self.program.set_cursor(self.program.limit() - v_6);
        return true;
    }

    /// Lucene's `r_undouble_kpt`.
    fn r_undouble_kpt(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if !(self.program.in_grouping_b(G_V1, 97, 252)) {
            return false;
        }
        if self.i_p1 > self.program.cursor() {
            return false;
        }
        self.program.set_ket();
        among_var = self.program.find_among_b(A_8);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("k");
            }
            2 => {
                self.program.slice_from("p");
            }
            3 => {
                self.program.slice_from("t");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_verb`.
    fn r_verb(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        if self.program.cursor() < self.i_p1 {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_p1);
        self.program.set_ket();
        among_var = self.program.find_among_b(A_1);
        if among_var == 0 {
            self.program.set_limit_backward(v_1);
            return false;
        }
        self.program.set_bra();
        self.program.set_limit_backward(v_1);
        match among_var {
            1 => {
                self.program.slice_del();
            }
            2 => {
                self.program.slice_from("a");
            }
            3 => {
                if !(self.program.in_grouping_b(G_V1, 97, 252)) {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_verb_exceptions`.
    fn r_verb_exceptions(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_bra();
        among_var = self.program.find_among(A_10);
        if among_var == 0 {
            return false;
        }
        self.program.set_ket();
        if self.program.cursor() < self.program.limit() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("joo");
            }
            2 => {
                self.program.slice_from("saa");
            }
            3 => {
                self.program.slice_from("viima");
            }
            4 => {
                self.program.slice_from("keesi");
            }
            5 => {
                self.program.slice_from("löö");
            }
            6 => {
                self.program.slice_from("lõi");
            }
            7 => {
                self.program.slice_from("loo");
            }
            8 => {
                self.program.slice_from("käisi");
            }
            9 => {
                self.program.slice_from("söö");
            }
            10 => {
                self.program.slice_from("too");
            }
            11 => {
                self.program.slice_from("võisi");
            }
            12 => {
                self.program.slice_from("jääma");
            }
            13 => {
                self.program.slice_from("müüsi");
            }
            14 => {
                self.program.slice_from("luge");
            }
            15 => {
                self.program.slice_from("põde");
            }
            16 => {
                self.program.slice_from("ladu");
            }
            17 => {
                self.program.slice_from("tegi");
            }
            18 => {
                self.program.slice_from("nägi");
            }
            _ => {}
        }
        return true;
    }
}

impl Default for EstonianStemmer {
    fn default() -> Self {
        EstonianStemmer::new()
    }
}
