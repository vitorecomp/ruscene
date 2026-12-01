//! The Albanian normalizer and light stemmer, Lucene's
//! `org.apache.lucene.analysis.sq` package.
//!
//! Standard Albanian writes two letters outside ASCII, `ë` and `ç`, and both
//! are very often typed as plain `e` and `c` (or `q`) — so
//! [`AlbanianNormalizer`] folds the spellings together before
//! [`AlbanianLightStemmer`] strips suffixes. The stemmer is a
//! longest-match suffix stripper in the style of the UniNE light stemmers: it
//! removes the inflectional endings of nouns, adjectives and the regular verb
//! classes, then the productive derivational suffixes, then undoes the two
//! regular stem alternations (`ë` syncope and palatalized plurals).

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// The whole-word and prefix entries that keep a real `c`, bundled from
/// Lucene's `cwords.txt`.
const KEEP_C_FILE: &str = include_str!("stopwords/sq_cwords.txt");

/// The words (`cili`) and prefixes (`cil`) that keep their `c`.
struct KeepC {
    words: BTreeSet<String>,
    prefixes: BTreeSet<String>,
}

/// The parsed `cwords.txt`, built once on first use.
fn keep_c() -> &'static KeepC {
    static KEEP: OnceLock<KeepC> = OnceLock::new();
    KEEP.get_or_init(|| {
        let mut words = BTreeSet::new();
        let mut prefixes = BTreeSet::new();
        for line in KEEP_C_FILE.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match line.strip_suffix('*') {
                Some(prefix) => {
                    prefixes.insert(prefix.to_string());
                }
                None => {
                    words.insert(line.to_string());
                }
            }
        }
        KeepC { words, prefixes }
    })
}

/// Whether the word really has a `c` (`cili`, `caktuar`, `kec`) and keeps it.
///
/// The read on the lowercased, `ë`-folded form must be one of the whole words
/// or start with one of the prefixes in `cwords.txt`.
fn keeps_c(s: &[char]) -> bool {
    let Some(first) = s.iter().position(|ch| *ch == 'c' || *ch == 'C') else {
        return false;
    };
    let key: String = s
        .iter()
        .map(|ch| {
            let lower = ch.to_lowercase().next().unwrap_or(*ch);
            if lower == '\u{eb}' { 'e' } else { lower }
        })
        .collect();
    let keep = keep_c();
    if keep.words.contains(&key) {
        return true;
    }
    for k in first + 1..=s.len() {
        let prefix: String = key.chars().take(k).collect();
        if keep.prefixes.contains(&prefix) {
            return true;
        }
    }
    false
}

/// Deletes the character at `i`, Lucene's `StemmerUtil.delete`.
fn delete(s: &mut [char], i: usize, len: usize) -> usize {
    s.copy_within(i + 1..len, i);
    len - 1
}

/// Deletes `n` characters at `pos`, Lucene's `StemmerUtil.deleteN`.
fn delete_n(s: &mut [char], pos: usize, len: usize, n: usize) -> usize {
    s.copy_within(pos + n..len, pos);
    len - n
}

/// Normalizes Albanian text, Lucene's `AlbanianNormalizer`.
///
/// It folds `ë` to `e`, `ç`/`c` to a single `q` class (unless the word really
/// has a `c`), the Gheg circumflex/acute vowels to plain vowels, drops elided
/// clitics written with an apostrophe, and removes the other in-word
/// apostrophes. Input is expected to be lowercased first.
#[derive(Clone, Copy, Debug, Default)]
pub struct AlbanianNormalizer;

impl AlbanianNormalizer {
    /// Creates the normalizer.
    pub const fn new() -> Self {
        AlbanianNormalizer
    }

