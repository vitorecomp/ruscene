//! The Snowball Armenian stemmer, Lucene's
//! `org.tartarus.snowball.ext.ArmenianStemmer`.
//!
//! Generated from Lucene's `ArmenianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::armenian`. The `Among`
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
    Among::new("րորդ", -1, 1),
    Among::new("երորդ", 0, 1),
    Among::new("ալի", -1, 1),
    Among::new("ակի", -1, 1),
    Among::new("որակ", -1, 1),
    Among::new("եղ", -1, 1),
    Among::new("ական", -1, 1),
    Among::new("արան", -1, 1),
    Among::new("են", -1, 1),
    Among::new("եկեն", 8, 1),
    Among::new("երեն", 8, 1),
    Among::new("որէն", -1, 1),
    Among::new("ին", -1, 1),
    Among::new("գին", 12, 1),
    Among::new("ովին", 12, 1),
    Among::new("լայն", -1, 1),
    Among::new("վուն", -1, 1),
    Among::new("պես", -1, 1),
    Among::new("իվ", -1, 1),
    Among::new("ատ", -1, 1),
    Among::new("ավետ", -1, 1),
    Among::new("կոտ", -1, 1),
    Among::new("բար", -1, 1),
];

const A_1: &[Among] = &[
    Among::new("ա", -1, 1),
    Among::new("ացա", 0, 1),
    Among::new("եցա", 0, 1),
    Among::new("վե", -1, 1),
    Among::new("ացրի", -1, 1),
    Among::new("ացի", -1, 1),
    Among::new("եցի", -1, 1),
    Among::new("վեցի", 6, 1),
    Among::new("ալ", -1, 1),
    Among::new("ըալ", 8, 1),
    Among::new("անալ", 8, 1),
    Among::new("ենալ", 8, 1),
    Among::new("ացնալ", 8, 1),
    Among::new("ել", -1, 1),
    Among::new("ըել", 13, 1),
    Among::new("նել", 13, 1),
    Among::new("ցնել", 15, 1),
    Among::new("եցնել", 16, 1),
    Among::new("չել", 13, 1),
    Among::new("վել", 13, 1),
    Among::new("ացվել", 19, 1),
    Among::new("եցվել", 19, 1),
    Among::new("տել", 13, 1),
    Among::new("ատել", 22, 1),
    Among::new("ոտել", 22, 1),
    Among::new("կոտել", 24, 1),
    Among::new("ված", -1, 1),
    Among::new("ում", -1, 1),
    Among::new("վում", 27, 1),
    Among::new("ան", -1, 1),
    Among::new("ցան", 29, 1),
    Among::new("ացան", 30, 1),
    Among::new("ացրին", -1, 1),
    Among::new("ացին", -1, 1),
    Among::new("եցին", -1, 1),
    Among::new("վեցին", 34, 1),
    Among::new("ալիս", -1, 1),
    Among::new("ելիս", -1, 1),
    Among::new("ավ", -1, 1),
    Among::new("ացավ", 38, 1),
    Among::new("եցավ", 38, 1),
    Among::new("ալով", -1, 1),
    Among::new("ելով", -1, 1),
    Among::new("ար", -1, 1),
    Among::new("ացար", 43, 1),
    Among::new("եցար", 43, 1),
    Among::new("ացրիր", -1, 1),
    Among::new("ացիր", -1, 1),
    Among::new("եցիր", -1, 1),
    Among::new("վեցիր", 48, 1),
    Among::new("աց", -1, 1),
    Among::new("եց", -1, 1),
    Among::new("ացրեց", 51, 1),
    Among::new("ալուց", -1, 1),
    Among::new("ելուց", -1, 1),
    Among::new("ալու", -1, 1),
    Among::new("ելու", -1, 1),
    Among::new("աք", -1, 1),
    Among::new("ցաք", 57, 1),
    Among::new("ացաք", 58, 1),
    Among::new("ացրիք", -1, 1),
    Among::new("ացիք", -1, 1),
    Among::new("եցիք", -1, 1),
    Among::new("վեցիք", 62, 1),
    Among::new("անք", -1, 1),
    Among::new("ցանք", 64, 1),
    Among::new("ացանք", 65, 1),
    Among::new("ացրինք", -1, 1),
    Among::new("ացինք", -1, 1),
    Among::new("եցինք", -1, 1),
    Among::new("վեցինք", 69, 1),
];

