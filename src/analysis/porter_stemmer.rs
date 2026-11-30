//! The Porter stemming algorithm, Lucene's `PorterStemFilter`.
//!
//! A faithful port of Martin Porter's reference implementation: the classic
//! step 1a/1b/1c, 2, 3, 4, 5a/5b rules over an ASCII, lowercased English word.

/// Stems `word` with the Porter algorithm.
///
/// Non-ASCII bytes pass through untouched, so the caller should lowercase and
/// tokenize before stemming.
pub fn stem(word: &str) -> String {
    let mut stemmer = PorterStemmer {
        b: word.bytes().collect(),
        k: 0,
        j: 0,
    };
    if !stemmer.b.is_empty() {
        stemmer.k = stemmer.b.len() - 1;
        stemmer.run();
    }
    String::from_utf8(stemmer.b).expect("the Porter stemmer never rewrites bytes as invalid UTF-8")
}

struct PorterStemmer {
    b: Vec<u8>,
    /// Index of the last character in `b` (`b.len() - 1`).
    k: usize,
    /// A general offset into `b`, set by [`PorterStemmer::ends`].
    j: isize,
}

impl PorterStemmer {
    fn run(&mut self) {
        self.step1ab();
        self.step1c();
        self.step2();
        self.step3();
        self.step4();
        self.step5();
        self.b.truncate(self.k + 1);
    }

    /// Whether the byte at `i` is a consonant, using Porter's `y` rule.
    fn cons(&self, i: usize) -> bool {
        match self.b[i] {
            b'a' | b'e' | b'i' | b'o' | b'u' => false,
            b'y' => i != 0 && !self.cons(i - 1),
            _ => true,
        }
    }

    /// Porter's measure `m()`: the number of vowel-consonant sequences in
    /// `b[0..=j]`.
    fn measure(&self) -> usize {
        let end = self.j;
        let mut n = 0usize;
        let mut i: isize = 0;

        loop {
            if i > end {
                return n;
            }
            if !self.cons(i as usize) {
                break;
            }
            i += 1;
        }
        i += 1;

        loop {
            loop {
                if i > end {
                    return n;
                }
                if self.cons(i as usize) {
                    break;
                }
                i += 1;
            }
            i += 1;
            n += 1;
            loop {
                if i > end {
                    return n;
                }
                if !self.cons(i as usize) {
                    break;
                }
                i += 1;
            }
            i += 1;
        }
    }

    /// Whether a vowel appears in `b[0..=j]`.
    fn vowel_in_stem(&self) -> bool {
        let mut i = 0isize;
        while i <= self.j {
            if !self.cons(i as usize) {
                return true;
            }
            i += 1;
        }
        false
    }

    /// Whether `b` ends with a double consonant at `j`.
    fn double_c(&self, j: usize) -> bool {
        j >= 1 && self.b[j] == self.b[j - 1] && self.cons(j)
    }

    /// Whether `i` ends a consonant-vowel-consonant run that is not `w`, `x`, `y`.
    fn cvc(&self, i: usize) -> bool {
        if i < 2 || !self.cons(i) || self.cons(i - 1) || !self.cons(i - 2) {
            return false;
        }
        !matches!(self.b[i], b'w' | b'x' | b'y')
    }

    /// If `b` ends with `s`, records the remaining stem in `j`.
    fn ends(&mut self, s: &[u8]) -> bool {
        let length = s.len();
        if length > self.k + 1 {
            return false;
        }
        if &self.b[self.k + 1 - length..=self.k] != s {
            return false;
        }
        self.j = self.k as isize - length as isize;
        true
    }

    /// Replaces the region after `j` with `s`.
    fn set_to(&mut self, s: &[u8]) {
        let start = (self.j + 1) as usize;
        self.b.truncate(start);
        self.b.extend_from_slice(s);
        self.k = start + s.len() - 1;
    }

    /// `set_to` only when the stem's measure is positive.
    fn replace(&mut self, s: &[u8]) {
        if self.measure() > 0 {
            self.set_to(s);
        }
    }

