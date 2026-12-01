//! Faithful ports of the Snowball-generated stemmers, Lucene's
//! `org.tartarus.snowball.ext` package.
//!
//! The generated Java stemmers run on a `char[]` buffer through
//! [`org.tartarus.snowball.SnowballProgram`][program]. [`Program`] is a faithful
//! replica of that runtime over a `Vec<char>`: the `cursor`/`limit`/
//! `limit_backward` machine, the `bra`/`ket` slice marks, the bit-set grouping
//! scans, `find_among`/`find_among_b`, `replace_s` and the `slice_from`/
//! `slice_del`/`insert` rewrites.
//!
//! [program]: https://github.com/apache/lucene/blob/main/lucene/analysis/common/src/java/org/tartarus/snowball/SnowballProgram.java

pub mod hungarian;

/// One entry of a Snowball `Among` table, Lucene's
/// `org.tartarus.snowball.Among`.
///
/// The generated Java stemmers only ever use the three-argument constructor
/// (`s`, `substring_i`, `result`); the `method` handle that
/// `SnowballProgram.find_among` can carry is always `null` in them, so no
/// method pointer is modelled here.
#[derive(Clone, Copy, Debug)]
pub struct Among {
    /// The search string.
    pub s: &'static str,
    /// The index of the longest matching substring, `-1` when there is none.
    pub substring_i: isize,
    /// The result of the lookup.
    pub result: isize,
}

impl Among {
    /// Creates an `Among`, as the generated `new Among(s, substring_i, result)`.
    pub const fn new(s: &'static str, substring_i: isize, result: isize) -> Self {
        Among {
            s,
            substring_i,
            result,
        }
    }
}

/// A faithful replica of the Snowball `SnowballProgram` cursor machine over a
/// `Vec<char>`.
///
/// `current` holds the word as `char`s (Lucene's `char[]`), `cursor` walks it,
/// `limit` is the working end, `limit_backward` the working start, and
/// `bra`/`ket` delimit the slice a `slice_from` or `slice_del` rewrites.
#[derive(Clone, Debug)]
pub struct Program {
    current: Vec<char>,
    cursor: isize,
    limit: isize,
    limit_backward: isize,
    bra: isize,
    ket: isize,
    length: isize,
}

impl Program {
    /// Creates an empty program, as `new SnowballProgram()`.
    pub fn new() -> Self {
        Program {
            current: Vec::new(),
            cursor: 0,
            limit: 0,
            limit_backward: 0,
            bra: 0,
            ket: 0,
            length: 0,
        }
    }

    /// Loads `word` and resets the cursor, as `setCurrent(String)` does.
    pub fn set_current(&mut self, word: &str) {
        self.current = word.chars().collect();
        self.cursor = 0;
        self.length = self.current.len() as isize;
        self.limit = self.length;
        self.limit_backward = 0;
        self.bra = 0;
        self.ket = self.limit;
    }

    /// The stemmed word, as `getCurrent()` returns it.
    pub fn current_string(&self) -> String {
        self.current[..self.length as usize].iter().collect()
    }

    /// The working end of the buffer.
    pub fn limit(&self) -> isize {
        self.limit
    }

    /// The working start of the buffer.
    pub fn limit_backward(&self) -> isize {
        self.limit_backward
    }

    /// Sets the working start of the buffer.
    pub fn set_limit_backward(&mut self, limit_backward: isize) {
        self.limit_backward = limit_backward;
    }

    /// The cursor position.
    pub fn cursor(&self) -> isize {
        self.cursor
    }

    /// Sets the cursor position.
    pub fn set_cursor(&mut self, cursor: isize) {
        self.cursor = cursor;
    }

    /// Advances the cursor by one, as `cursor++`.
    pub fn inc_cursor(&mut self) {
        self.cursor += 1;
    }

    /// Retreats the cursor by one, as `cursor--`.
    pub fn dec_cursor(&mut self) {
        self.cursor -= 1;
    }

    /// Sets the slice start mark, as `bra = cursor`.
    pub fn set_bra(&mut self) {
        self.bra = self.cursor;
    }

    /// Sets the slice end mark, as `ket = cursor`.
    pub fn set_ket(&mut self) {
        self.ket = self.cursor;
    }

