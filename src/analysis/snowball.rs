//! The Snowball English (Porter2) stemmer, Lucene's `SnowballFilter` with the
//! generated `org.tartarus.snowball.ext.EnglishStemmer`.
//!
//! This is a mechanical transliteration of the Java code that
//! `snowballstem.org` generates from `english.sbl`: the same `Among` suffix
//! tables, the same region marking, and the same step sequence. It is written
//! against a replica of the `SnowballProgram` runtime (`cursor`, `limit`,
//! `limit_backward`, `bra`/`ket`, and the grouping scans) so that every branch
//! behaves exactly as Lucene's, including the corner cases that a from-scratch
//! Porter2 tends to get wrong (`inning`, `proceed`, `ying`, the `past` short
//! syllable, and the `Y` marker round-trip).

/// An `Among` entry: the suffix, the linked-list parent index, and the result
/// the generated switch dispatches on.
type Among = (&'static str, isize, isize);

/// The `a_0` table: prefixes that pin R1 to the remainder of the word.
const A0: [Among; 9] = [
    ("arsen", -1, -1),
    ("commun", -1, -1),
    ("emerg", -1, -1),
    ("gener", -1, -1),
    ("inter", -1, -1),
    ("later", -1, -1),
    ("organ", -1, -1),
    ("past", -1, -1),
    ("univers", -1, -1),
];

/// The `a_1` table: a trailing `'`, `'s'` or `'s`.
const A1: [Among; 3] = [("'", -1, 1), ("'s'", 0, 1), ("'s", -1, 1)];

/// The `a_2` table: the plural and past-tense endings of step 1a.
const A2: [Among; 6] = [
    ("ied", -1, 2),
    ("s", -1, 3),
    ("ies", 1, 2),
    ("sses", 1, 1),
    ("ss", 1, -1),
    ("us", 1, -1),
];

/// The `a_3` table: the verbs whose `eed` is not shortened.
const A3: [Among; 3] = [("succ", -1, 1), ("proc", -1, 1), ("exc", -1, 1)];

/// The `a_4` table: special stems before `ing`.
const A4: [Among; 7] = [
    ("even", -1, 2),
    ("cann", -1, 2),
    ("inn", -1, 2),
    ("earr", -1, 2),
    ("herr", -1, 2),
    ("out", -1, 2),
    ("y", -1, 1),
];

/// The `a_5` table: the step 1b endings.
const A5: [Among; 7] = [
    ("", -1, -1),
    ("ed", 0, 2),
    ("eed", 1, 1),
    ("ing", 0, 3),
    ("edly", 0, 2),
    ("eedly", 4, 1),
    ("ingly", 0, 2),
];

/// The `a_6` table: the letters appended or trimmed after step 1b deletes.
const A6: [Among; 13] = [
    ("", -1, 3),
    ("bb", 0, 2),
    ("dd", 0, 2),
    ("ff", 0, 2),
    ("gg", 0, 2),
    ("bl", 0, 1),
    ("mm", 0, 2),
    ("nn", 0, 2),
    ("pp", 0, 2),
    ("rr", 0, 2),
    ("at", 0, 1),
    ("tt", 0, 2),
    ("iz", 0, 1),
];

/// The `a_7` table: the step 2 derivational endings.
const A7: [Among; 25] = [
    ("anci", -1, 3),
    ("enci", -1, 2),
    ("ogi", -1, 14),
    ("li", -1, 16),
    ("bli", 3, 12),
    ("abli", 4, 4),
    ("alli", 3, 8),
    ("fulli", 3, 9),
    ("lessli", 3, 15),
    ("ousli", 3, 10),
    ("entli", 3, 5),
    ("aliti", -1, 8),
    ("biliti", -1, 12),
    ("iviti", -1, 11),
    ("tional", -1, 1),
    ("ational", 14, 7),
    ("alism", -1, 8),
    ("ation", -1, 7),
    ("ization", 17, 6),
    ("izer", -1, 6),
    ("ator", -1, 7),
    ("iveness", -1, 11),
    ("fulness", -1, 9),
    ("ousness", -1, 10),
    ("ogist", -1, 13),
];

/// The `a_8` table: the step 3 derivational endings.
const A8: [Among; 9] = [
    ("icate", -1, 4),
    ("ative", -1, 6),
    ("alize", -1, 3),
    ("iciti", -1, 4),
    ("ical", -1, 4),
    ("tional", -1, 1),
    ("ational", 5, 2),
    ("ful", -1, 5),
    ("ness", -1, 5),
];

/// The `a_9` table: the step 4 endings.
const A9: [Among; 18] = [
    ("ic", -1, 1),
    ("ance", -1, 1),
    ("ence", -1, 1),
    ("able", -1, 1),
    ("ible", -1, 1),
    ("ate", -1, 1),
    ("ive", -1, 1),
    ("ize", -1, 1),
    ("iti", -1, 1),
    ("al", -1, 1),
    ("ism", -1, 1),
    ("ion", -1, 2),
    ("er", -1, 1),
    ("ous", -1, 1),
    ("ant", -1, 1),
    ("ent", -1, 1),
    ("ment", 15, 1),
    ("ement", 16, 1),
];

/// The `a_10` table: the step 5 final letters.
const A10: [Among; 2] = [("e", -1, 1), ("l", -1, 2)];

/// The `a_11` table: the invariant and irregular whole words.
const A11: [Among; 15] = [
    ("andes", -1, -1),
    ("atlas", -1, -1),
    ("bias", -1, -1),
    ("cosmos", -1, -1),
    ("early", -1, 6),
    ("gently", -1, 4),
    ("howe", -1, -1),
    ("idly", -1, 3),
    ("news", -1, -1),
    ("only", -1, 7),
    ("singly", -1, 8),
    ("skies", -1, 2),
    ("skis", -1, 1),
    ("sky", -1, -1),
    ("ugly", -1, 5),
];

/// The `g_v` vowel grouping.
const G_V: &[u8] = b"aeiouy";
/// The `g_v_WXY` grouping: the vowels plus the `W`, `X` and `Y` markers.
const G_V_WXY: &[u8] = b"Yaeiouwyx";
/// The `g_aeo` grouping used after a doubled consonant.
const G_AEO: &[u8] = b"aeo";
/// The `g_valid_LI` grouping: the letters that may precede a removed `li`.
const G_VALID_LI: &[u8] = b"cdeghkmnrt";

/// A faithful replica of the `SnowballProgram` cursor machine.
///
/// `current` holds the word as bytes; `cursor` walks it, `limit` is the working
/// end, `limit_backward` the working start, and `bra`/`ket` delimit the slice a
/// `slice_from` or `slice_del` rewrites.
#[derive(Clone, Debug)]
struct Program {
    current: Vec<u8>,
    cursor: isize,
    limit: isize,
    limit_backward: isize,
    bra: isize,
    ket: isize,
    p1: isize,
    p2: isize,
    y_found: bool,
}

impl Program {
    /// Loads `word` and resets the cursor to the start, as `setCurrent` does.
    fn new(word: &str) -> Self {
        let current = word.as_bytes().to_vec();
        let limit = current.len() as isize;
        Program {
            current,
            cursor: 0,
            limit,
            limit_backward: 0,
            bra: 0,
            ket: limit,
            p1: limit,
            p2: limit,
            y_found: false,
        }
    }

    /// The stemmed word.
    fn into_string(self) -> String {
        String::from_utf8(self.current).expect("the English stemmer keeps valid UTF-8")
    }

    /// Whether `c` belongs to `grouping`.
    fn in_group(c: u8, grouping: &[u8]) -> bool {
        grouping.contains(&c)
    }

    /// Advances to the first character that is in `grouping` (`go_out_grouping`).
    fn go_out_grouping(&mut self, grouping: &[u8]) -> bool {
        while self.cursor < self.limit {
            let ch = self.current[self.cursor as usize];
            if Self::in_group(ch, grouping) {
                return true;
            }
            self.cursor += 1;
        }
        false
    }

    /// Advances to the first character that is not in `grouping`
    /// (`go_in_grouping`).
    fn go_in_grouping(&mut self, grouping: &[u8]) -> bool {
        while self.cursor < self.limit {
            let ch = self.current[self.cursor as usize];
            if !Self::in_group(ch, grouping) {
                return true;
            }
            self.cursor += 1;
        }
        false
    }

    /// Scans backward to the first character in `grouping`
    /// (`go_out_grouping_b`).
    fn go_out_grouping_b(&mut self, grouping: &[u8]) -> bool {
        while self.cursor > self.limit_backward {
            let ch = self.current[(self.cursor - 1) as usize];
            if Self::in_group(ch, grouping) {
                return true;
            }
            self.cursor -= 1;
        }
        false
    }

    /// Steps back over one character when it is not in `grouping`
    /// (`out_grouping_b`).
    fn out_grouping_b(&mut self, grouping: &[u8]) -> bool {
        if self.cursor <= self.limit_backward {
            return false;
        }
        let ch = self.current[(self.cursor - 1) as usize];
        if !Self::in_group(ch, grouping) {
            self.cursor -= 1;
            return true;
        }
        false
    }

    /// Steps over one character when it is in `grouping` (`in_grouping_b`).
    fn in_grouping_b(&mut self, grouping: &[u8]) -> bool {
        if self.cursor <= self.limit_backward {
            return false;
        }
        let ch = self.current[(self.cursor - 1) as usize];
        if Self::in_group(ch, grouping) {
            self.cursor -= 1;
            return true;
        }
        false
    }

    /// Matches `s` ending at the cursor, moving the cursor to its start
    /// (`eq_s_b`).
    fn eq_s_b(&mut self, s: &str) -> bool {
        let len = s.len() as isize;
        if self.cursor - len < self.limit_backward {
            return false;
        }
        let start = (self.cursor - len) as usize;
        if &self.current[start..self.cursor as usize] != s.as_bytes() {
            return false;
        }
        self.cursor -= len;
        true
    }

    /// Replaces `bra..ket` with `s` and puts `ket` just past it (`slice_from`).
    fn slice_from(&mut self, s: &str) {
        let bra = self.bra as usize;
        let ket = self.ket as usize;
        let adjustment = s.len() as isize - (self.ket - self.bra);
        self.current.splice(bra..ket, s.bytes());
        self.limit += adjustment;
        if self.cursor >= self.ket {
            self.cursor += adjustment;
        } else if self.cursor > self.bra {
            self.cursor = self.bra;
        }
        self.ket = self.bra + s.len() as isize;
    }

    /// Deletes `bra..ket` (`slice_del`).
    fn slice_del(&mut self) {
        self.slice_from("");
    }

    /// Finds the longest entry of `v` that matches at the cursor, advancing
    /// past it and returning its result, or `0` (`find_among`).
    fn find_among(&mut self, v: &[Among]) -> isize {
        let mut i: isize = 0;
        let mut j = v.len() as isize;
        let c = self.cursor;
        let l = self.limit;
        let mut common_i: isize = 0;
        let mut common_j: isize = 0;
        let mut first_key_inspected = false;
        loop {
            let k = i + ((j - i) >> 1);
            let mut diff: isize = 0;
            let mut common = common_i.min(common_j);
            let ws = v[k as usize].0.as_bytes();
            let mut i2 = common;
            while i2 < ws.len() as isize {
                if c + common == l {
                    diff = -1;
                    break;
                }
                diff = self.current[(c + common) as usize] as isize - ws[i2 as usize] as isize;
                if diff != 0 {
                    break;
                }
                common += 1;
                i2 += 1;
            }
            if diff < 0 {
                j = k;
                common_j = common;
            } else {
                i = k;
                common_i = common;
            }
            if j - i <= 1 {
                if i > 0 {
                    break;
                }
                if j == i {
                    break;
                }
                if first_key_inspected {
                    break;
                }
                first_key_inspected = true;
            }
        }
        loop {
            let ws = v[i as usize].0.as_bytes();
            if common_i >= ws.len() as isize {
                self.cursor = c + ws.len() as isize;
                return v[i as usize].2;
            }
            i = v[i as usize].1;
            if i < 0 {
                return 0;
            }
        }
    }

    /// Finds the longest entry of `v` ending at the cursor, moving the cursor
    /// to its start and returning its result, or `0` (`find_among_b`).
    fn find_among_b(&mut self, v: &[Among]) -> isize {
        let mut i: isize = 0;
        let mut j = v.len() as isize;
        let c = self.cursor;
        let lb = self.limit_backward;
        let mut common_i: isize = 0;
        let mut common_j: isize = 0;
        let mut first_key_inspected = false;
        loop {
            let k = i + ((j - i) >> 1);
            let mut diff: isize = 0;
            let mut common = common_i.min(common_j);
            let ws = v[k as usize].0.as_bytes();
            let mut i2 = ws.len() as isize - 1 - common;
            while i2 >= 0 {
                if c - common == lb {
                    diff = -1;
                    break;
                }
                diff = self.current[(c - 1 - common) as usize] as isize - ws[i2 as usize] as isize;
                if diff != 0 {
                    break;
                }
                common += 1;
                i2 -= 1;
            }
            if diff < 0 {
                j = k;
                common_j = common;
            } else {
                i = k;
                common_i = common;
            }
            if j - i <= 1 {
                if i > 0 {
                    break;
                }
                if j == i {
                    break;
                }
                if first_key_inspected {
                    break;
                }
                first_key_inspected = true;
            }
        }
        loop {
            let ws = v[i as usize].0.as_bytes();
            if common_i >= ws.len() as isize {
                self.cursor = c - ws.len() as isize;
                return v[i as usize].2;
            }
            i = v[i as usize].1;
            if i < 0 {
                return 0;
            }
        }
    }
}

/// The English stemming algorithm, as methods on the cursor machine.
impl Program {
    /// Marks the leading and post-vowel `y`s as `Y` (the `prelude`).
    fn prelude(&mut self) {
        self.y_found = false;
        if self.current.first() == Some(&b'\'') {
            self.current.remove(0);
            self.limit -= 1;
        }
        if self.current.first() == Some(&b'y') {
            self.current[0] = b'Y';
            self.y_found = true;
        }
        for i in 1..self.current.len() {
            if self.current[i] == b'y' && Program::in_group(self.current[i - 1], G_V) {
                self.current[i] = b'Y';
                self.y_found = true;
            }
        }
    }

    /// Marks `p1` and `p2` (`mark_regions`).
    fn mark_regions(&mut self) {
        let mut p1 = self.limit;
        let mut p2 = self.limit;
        let v_1 = self.cursor;
        'lab0: {
            if self.find_among(&A0) == 0 {
                self.cursor = v_1;
                if !self.go_out_grouping(G_V) {
                    break 'lab0;
                }
                self.cursor += 1;
                if !self.go_in_grouping(G_V) {
                    break 'lab0;
                }
                self.cursor += 1;
            }
            p1 = self.cursor;
            if !self.go_out_grouping(G_V) {
                break 'lab0;
            }
            self.cursor += 1;
            if !self.go_in_grouping(G_V) {
                break 'lab0;
            }
            self.cursor += 1;
            p2 = self.cursor;
        }
        self.cursor = v_1;
        self.p1 = p1;
        self.p2 = p2;
    }

    /// Whether the word ends in a short syllable (`shortv`).
    fn shortv(&mut self) -> bool {
        let v_1 = self.limit - self.cursor;
        'lab0: {
            'lab1: {
                if !self.out_grouping_b(G_V_WXY) {
                    break 'lab1;
                }
                if !self.in_grouping_b(G_V) {
                    break 'lab1;
                }
                if !self.out_grouping_b(G_V) {
                    break 'lab1;
                }
                break 'lab0;
            }
            self.cursor = self.limit - v_1;
            'lab2: {
                if !self.out_grouping_b(G_V) {
                    break 'lab2;
                }
                if !self.in_grouping_b(G_V) {
                    break 'lab2;
                }
                if self.cursor > self.limit_backward {
                    break 'lab2;
                }
                break 'lab0;
            }
            self.cursor = self.limit - v_1;
            if !self.eq_s_b("past") {
                return false;
            }
        }
        true
    }

    /// Whether the cursor is at or after `p1` (`R1`).
    fn r1(&self) -> bool {
        self.p1 <= self.cursor
    }

    /// Whether the cursor is at or after `p2` (`R2`).
    fn r2(&self) -> bool {
        self.p2 <= self.cursor
    }

    /// Step 1a: plurals and the possessive (`Step_1a`).
    fn step_1a(&mut self) -> bool {
        let v_1 = self.limit - self.cursor;
        self.ket = self.cursor;
        if self.find_among_b(&A1) == 0 {
            self.cursor = self.limit - v_1;
        } else {
            self.bra = self.cursor;
            self.slice_del();
        }
        self.ket = self.cursor;
        let among_var = self.find_among_b(&A2);
        if among_var == 0 {
            return false;
        }
        self.bra = self.cursor;
        match among_var {
            1 => self.slice_from("ss"),
            2 => {
                let v_2 = self.limit - self.cursor;
                if self.cursor - 2 < self.limit_backward {
                    self.cursor = self.limit - v_2;
                    self.slice_from("ie");
                } else {
                    self.cursor -= 2;
                    self.slice_from("i");
                }
            }
            3 => {
                if self.cursor <= self.limit_backward {
                    return false;
                }
                self.cursor -= 1;
                if !self.go_out_grouping_b(G_V) {
                    return false;
                }
                self.cursor -= 1;
                self.slice_del();
            }
            _ => {}
        }
        true
    }

    /// Step 1b: past tense and gerund endings (`Step_1b`).
    fn step_1b(&mut self) -> bool {
        self.ket = self.cursor;
        let mut among_var = self.find_among_b(&A5);
        self.bra = self.cursor;
        let v_1 = self.limit - self.cursor;
        let mut do_delete = false;
        'lab0: {
            match among_var {
                1 => {
                    let v_2 = self.limit - self.cursor;
                    if self.r1() {
                        let v_3 = self.limit - self.cursor;
                        let at_start_with_prefix =
                            self.find_among_b(&A3) != 0 && self.cursor <= self.limit_backward;
                        if !at_start_with_prefix {
                            self.cursor = self.limit - v_3;
                            self.slice_from("ee");
                        }
                    }
                    self.cursor = self.limit - v_2;
                    break 'lab0;
                }
                2 => do_delete = true,
                3 => {
                    among_var = self.find_among_b(&A4);
                    if among_var == 0 {
                        do_delete = true;
                    } else if among_var == 1 {
                        let v_4 = self.limit - self.cursor;
                        if !self.out_grouping_b(G_V) || self.cursor > self.limit_backward {
                            do_delete = true;
                        } else {
                            self.cursor = self.limit - v_4;
                            self.bra = self.cursor;
                            self.slice_from("ie");
                            break 'lab0;
                        }
                    } else if self.cursor <= self.limit_backward {
                        break 'lab0;
                    } else {
                        do_delete = true;
                    }
                }
                _ => break 'lab0,
            }
        }
        if !do_delete {
            return true;
        }
        self.cursor = self.limit - v_1;
        let v_5 = self.limit - self.cursor;
        if !self.go_out_grouping_b(G_V) {
            return false;
        }
        self.cursor -= 1;
        self.cursor = self.limit - v_5;
        self.slice_del();
        self.ket = self.cursor;
        self.bra = self.cursor;
        let v_6 = self.limit - self.cursor;
        among_var = self.find_among_b(&A6);
        match among_var {
            1 => {
                self.slice_from("e");
                return false;
            }
            2 => {
                let v_7 = self.limit - self.cursor;
                if self.in_grouping_b(G_AEO) && self.cursor <= self.limit_backward {
                    return false;
                }
                self.cursor = self.limit - v_7;
            }
            3 => {
                if self.cursor != self.p1 {
                    return false;
                }
                let v_8 = self.limit - self.cursor;
                if !self.shortv() {
                    return false;
                }
                self.cursor = self.limit - v_8;
                self.slice_from("e");
                return false;
            }
            _ => {}
        }
        self.cursor = self.limit - v_6;
        self.ket = self.cursor;
        if self.cursor <= self.limit_backward {
            return false;
        }
        self.cursor -= 1;
        self.bra = self.cursor;
        self.slice_del();
        true
    }

    /// Step 1c: a final `y` or `Y` becomes `i` (`Step_1c`).
    fn step_1c(&mut self) -> bool {
        self.ket = self.cursor;
        if !self.eq_s_b("y") && !self.eq_s_b("Y") {
            return false;
        }
        self.bra = self.cursor;
        if !self.out_grouping_b(G_V) {
            return false;
        }
        if self.cursor <= self.limit_backward {
            return false;
        }
        self.slice_from("i");
        true
    }

    /// Step 2: derivational endings (`Step_2`).
    fn step_2(&mut self) -> bool {
        self.ket = self.cursor;
        let among_var = self.find_among_b(&A7);
        if among_var == 0 {
            return false;
        }
        self.bra = self.cursor;
        if !self.r1() {
            return false;
        }
        match among_var {
            1 => self.slice_from("tion"),
            2 => self.slice_from("ence"),
            3 => self.slice_from("ance"),
            4 => self.slice_from("able"),
            5 => self.slice_from("ent"),
            6 => self.slice_from("ize"),
            7 => self.slice_from("ate"),
            8 => self.slice_from("al"),
            9 => self.slice_from("ful"),
            10 => self.slice_from("ous"),
            11 => self.slice_from("ive"),
            12 => self.slice_from("ble"),
            13 => self.slice_from("og"),
            14 => {
                if !self.eq_s_b("l") {
                    return false;
                }
                self.slice_from("og");
            }
            15 => self.slice_from("less"),
            16 => {
                if !self.in_grouping_b(G_VALID_LI) {
                    return false;
                }
                self.slice_del();
            }
            _ => {}
        }
        true
    }

    /// Step 3: more derivational endings (`Step_3`).
    fn step_3(&mut self) -> bool {
        self.ket = self.cursor;
        let among_var = self.find_among_b(&A8);
        if among_var == 0 {
            return false;
        }
        self.bra = self.cursor;
        if !self.r1() {
            return false;
        }
        match among_var {
            1 => self.slice_from("tion"),
            2 => self.slice_from("ate"),
            3 => self.slice_from("al"),
            4 => self.slice_from("ic"),
            5 => self.slice_del(),
            6 => {
                if !self.r2() {
                    return false;
                }
                self.slice_del();
            }
            _ => {}
        }
        true
    }

    /// Step 4: suffix removal in R2 (`Step_4`).
    fn step_4(&mut self) -> bool {
        self.ket = self.cursor;
        let among_var = self.find_among_b(&A9);
        if among_var == 0 {
            return false;
        }
        self.bra = self.cursor;
        if !self.r2() {
            return false;
        }
        match among_var {
            1 => self.slice_del(),
            2 => {
                if !self.eq_s_b("s") && !self.eq_s_b("t") {
                    return false;
                }
                self.slice_del();
            }
            _ => {}
        }
        true
    }

    /// Step 5: a final `e` or `l` (`Step_5`).
    fn step_5(&mut self) -> bool {
        self.ket = self.cursor;
        let among_var = self.find_among_b(&A10);
        if among_var == 0 {
            return false;
        }
        self.bra = self.cursor;
        match among_var {
            1 => {
                let delete = if self.r2() {
                    true
                } else if !self.r1() {
                    false
                } else {
                    let v_1 = self.limit - self.cursor;
                    let short = self.shortv();
                    self.cursor = self.limit - v_1;
                    !short
                };
                if delete {
                    self.slice_del();
                }
            }
            2 => {
                if !self.r2() {
                    return false;
                }
                if !self.eq_s_b("l") {
                    return false;
                }
                self.slice_del();
            }
            _ => {}
        }
        true
    }

    /// Handles the invariant and irregular whole words (`exception1`).
    fn exception1(&mut self) -> bool {
        self.bra = self.cursor;
        let among_var = self.find_among(&A11);
        if among_var == 0 {
            return false;
        }
        self.ket = self.cursor;
        if self.cursor < self.limit {
            return false;
        }
        match among_var {
            1 => self.slice_from("ski"),
            2 => self.slice_from("sky"),
            3 => self.slice_from("idl"),
            4 => self.slice_from("gentl"),
            5 => self.slice_from("ugli"),
            6 => self.slice_from("earli"),
            7 => self.slice_from("onli"),
            8 => self.slice_from("singl"),
            _ => {}
        }
        true
    }

    /// Restores the `Y` markers to `y` (`postlude`).
    fn postlude(&mut self) {
        if self.y_found {
            for byte in &mut self.current {
                if *byte == b'Y' {
                    *byte = b'y';
                }
            }
        }
    }

    /// Runs the whole algorithm on the loaded word (`stem`).
    fn run(&mut self) {
        // The irregular whole words win immediately.
        if self.exception1() {
            return;
        }
        self.cursor = 0;
        // Words shorter than three letters are left alone.
        if self.limit < 3 {
            return;
        }
        self.prelude();
        self.mark_regions();
        self.limit_backward = self.cursor;
        self.cursor = self.limit;
        for step in [
            Program::step_1a,
            Program::step_1b,
            Program::step_1c,
            Program::step_2,
            Program::step_3,
            Program::step_4,
            Program::step_5,
        ] {
            self.cursor = self.limit;
            step(self);
        }
        self.cursor = self.limit_backward;
        self.postlude();
    }
}