    /// Normalizes `s[..len]` in place, returning the new length.
    pub fn normalize(&self, s: &mut [char], len: usize) -> usize {
        let keep_c = keeps_c(&s[..len]);
        let mut len = len;
        let mut i = 0;
        while i < len {
            match s[i] {
                '\u{eb}' | '\u{ea}' | '\u{e9}' => s[i] = 'e',
                '\u{cb}' | '\u{ca}' | '\u{c9}' => s[i] = 'E',
                '\u{e7}' => s[i] = 'q',
                'c' => {
                    if !keep_c {
                        s[i] = 'q';
                    }
                }
                '\u{c7}' => s[i] = 'Q',
                'C' => {
                    if !keep_c {
                        s[i] = 'Q';
                    }
                }
                '\u{e2}' | '\u{e1}' => s[i] = 'a',
                '\u{c2}' | '\u{c1}' => s[i] = 'A',
                '\u{ee}' | '\u{ed}' => s[i] = 'i',
                '\u{ce}' | '\u{cd}' => s[i] = 'I',
                '\u{f4}' | '\u{f3}' => s[i] = 'o',
                '\u{d4}' | '\u{d3}' => s[i] = 'O',
                '\u{fb}' | '\u{fa}' => s[i] = 'u',
                '\u{db}' | '\u{da}' => s[i] = 'U',
                // Combining diaeresis / cedilla / circumflex / acute.
                '\u{308}' | '\u{327}' | '\u{302}' | '\u{301}' => {
                    len = delete(s, i, len);
                    continue;
                }
                // Apostrophe, right single quotation mark, modifier letter
                // apostrophe.
                '\'' | '\u{2019}' | '\u{2bc}' => {
                    if i == 1 && len > 2 {
                        // A one-letter elided clitic: ç'është, s'ka, t'i.
                        len = delete_n(s, 0, len, 2);
                        i = 0;
                        continue;
                    }
                    len = delete(s, i, len);
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        len
    }

    /// Normalizes `text`, returning the normalized string.
    pub fn normalize_str(&self, text: &str) -> String {
        let mut chars: Vec<char> = text.chars().collect();
        let len = chars.len();
        let new_len = self.normalize(&mut chars, len);
        chars.truncate(new_len);
        chars.into_iter().collect()
    }
}

/// Suffixes are only removed when at least this many characters of stem remain,
/// Lucene's `MINIMUM_STEM_LENGTH`.
const MINIMUM_STEM_LENGTH: usize = 3;

/// The inflectional endings, longest first. Nominal and verbal endings share
/// one table because after folding they overlap heavily and the stemmer cannot
/// tell parts of speech apart; some entries need context, see
/// [`is_inflection`].
const INFLECTIONS: [&str; 136] = [
    "uakeshim", "uakeshin", "uakeshit", "oheshim", "oheshin", "oheshit", "uakesha", "uakeshe",
    "ofshim", "ofshin", "ofshit", "ohesha", "oheshe", "ohuni", "uakesh", "uakemi", "uakeni",
    "ojshim", "ojshit", "ojshin", "ofsha", "ofshe", "ofshi", "ojsha", "ojshe", "uajme", "uajne",
    "ohemi", "oheni", "jeve", "uani", "uakam", "uakan", "enjve", "enjsh", "eshim", "eshin",
    "eshit", "ohesh", "injve", "injsh", "erave", "erash", "llare", "jave", "jash", "onim", "onin",
    "onit", "onte", "ojme", "ojne", "ejme", "ejne", "shim", "shin", "shit", "ofte", "ofsh", "ohem",
    "ohet", "ohen", "ohej", "esha", "eshe", "jesh", "injt", "llar", "erat", "uaka", "uake", "enjt",
    "eve", "ave", "ive", "ine", "esh", "ash", "ish", "era", "eva", "yer", "jes", "jet", "jen",
    "jat", "inj", "enj", "uaj", "uam", "uat", "uan", "uar", "ova", "ove", "oje", "oja", "oni",
    "osh", "ohu", "nim", "nin", "nit", "oft", "sha", "she", "shi", "et", "it", "ut", "at", "in",
    "un", "en", "es", "ve", "on", "oj", "oi", "ov", "ur", "je", "ja", "em", "ej", "se", "te", "sh",
    "ni", "t", "s", "i", "u", "a", "e", "o",
];

/// The productive derivational suffixes, longest first. Removed one at a time,
/// each followed by another round of inflection removal.
const DERIVATIONS: [&str; 10] = [
    "shme", "shem", "isht", "shm", "ues", "tar", "tor", "ist", "im", "je",
];

/// Whether `s[..len]` ends with `suffix`.
fn ends_with(s: &[char], len: usize, suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    len >= suffix.len() && s[len - suffix.len()..len] == suffix[..]
}

/// Whether `s[..len]` is a three-character consonant cluster, Lucene's
/// `isConsonantCluster`: a digraph and a consonant (`sht shp shq dhj`) or a
/// consonant and `gj` (`zgj ngj`).
fn is_consonant_cluster(s: &[char], len: usize) -> bool {
    if len != 3 {
        return false;
    }
    if is_digraph(s[0], s[1]) {
        return !is_vowel(s[2]);
    }
    s[1] == 'g' && s[2] == 'j' && !is_vowel(s[0])
}

/// The consonant digraphs of the Albanian alphabet, which count as one letter.
fn is_digraph(a: char, b: char) -> bool {
    match b {
        'h' => matches!(a, 'd' | 's' | 't' | 'x' | 'z'),
        'j' => a == 'g' || a == 'n',
        'l' => a == 'l',
        'r' => a == 'r',
        _ => false,
    }
}

/// The Albanian vowels.
fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

/// The consonants after which a final `-ër` / `-ël` drops its `ë` before an
/// ending, Lucene's `takesSyncope`.
fn takes_syncope(c: char) -> bool {
    matches!(
        c,
        'b' | 'd' | 'f' | 'g' | 'h' | 'j' | 'k' | 'm' | 'p' | 't' | 'v'
    )
}

/// The consonants after which a final `m` is the `-ëm` of an adjective or noun
/// whose `ë` has been dropped, Lucene's `dropsFinalM`.
fn drops_final_m(c: char) -> bool {
    matches!(c, 'b' | 'd' | 'g' | 'k' | 'l' | 'n' | 'p' | 'r' | 's' | 't')
}

/// Light stemmer for Albanian, Lucene's `AlbanianLightStemmer`.
pub struct AlbanianLightStemmer;

impl AlbanianLightStemmer {
    /// Stems `s[..len]` in place, returning the new length.
    ///
    /// Normalizing can expose another ending (`mësonjëtore` → `mësonj` →
    /// `mëson` → `mës`), so the whole thing repeats until nothing changes,
    /// which also makes the stemmer idempotent. Input is expected to be
    /// lowercased and folded by [`AlbanianNormalizer`] first.
    pub fn stem(s: &mut [char], len: usize) -> usize {
        if len < 3 {
            return len;
        }
        let mut len = len;
        loop {
            let before = len;
            if len >= 4 {
                // Three-letter words carry no removable ending, but "miq" still
                // normalizes.
                loop {
                    let unstripped = len;
                    len = remove_inflections(s, len);
                    len = remove_longest(s, len, &DERIVATIONS, false);
                    if len >= unstripped {
                        break;
                    }
                }
            }
            len = normalize(s, len);
            if len >= before {
                break;
            }
        }
        len
    }

    /// Stems `term`, returning the stemmed string.
    pub fn stem_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        let len = chars.len();
        let new_len = Self::stem(&mut chars, len);
        chars.truncate(new_len);
        chars.into_iter().collect()
    }
}

/// Removes inflectional endings until none matches, Lucene's
/// `removeInflections`.
fn remove_inflections(s: &mut [char], len: usize) -> usize {
    let mut len = len;
    loop {
        let before = len;
        len = remove_longest(s, len, &INFLECTIONS, true);
        if len >= before {
            break;
        }
    }
    len
}

/// Removes the first (longest) suffix of `suffixes` that ends the buffer and
/// leaves at least [`MINIMUM_STEM_LENGTH`] characters, Lucene's
/// `removeLongest`.
fn remove_longest(s: &[char], len: usize, suffixes: &[&str], inflection: bool) -> usize {
    for suffix in suffixes {
        let suffix_len = suffix.chars().count();
        if len >= suffix_len + MINIMUM_STEM_LENGTH
            && ends_with(s, len, suffix)
            && if inflection {
                is_inflection(s, len, suffix)
            } else {
                is_derivation(s, len, suffix)
            }
        {
            return len - suffix_len;
        }
    }
    len
}

/// Whether `suffix` is really an inflection in this context, Lucene's
/// `isInflection`.
fn is_inflection(s: &[char], len: usize, suffix: &str) -> bool {
    let stem_len = len - suffix.chars().count();
    let before = s[stem_len - 1];
    match suffix {
        "et" => {
            if is_consonant_cluster(s, stem_len) {
                return false;
            }
            !(len >= 8 && ends_with(s, len, "itet")) || ends_with(s, len, "itetet")
        }
        "at" | "it" => !is_consonant_cluster(s, stem_len),
        "ve" => !is_vowel(before),
        "se" => before == 'i',
        "s" => before == 'i' && len >= 5,
        "ive" => before != 't' && !(before == 's' && s[stem_len - 2] != 'e'),
        "nim" | "nin" | "nit" | "ni" => !is_vowel(before),
        "sh" | "sha" | "she" | "shi" | "shim" | "shin" | "shit" => {
            !is_vowel(before) && before != 'f'
        }
        "ut" => before == 'k' || before == 'g' || before == 'h' || is_vowel(before),
        "em" => !ends_with(s, len, "izem"),
        "te" | "t" => before == 'q' || ends_with(s, stem_len, "gj") || ends_with(s, stem_len, "uj"),
        "enj" | "enjt" | "enjve" | "enjsh" => !(before == 'r' && s[stem_len - 2] != 'r'),
        _ => true,
    }
}

/// Whether `suffix` is really a derivational suffix in this context, Lucene's
/// `isDerivation`: `-ist` is stripped wherever it occurs, but `-tor` only after
/// `-ëtor` (folded `-etor`), so loanwords (`sektor`, `motor`, `doktor`) keep
/// it.
fn is_derivation(s: &[char], len: usize, suffix: &str) -> bool {
    suffix != "tor" || s[len - 4] == 'e'
}

/// Undoes the regular stem alternations, Lucene's `normalize`: the `ë` syncope
/// before the article (`libër` / `libri`), the `-ëm` / `-me` adjectives and
/// `-izëm` nouns, and the palatalized plurals (`miq` → `mik`, `zogj` → `zog`,
/// `popull` → `popuj`).
fn normalize(s: &mut [char], len: usize) -> usize {
    let mut len = len;
    // -ëm first, so that the -ër it may uncover (i afërm → afër) is syncopated too.
    if len >= 4 && s[len - 1] == 'm' && drops_final_m(s[len - 2]) {
        len -= 1;
    }
    if len >= 4 && (ends_with(s, len, "er") || ends_with(s, len, "el")) && takes_syncope(s[len - 3])
    {
        s[len - 2] = s[len - 1];
        len -= 1;
    } else if len >= 5 && ends_with(s, len, "err") && takes_syncope(s[len - 4]) {
        s[len - 3] = 'r';
        len -= 1;
    }
    if len >= 6 && ends_with(s, len, "izem") {
        s[len - 2] = 'm';
        len -= 1;
    }
    if len >= 4 && (ends_with(s, len, "gj") || ends_with(s, len, "nj")) {
        len -= 1;
    } else if len >= 3 && s[len - 1] == 'q' && !is_consonant_cluster(s, len) {
        s[len - 1] = 'k';
    } else if len >= 5 && ends_with(s, len, "ull") {
        s[len - 3] = 'u';
        s[len - 2] = 'j';
        len -= 1;
    }
    len
}

/// Stems every token with [`AlbanianLightStemmer`], Lucene's
/// `AlbanianLightStemFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AlbanianLightStemFilter;

impl AlbanianLightStemFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        AlbanianLightStemFilter
    }
}