    /// Whether `ch` is in the bit-set `grouping`.
    fn in_set(grouping: &[u8], ch: isize) -> bool {
        let index = (ch >> 3) as usize;
        grouping[index] & (1 << (ch & 7)) != 0
    }

    /// The character at `index`.
    fn at(&self, index: isize) -> isize {
        self.current[index as usize] as isize
    }

    /// Lucene's `in_grouping`: consumes a character of `grouping`.
    pub fn in_grouping(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        if self.cursor >= self.limit {
            return false;
        }
        let ch = self.at(self.cursor);
        if ch > max || ch < min {
            return false;
        }
        if !Self::in_set(grouping, ch - min) {
            return false;
        }
        self.cursor += 1;
        true
    }

    /// Lucene's `go_in_grouping`.
    pub fn go_in_grouping(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        while self.cursor < self.limit {
            let ch = self.at(self.cursor);
            if ch > max || ch < min {
                return true;
            }
            if !Self::in_set(grouping, ch - min) {
                return true;
            }
            self.cursor += 1;
        }
        false
    }

    /// Lucene's `in_grouping_b`: consumes a character of `grouping` backwards.
    pub fn in_grouping_b(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        if self.cursor <= self.limit_backward {
            return false;
        }
        let ch = self.at(self.cursor - 1);
        if ch > max || ch < min {
            return false;
        }
        if !Self::in_set(grouping, ch - min) {
            return false;
        }
        self.cursor -= 1;
        true
    }

    /// Lucene's `go_in_grouping_b`.
    pub fn go_in_grouping_b(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        while self.cursor > self.limit_backward {
            let ch = self.at(self.cursor - 1);
            if ch > max || ch < min {
                return true;
            }
            if !Self::in_set(grouping, ch - min) {
                return true;
            }
            self.cursor -= 1;
        }
        false
    }

    /// Lucene's `out_grouping`: consumes a character not in `grouping`.
    pub fn out_grouping(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        if self.cursor >= self.limit {
            return false;
        }
        let ch = self.at(self.cursor);
        if ch > max || ch < min {
            self.cursor += 1;
            return true;
        }
        if !Self::in_set(grouping, ch - min) {
            self.cursor += 1;
            return true;
        }
        false
    }

    /// Lucene's `go_out_grouping`.
    pub fn go_out_grouping(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        while self.cursor < self.limit {
            let ch = self.at(self.cursor);
            if ch <= max && ch >= min && Self::in_set(grouping, ch - min) {
                return true;
            }
            self.cursor += 1;
        }
        false
    }

    /// Lucene's `out_grouping_b`.
    pub fn out_grouping_b(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        if self.cursor <= self.limit_backward {
            return false;
        }
        let ch = self.at(self.cursor - 1);
        if ch > max || ch < min {
            self.cursor -= 1;
            return true;
        }
        if !Self::in_set(grouping, ch - min) {
            self.cursor -= 1;
            return true;
        }
        false
    }

    /// Lucene's `go_out_grouping_b`.
    pub fn go_out_grouping_b(&mut self, grouping: &[u8], min: isize, max: isize) -> bool {
        while self.cursor > self.limit_backward {
            let ch = self.at(self.cursor - 1);
            if ch <= max && ch >= min && Self::in_set(grouping, ch - min) {
                return true;
            }
            self.cursor -= 1;
        }
        false
    }

    /// Lucene's `eq_s`: consumes `s` forwards.
    pub fn eq_s(&mut self, s: &str) -> bool {
        let len = s.chars().count() as isize;
        if self.limit - self.cursor < len {
            return false;
        }
        for (offset, ch) in s.chars().enumerate() {
            if self.at(self.cursor + offset as isize) != ch as isize {
                return false;
            }
        }
        self.cursor += len;
        true
    }

    /// Lucene's `eq_s_b`: consumes `s` backwards.
    pub fn eq_s_b(&mut self, s: &str) -> bool {
        let len = s.chars().count() as isize;
        if self.cursor - self.limit_backward < len {
            return false;
        }
        for (offset, ch) in s.chars().enumerate() {
            if self.at(self.cursor - len + offset as isize) != ch as isize {
                return false;
            }
        }
        self.cursor -= len;
        true
    }