const A_2: &[Among] = &[
    Among::new("որդ", -1, 1),
    Among::new("ույթ", -1, 1),
    Among::new("ուհի", -1, 1),
    Among::new("ցի", -1, 1),
    Among::new("իլ", -1, 1),
    Among::new("ակ", -1, 1),
    Among::new("յակ", 5, 1),
    Among::new("անակ", 5, 1),
    Among::new("իկ", -1, 1),
    Among::new("ուկ", -1, 1),
    Among::new("ան", -1, 1),
    Among::new("պան", 10, 1),
    Among::new("ստան", 10, 1),
    Among::new("արան", 10, 1),
    Among::new("եղէն", -1, 1),
    Among::new("յուն", -1, 1),
    Among::new("ություն", 15, 1),
    Among::new("ածո", -1, 1),
    Among::new("իչ", -1, 1),
    Among::new("ուս", -1, 1),
    Among::new("ուստ", -1, 1),
    Among::new("գար", -1, 1),
    Among::new("վոր", -1, 1),
    Among::new("ավոր", 22, 1),
    Among::new("ոց", -1, 1),
    Among::new("անօց", -1, 1),
    Among::new("ու", -1, 1),
    Among::new("ք", -1, 1),
    Among::new("չեք", 27, 1),
    Among::new("իք", 27, 1),
    Among::new("ալիք", 29, 1),
    Among::new("անիք", 29, 1),
    Among::new("վածք", 27, 1),
    Among::new("ույք", 27, 1),
    Among::new("ենք", 27, 1),
    Among::new("ոնք", 27, 1),
    Among::new("ունք", 27, 1),
    Among::new("մունք", 36, 1),
    Among::new("իչք", 27, 1),
    Among::new("արք", 27, 1),
];

const A_3: &[Among] = &[
    Among::new("սա", -1, 1),
    Among::new("վա", -1, 1),
    Among::new("ամբ", -1, 1),
    Among::new("դ", -1, 1),
    Among::new("անդ", 3, 1),
    Among::new("ությանդ", 4, 1),
    Among::new("վանդ", 4, 1),
    Among::new("ոջդ", 3, 1),
    Among::new("երդ", 3, 1),
    Among::new("ներդ", 8, 1),
    Among::new("ուդ", 3, 1),
    Among::new("ը", -1, 1),
    Among::new("անը", 11, 1),
    Among::new("ությանը", 12, 1),
    Among::new("վանը", 12, 1),
    Among::new("ոջը", 11, 1),
    Among::new("երը", 11, 1),
    Among::new("ները", 16, 1),
    Among::new("ի", -1, 1),
    Among::new("վի", 18, 1),
    Among::new("երի", 18, 1),
    Among::new("ների", 20, 1),
    Among::new("անում", -1, 1),
    Among::new("երում", -1, 1),
    Among::new("ներում", 23, 1),
    Among::new("ն", -1, 1),
    Among::new("ան", 25, 1),
    Among::new("ության", 26, 1),
    Among::new("վան", 26, 1),
    Among::new("ին", 25, 1),
    Among::new("երին", 29, 1),
    Among::new("ներին", 30, 1),
    Among::new("ությանն", 25, 1),
    Among::new("երն", 25, 1),
    Among::new("ներն", 33, 1),
    Among::new("ուն", 25, 1),
    Among::new("ոջ", -1, 1),
    Among::new("ությանս", -1, 1),
    Among::new("վանս", -1, 1),
    Among::new("ոջս", -1, 1),
    Among::new("ով", -1, 1),
    Among::new("անով", 40, 1),
    Among::new("վով", 40, 1),
    Among::new("երով", 40, 1),
    Among::new("ներով", 43, 1),
    Among::new("եր", -1, 1),
    Among::new("ներ", 45, 1),
    Among::new("ց", -1, 1),
    Among::new("ից", 47, 1),
    Among::new("վանից", 48, 1),
    Among::new("ոջից", 48, 1),
    Among::new("վից", 48, 1),
    Among::new("երից", 48, 1),
    Among::new("ներից", 52, 1),
    Among::new("ցից", 48, 1),
    Among::new("ոց", 47, 1),
    Among::new("ուց", 47, 1),
];

const G_V: &[u8] = &[209, 4, 128, 0, 18];

/// The Snowball Armenian stemmer, Lucene's
/// `org.tartarus.snowball.ext.ArmenianStemmer`.
#[derive(Clone, Debug)]
pub struct ArmenianStemmer {
    program: Program,
    i_p2: isize,
    i_pv: isize,
}

impl ArmenianStemmer {
    /// Creates the stemmer, as `new ArmenianStemmer()`.
    pub fn new() -> Self {
        ArmenianStemmer {
            program: Program::new(),
            i_p2: 0,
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
        if self.program.cursor() < self.i_pv {
            return false;
        }
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit_backward();
        self.program.set_limit_backward(self.i_pv);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_ending();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_verb();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_adjective();
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_noun();
        self.program.set_cursor(self.program.limit() - v_5);
        self.program.set_limit_backward(v_1);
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

    /// Lucene's `r_R2`.
    fn r_r2(&mut self) -> bool {
        return self.i_p2 <= self.program.cursor();
    }

    /// Lucene's `r_adjective`.
    fn r_adjective(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_0) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_ending`.
    fn r_ending(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_3) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r2() {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.i_pv = self.program.limit();
        self.i_p2 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            if !self.program.go_out_grouping(G_V, 1377, 1413) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_pv = self.program.cursor();
            if !self.program.go_in_grouping(G_V, 1377, 1413) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_out_grouping(G_V, 1377, 1413) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 1377, 1413) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_noun`.
    fn r_noun(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_2) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_verb`.
    fn r_verb(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_1) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }
}

impl Default for ArmenianStemmer {
    fn default() -> Self {
        ArmenianStemmer::new()
    }
}