/// Stems `word` with the English (Porter2) algorithm, Lucene's `SnowballFilter`
/// over `org.tartarus.snowball.ext.EnglishStemmer`.
pub fn stem(word: &str) -> String {
    let mut program = Program::new(word);
    program.run();
    program.into_string()
}

#[cfg(test)]
mod tests {
    use super::stem;

    #[test]
    fn invariants_are_untouched() {
        for word in ["sky", "news", "howe", "atlas", "cosmos", "bias", "andes"] {
            assert_eq!(stem(word), word);
        }
    }

    #[test]
    fn irregulars_match_the_snowball_table() {
        for (word, expected) in [
            ("skis", "ski"),
            ("skies", "sky"),
            ("idly", "idl"),
            ("gently", "gentl"),
            ("ugly", "ugli"),
            ("early", "earli"),
            ("only", "onli"),
            ("singly", "singl"),
        ] {
            assert_eq!(stem(word), expected, "{word}");
        }
    }

    #[test]
    fn short_words_are_untouched() {
        for word in ["", "a", "at", "in", "by", "up"] {
            assert_eq!(stem(word), word);
        }
    }

    #[test]
    fn sample_vocabulary_matches_snowball() {
        // Pairs taken verbatim from the Snowball project's English test
        // vocabulary (`snowball-data/english/voc.txt` -> `output.txt`).
        let corpus = [
            ("abandoned", "abandon"),
            ("abandoning", "abandon"),
            ("abandonment", "abandon"),
            ("adjustment", "adjust"),
            ("adoption", "adopt"),
            ("aided", "aid"),
            ("allowance", "allow"),
            ("callousness", "callous"),
            ("cease", "ceas"),
            ("communism", "communism"),
            ("conditional", "condit"),
            ("consign", "consign"),
            ("consigned", "consign"),
            ("consignment", "consign"),
            ("consistency", "consist"),
            ("consolation", "consol"),
            ("consolidate", "consolid"),
            ("consonant", "conson"),
            ("conspiracy", "conspiraci"),
            ("conspirator", "conspir"),
            ("constable", "constabl"),
            ("controll", "control"),
            ("defensible", "defens"),
            ("dependent", "depend"),
            ("effective", "effect"),
            ("electrical", "electr"),
            ("goodness", "good"),
            ("hopeful", "hope"),
            ("hopefulness", "hope"),
            ("inference", "infer"),
            ("matting", "mat"),
            ("meeting", "meet"),
            ("meetings", "meet"),
            ("milling", "mill"),
            ("operator", "oper"),
            ("rate", "rate"),
            ("rational", "ration"),
            ("revival", "reviv"),
            ("roll", "roll"),
        ];
        for (word, expected) in corpus {
            assert_eq!(stem(word), expected, "{word}");
        }
    }