impl TokenFilter for AlbanianLightStemFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            if !token.keyword {
                token.term = AlbanianLightStemmer::stem_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(input: &str) -> String {
        AlbanianNormalizer::new().normalize_str(input)
    }

    fn check_norm(pairs: &[(&str, &str)]) {
        for (input, expected) in pairs {
            assert_eq!(&normalize(input), expected, "normalizing {input:?}");
        }
    }

    fn check(stem: &str, forms: &[&str]) {
        for form in forms {
            assert_eq!(
                &AlbanianLightStemmer::stem_str(form),
                stem,
                "stemming {form:?}"
            );
        }
    }

    fn token(term: &str) -> Token {
        Token {
            term: term.to_string(),
            ..Token::default()
        }
    }

    #[test]
    fn normalizer_folds_diacritics_and_combining_marks() {
        check_norm(&[
            ("\u{eb}sht\u{eb}", "eshte"),
            ("\u{e7}far\u{eb}", "qfare"),
            ("m\u{eb}shir\u{eb}b\u{eb}r\u{eb}s", "meshireberes"),
            ("\u{c7}\u{cb}SHTJE", "QESHTJE"),
            // Base letter plus a combining mark, as text copied from PDFs is.
            ("e\u{308}shte\u{308}", "eshte"),
            ("c\u{327}fare\u{308}", "qfare"),
            ("a\u{302}sht", "asht"),
        ]);
    }