    fn step1ab(&mut self) {
        if self.b[self.k] == b's' {
            if self.ends(b"sses") {
                self.k -= 2;
            } else if self.ends(b"ies") {
                self.set_to(b"i");
            } else if self.k > 0 && self.b[self.k - 1] != b's' {
                self.k -= 1;
            }
        }
        if self.ends(b"eed") {
            if self.measure() > 0 {
                self.k -= 1;
            }
        } else if (self.ends(b"ed") || self.ends(b"ing")) && self.vowel_in_stem() {
            self.k = self.j as usize;
            if self.ends(b"at") {
                self.set_to(b"ate");
            } else if self.ends(b"bl") {
                self.set_to(b"ble");
            } else if self.ends(b"iz") {
                self.set_to(b"ize");
            } else if self.double_c(self.k) {
                self.k -= 1;
                if matches!(self.b[self.k], b'l' | b's' | b'z') {
                    self.k += 1;
                }
            } else if self.measure() == 1 && self.cvc(self.k) {
                self.set_to(b"e");
            }
        }
    }

    fn step1c(&mut self) {
        if self.ends(b"y") && self.vowel_in_stem() {
            self.b[self.k] = b'i';
        }
    }

    fn step2(&mut self) {
        if self.k == 0 {
            return;
        }
        let previous = self.b[self.k - 1];
        match previous {
            b'a' => {
                if self.ends(b"ational") {
                    self.replace(b"ate");
                } else if self.ends(b"tional") {
                    self.replace(b"tion");
                }
            }
            b'c' => {
                if self.ends(b"enci") {
                    self.replace(b"ence");
                } else if self.ends(b"anci") {
                    self.replace(b"ance");
                }
            }
            b'e' if self.ends(b"izer") => self.replace(b"ize"),
            b'l' => {
                if self.ends(b"bli") {
                    self.replace(b"ble");
                } else if self.ends(b"alli") {
                    self.replace(b"al");
                } else if self.ends(b"entli") {
                    self.replace(b"ent");
                } else if self.ends(b"eli") {
                    self.replace(b"e");
                } else if self.ends(b"ousli") {
                    self.replace(b"ous");
                }
            }
            b'o' => {
                if self.ends(b"ization") {
                    self.replace(b"ize");
                } else if self.ends(b"ation") || self.ends(b"ator") {
                    self.replace(b"ate");
                }
            }
            b's' => {
                if self.ends(b"alism") {
                    self.replace(b"al");
                } else if self.ends(b"iveness") {
                    self.replace(b"ive");
                } else if self.ends(b"fulness") {
                    self.replace(b"ful");
                } else if self.ends(b"ousness") {
                    self.replace(b"ous");
                }
            }
            b't' => {
                if self.ends(b"aliti") {
                    self.replace(b"al");
                } else if self.ends(b"iviti") {
                    self.replace(b"ive");
                } else if self.ends(b"biliti") {
                    self.replace(b"ble");
                }
            }
            b'g' if self.ends(b"logi") => self.replace(b"log"),
            _ => {}
        }
    }

    fn step3(&mut self) {
        let last = self.b[self.k];
        match last {
            b'e' => {
                if self.ends(b"icate") {
                    self.replace(b"ic");
                } else if self.ends(b"ative") {
                    self.replace(b"");
                } else if self.ends(b"alize") {
                    self.replace(b"al");
                }
            }
            b'i' if self.ends(b"iciti") => self.replace(b"ic"),
            b'l' => {
                if self.ends(b"ical") {
                    self.replace(b"ic");
                } else if self.ends(b"ful") {
                    self.replace(b"");
                }
            }
            b's' if self.ends(b"ness") => self.replace(b""),
            _ => {}
        }
    }