    /// Lucene's `find_among`.
    pub fn find_among(&mut self, v: &[Among]) -> isize {
        let mut i: isize = 0;
        let mut j: isize = v.len() as isize;
        let c = self.cursor;
        let l = self.limit;
        let mut common_i: isize = 0;
        let mut common_j: isize = 0;
        let mut first_key_inspected = false;

        loop {
            let k = i + ((j - i) >> 1);
            let w = &v[k as usize];
            let mut common = common_i.min(common_j);
            let mut diff: isize = 0;
            for ch in w.s.chars().skip(common as usize) {
                if c + common == l {
                    diff = -1;
                    break;
                }
                diff = self.at(c + common) - ch as isize;
                if diff != 0 {
                    break;
                }
                common += 1;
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
            let w = &v[i as usize];
            let len = w.s.chars().count() as isize;
            if common_i >= len {
                self.cursor = c + len;
                return w.result;
            }
            i = w.substring_i;
            if i < 0 {
                return 0;
            }
        }
    }

    /// Lucene's `find_among_b`.
    pub fn find_among_b(&mut self, v: &[Among]) -> isize {
        let mut i: isize = 0;
        let mut j: isize = v.len() as isize;
        let c = self.cursor;
        let lb = self.limit_backward;
        let mut common_i: isize = 0;
        let mut common_j: isize = 0;
        let mut first_key_inspected = false;

        loop {
            let k = i + ((j - i) >> 1);
            let w = &v[k as usize];
            let mut common = common_i.min(common_j);
            let mut diff: isize = 0;
            for ch in w.s.chars().rev().skip(common as usize) {
                if c - common == lb {
                    diff = -1;
                    break;
                }
                diff = self.at(c - 1 - common) - ch as isize;
                if diff != 0 {
                    break;
                }
                common += 1;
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
            let w = &v[i as usize];
            let len = w.s.chars().count() as isize;
            if common_i >= len {
                self.cursor = c - len;
                return w.result;
            }
            i = w.substring_i;
            if i < 0 {
                return 0;
            }
        }
    }

    /// Lucene's `replace_s`: rewrites `[c_bra, c_ket)` with `s`, returning the
    /// length adjustment.
    pub fn replace_s(&mut self, c_bra: isize, c_ket: isize, s: &str) -> isize {
        let replacement: Vec<char> = s.chars().collect();
        let adjustment = replacement.len() as isize - (c_ket - c_bra);
        let new_length = (self.length + adjustment) as usize;
        if new_length > self.current.len() {
            self.current.resize(new_length, '\0');
        }
        if adjustment != 0 && c_ket < self.length {
            let tail: Vec<char> = self.current[c_ket as usize..self.length as usize].to_vec();
            let start = (c_bra + replacement.len() as isize) as usize;
            self.current[start..start + tail.len()].copy_from_slice(&tail);
        }
        for (offset, ch) in replacement.iter().enumerate() {
            self.current[c_bra as usize + offset] = *ch;
        }
        self.length += adjustment;
        self.limit += adjustment;
        if self.cursor >= c_ket {
            self.cursor += adjustment;
        } else if self.cursor > c_bra {
            self.cursor = c_bra;
        }
        adjustment
    }

    /// Lucene's `slice_check`.
    fn slice_check(&self) {
        debug_assert!(self.bra >= 0, "bra={}", self.bra);
        debug_assert!(self.bra <= self.ket, "bra={},ke={}", self.bra, self.ket);
        debug_assert!(self.limit <= self.length, "limit={}", self.limit);
        debug_assert!(self.ket <= self.limit, "ket={}", self.ket);
    }

    /// Lucene's `slice_from`: replaces `[bra, ket)` with `s`.
    pub fn slice_from(&mut self, s: &str) {
        self.slice_check();
        self.replace_s(self.bra, self.ket, s);
        self.ket = self.bra + s.chars().count() as isize;
    }

    /// Lucene's `slice_del`.
    pub fn slice_del(&mut self) {
        self.slice_from("");
    }

    /// Lucene's `insert`.
    pub fn insert(&mut self, c_bra: isize, c_ket: isize, s: &str) {
        let adjustment = self.replace_s(c_bra, c_ket, s);
        if c_bra <= self.bra {
            self.bra += adjustment;
        }
        if c_bra <= self.ket {
            self.ket += adjustment;
        }
    }
}

impl Default for Program {
    fn default() -> Self {
        Program::new()
    }
}