    #[test]
    fn normalizer_folds_gheg_and_keyboard_spellings() {
        check_norm(&[
            ("\u{e2}sht", "asht"),
            ("n\u{e2}n\u{eb}", "nane"),
            ("k\u{ea}n\u{eb}", "kene"),
            ("h\u{fb}ni", "huni"),
            ("\u{c2}SHT", "ASHT"),
            ("malc\u{ed}s", "malqis"),
            ("lir\u{ed}s", "liris"),
            ("k\u{e1}ng\u{eb}", "kange"),
            // ç is typed as c and as q: the three spellings land on one term.
            ("\u{e7}do", "qdo"),
            ("cdo", "qdo"),
            ("kryene\u{e7}", "kryeneq"),
            ("kryenec", "kryeneq"),
            ("men\u{e7}ur", "menqur"),
        ]);
    }

    #[test]
    fn normalizer_keeps_real_c_words() {
        check_norm(&[
            ("kec", "kec"),
            ("kecat", "kecat"),
            ("Kec", "Kec"),
            ("cili", "cili"),
            ("cil\u{eb}t", "cilet"),
            ("secili", "secili"),
            ("cop\u{eb}", "cope"),
            ("forc\u{eb}", "force"),
            ("caktuar", "caktuar"),
            ("shumica", "shumica"),
            ("ca", "ca"),
            // A c typed for ç still folds, also in a word that looks like one.
            ("care", "qare"),
            // xh is not folded to gj.
            ("xhenet", "xhenet"),
        ]);
    }