    fn step4(&mut self) {
        if self.k == 0 {
            return;
        }
        match self.b[self.k - 1] {
            b'a' => {
                if !self.ends(b"al") {
                    return;
                }
            }
            b'c' => {
                if !self.ends(b"ance") && !self.ends(b"ence") {
                    return;
                }
            }
            b'e' => {
                if !self.ends(b"er") {
                    return;
                }
            }
            b'i' => {
                if !self.ends(b"ic") {
                    return;
                }
            }
            b'l' => {
                if !self.ends(b"able") && !self.ends(b"ible") {
                    return;
                }
            }
            b'n' => {
                if !self.ends(b"ant")
                    && !self.ends(b"ement")
                    && !self.ends(b"ment")
                    && !self.ends(b"ent")
                {
                    return;
                }
            }
            b'o' => {
                if self.ends(b"ion") {
                    if !matches!(self.b[self.j as usize], b's' | b't') {
                        return;
                    }
                } else if !self.ends(b"ou") {
                    return;
                }
            }
            b's' => {
                if !self.ends(b"ism") {
                    return;
                }
            }
            b't' => {
                if !self.ends(b"ate") && !self.ends(b"iti") {
                    return;
                }
            }
            b'u' => {
                if !self.ends(b"ous") {
                    return;
                }
            }
            b'v' => {
                if !self.ends(b"ive") {
                    return;
                }
            }
            b'z' => {
                if !self.ends(b"ize") {
                    return;
                }
            }
            _ => return,
        }
        if self.measure() > 1 {
            self.k = self.j as usize;
        }
    }

    fn step5(&mut self) {
        self.j = self.k as isize;
        if self.b[self.k] == b'e' {
            let a = self.measure();
            if a > 1 || (a == 1 && !self.cvc(self.k - 1)) {
                self.k -= 1;
            }
        }
        if self.b[self.k] == b'l' && self.double_c(self.k) && self.measure() > 1 {
            self.k -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::stem;

    #[test]
    fn matches_the_reference_vocabulary() {
        let cases = [
            ("caresses", "caress"),
            ("ponies", "poni"),
            ("ties", "ti"),
            ("caress", "caress"),
            ("cats", "cat"),
            ("feed", "feed"),
            ("agreed", "agre"),
            ("plastered", "plaster"),
            ("bled", "bled"),
            ("motoring", "motor"),
            ("sing", "sing"),
            ("conflated", "conflat"),
            ("troubled", "troubl"),
            ("sized", "size"),
            ("hopping", "hop"),
            ("tanned", "tan"),
            ("falling", "fall"),
            ("hissing", "hiss"),
            ("fizzed", "fizz"),
            ("failing", "fail"),
            ("filing", "file"),
            ("happy", "happi"),
            ("sky", "sky"),
            ("relational", "relat"),
            ("conditional", "condit"),
            ("rational", "ration"),
            ("valenci", "valenc"),
            ("hesitanci", "hesit"),
            ("digitizer", "digit"),
            ("conformabli", "conform"),
            ("radicalli", "radic"),
            ("differentli", "differ"),
            ("vileli", "vile"),
            ("analogousli", "analog"),
            ("vietnamization", "vietnam"),
            ("predication", "predic"),
            ("operator", "oper"),
            ("feudalism", "feudal"),
            ("decisiveness", "decis"),
            ("hopefulness", "hope"),
            ("callousness", "callous"),
            ("formaliti", "formal"),
            ("sensitiviti", "sensit"),
            ("sensibiliti", "sensibl"),
            ("triplicate", "triplic"),
            ("formative", "form"),
            ("formalize", "formal"),
            ("electriciti", "electr"),
            ("electrical", "electr"),
            ("hopeful", "hope"),
            ("goodness", "good"),
            ("revival", "reviv"),
            ("allowance", "allow"),
            ("inference", "infer"),
            ("airliner", "airlin"),
            ("gyroscopic", "gyroscop"),
            ("adjustable", "adjust"),
            ("defensible", "defens"),
            ("irritant", "irrit"),
            ("replacement", "replac"),
            ("adjustment", "adjust"),
            ("dependent", "depend"),
            ("adoption", "adopt"),
            ("homologou", "homolog"),
            ("communism", "commun"),
            ("activate", "activ"),
            ("angulariti", "angular"),
            ("homologous", "homolog"),
            ("effective", "effect"),
            ("bowdlerize", "bowdler"),
            ("probate", "probat"),
            ("rate", "rate"),
            ("cease", "ceas"),
            ("controll", "control"),
            ("roll", "roll"),
        ];
        for (word, expected) in cases {
            assert_eq!(stem(word), expected, "stemming {word}");
        }
    }

    #[test]
    fn short_and_empty_words_are_unchanged() {
        assert_eq!(stem(""), "");
        assert_eq!(stem("a"), "a");
        assert_eq!(stem("be"), "be");
    }
}