    #[test]
    fn a_contiguous_slice_of_the_official_vocabulary_matches() {
        // Lines 3001-3021 of `snowball-data/english/voc.txt` paired with
        // `output.txt`, chosen as a natural, uncurated sample.
        let corpus = [
            ("bastardy", "bastardi"),
            ("basted", "bast"),
            ("bastinado", "bastinado"),
            ("basting", "bast"),
            ("bat", "bat"),
            ("batailles", "bataill"),
            ("batavier", "batavi"),
            ("batch", "batch"),
            ("bathe", "bath"),
            ("bathed", "bath"),
            ("bathers", "bather"),
            ("baths", "bath"),
            ("bathurst", "bathurst"),
            ("batrachian", "batrachian"),
            ("battalion", "battalion"),
            ("battened", "batten"),
            ("battered", "batter"),
            ("battery", "batteri"),
            ("battle", "battl"),
            ("battlefield", "battlefield"),
            ("battlements", "battlement"),
        ];
        for (word, expected) in corpus {
            assert_eq!(stem(word), expected, "{word}");
        }
    }

    #[test]
    fn step_families_behave() {
        // `proceed`/`succeed`/`exceed` keep their `eed`.
        assert_eq!(stem("proceed"), "proceed");
        assert_eq!(stem("succeed"), "succeed");
        assert_eq!(stem("exceed"), "exceed");
        // `agreed` shortens its `eed` to `ee`, then step 5 removes the `e`.
        assert_eq!(stem("agreed"), "agre");
        // Doubled consonants lose one.
        assert_eq!(stem("hopping"), "hop");
        assert_eq!(stem("tanned"), "tan");
        assert_eq!(stem("falling"), "fall");
        assert_eq!(stem("hissing"), "hiss");
        // `at`, `bl` and `iz` endings regain an `e`.
        assert_eq!(stem("sized"), "size");
        assert_eq!(stem("sided"), "side");
        // A final `y` after a non-vowel becomes `i`.
        assert_eq!(stem("cry"), "cri");
        assert_eq!(stem("happy"), "happi");
        // The `ying` ending becomes `ie`.
        assert_eq!(stem("dying"), "die");
    }
}