    #[test]
    fn normalizer_drops_apostrophes_and_elided_clitics() {
        check_norm(&[
            ("kur'an", "kuran"),
            ("kur\u{2019}an", "kuran"),
            ("kur\u{2bc}an", "kuran"),
            ("pa'pa'pa", "papapa"),
            ("\u{e7}'\u{eb}sht\u{eb}", "eshte"),
            ("s'ka", "ka"),
            ("t'i", "i"),
            ("m'u", "u"),
            ("n'at\u{eb}", "ate"),
            ("s'", "s"),
            ("durim", "durim"),
        ]);
    }

    #[test]
    fn stemmer_conflates_masculine_and_feminine_nouns() {
        check(
            "mal",
            &[
                "mal", "mali", "malin", "malit", "male", "malet", "maleve", "malesh",
            ],
        );
        check(
            "vend",
            &["vend", "vendi", "vendin", "vende", "vendet", "vendeve"],
        );
        check(
            "bes",
            &[
                "besim", "besimi", "besimin", "besimit", "besime", "besimet", "besimeve",
            ],
        );
        check(
            "vajz",
            &[
                "vajze", "vajza", "vajzen", "vajzes", "vajzat", "vajzave", "vajzash",
            ],
        );
        check(
            "shtep",
            &[
                "shtepi", "shtepia", "shtepine", "shtepise", "shtepite", "shtepive", "shtepish",
            ],
        );
        check(
            "lut",
            &[
                "lutje", "lutja", "lutjen", "lutjes", "lutjet", "lutjeve", "lutjesh",
            ],
        );
    }

    #[test]
    fn stemmer_undoes_syncope_and_palatalization() {
        check(
            "libr",
            &[
                "liber", "libri", "librin", "librit", "libra", "librat", "librave",
            ],
        );
        check(
            "emr",
            &["emer", "emri", "emrin", "emrit", "emra", "emrat", "emrave"],
        );
        check("arkl", &["arkel", "arkli", "arklin", "arkla"]);
        // Roots in -er after z, r, l, n, s are left alone.
        check("sheqer", &["sheqer", "sheqeri", "sheqerin"]);
        // Palatalized plurals and the less common plural classes.
        check(
            "arabaxh",
            &[
                "arabaxhi",
                "arabaxhinj",
                "arabaxhinjt",
                "arabaxhinjve",
                "arabaxhinjsh",
            ],
        );
        check(
            "lum",
            &[
                "lume", "lumi", "lumin", "lumenj", "lumenjte", "lumenjve", "lumenjsh",
            ],
        );
    }

    #[test]
    fn stemmer_keeps_loanword_tor() {
        check("histor", &["histori", "historia", "historine", "historise"]);
        check("sektor", &["sektor", "sektori", "sektorin", "sektoret"]);
        check("motor", &["motor", "motori", "motoret"]);
        check("pun", &["punetor", "punetore", "punetoret"]);
    }

    #[test]
    fn stemmer_is_idempotent() {
        for word in [
            "mesonjetoret",
            "afermit",
            "siperme",
            "lumenjve",
            "medhenj",
            "nepermjet",
            "popujve",
            "miqte",
        ] {
            let once = AlbanianLightStemmer::stem_str(word);
            assert_eq!(
                &AlbanianLightStemmer::stem_str(&once),
                &once,
                "stemming {once:?}"
            );
        }
    }

    #[test]
    fn filters_skip_keyword_tokens() {
        let normalizer = AlbanianNormalizationFilter::new();
        let marked = Token {
            keyword: true,
            ..token("\u{e7}do")
        };
        assert_eq!(normalizer.filter(vec![marked])[0].term, "\u{e7}do");
        assert_eq!(normalizer.filter(vec![token("\u{e7}do")])[0].term, "qdo");

        let stemmer = AlbanianLightStemFilter::new();
        let marked = Token {
            keyword: true,
            ..token("vajzat")
        };
        assert_eq!(stemmer.filter(vec![marked])[0].term, "vajzat");
        assert_eq!(stemmer.filter(vec![token("vajzat")])[0].term, "vajz");
    }
}

/// Normalizes every token with [`AlbanianNormalizer`], Lucene's
/// `AlbanianNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AlbanianNormalizationFilter;

impl AlbanianNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        AlbanianNormalizationFilter
    }
}

impl TokenFilter for AlbanianNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        let normalizer = AlbanianNormalizer::new();
        for token in &mut tokens {
            if !token.keyword {
                token.term = normalizer.normalize_str(&token.term);
            }
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}
