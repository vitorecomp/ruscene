//! Orthographic normalizers for Arabic-script and Indic languages.
//!
//! Lucene keeps a small normalizer per language package — `ar`, `fa`, `ckb`,
//! `hi`, `bn` — and a matching `TokenFilter` that applies it to every token's
//! term. Each one here is a mechanical transliteration of the Java, including
//! the in-place deletions Lucene performs through `StemmerUtil.delete`, so the
//! index arithmetic (and its off-by-ones) behaves identically.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Deletes the character at `index`, shifting the rest left.
///
/// Lucene's `StemmerUtil.delete(chars, index, len)`, which returns the new
/// length; a `Vec` already knows its length.
fn delete(chars: &mut Vec<char>, index: usize) {
    chars.remove(index);
}

/// Arabic orthography, Lucene's `ArabicNormalizer`.
///
/// The alef variants collapse to a plain alef, alef maksura (`ى`) to yeh,
/// teh marbuta (`ة`) to heh, and tatweel plus the short vowels, shadda and sukun
/// are dropped.
pub struct ArabicNormalizer;

impl ArabicNormalizer {
    /// Normalizes `chars` in place.
    pub fn normalize(chars: &mut Vec<char>) {
        let mut index: i32 = 0;
        while index < chars.len() as i32 {
            let mut removed = false;
            match chars[index as usize] {
                // alef madda / hamza above / hamza below -> alef
                '\u{0622}' | '\u{0623}' | '\u{0625}' => chars[index as usize] = '\u{0627}',
                // alef maksura -> yeh
                '\u{0649}' => chars[index as usize] = '\u{064A}',
                // teh marbuta -> heh
                '\u{0629}' => chars[index as usize] = '\u{0647}',
                // tatweel and the short vowels, shadda and sukun are removed
                '\u{0640}' | '\u{064B}' | '\u{064C}' | '\u{064D}' | '\u{064E}' | '\u{064F}'
                | '\u{0650}' | '\u{0651}' | '\u{0652}' => {
                    delete(chars, index as usize);
                    removed = true;
                }
                _ => {}
            }
            if !removed {
                index += 1;
            }
        }
    }

    /// Normalizes `term`.
    pub fn normalize_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        ArabicNormalizer::normalize(&mut chars);
        chars.into_iter().collect()
    }
}

/// Applies [`ArabicNormalizer`] to every token, Lucene's
/// `ArabicNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArabicNormalizationFilter;

impl ArabicNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        ArabicNormalizationFilter
    }
}

impl TokenFilter for ArabicNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = ArabicNormalizer::normalize_str(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Persian orthography, Lucene's `PersianNormalizer`.
///
/// The Farsi yeh and yeh barree become the Arabic yeh, keheh becomes kaf, the
/// heh variants become heh, and a combining hamza above is dropped.
pub struct PersianNormalizer;

impl PersianNormalizer {
    /// Normalizes `chars` in place.
    pub fn normalize(chars: &mut Vec<char>) {
        let mut index: i32 = 0;
        while index < chars.len() as i32 {
            let mut removed = false;
            match chars[index as usize] {
                // farsi yeh / yeh barree -> yeh
                '\u{06CC}' | '\u{06D2}' => chars[index as usize] = '\u{064A}',
                // keheh -> kaf
                '\u{06A9}' => chars[index as usize] = '\u{0643}',
                // heh yeh / heh goal -> heh
                '\u{06C0}' | '\u{06C1}' => chars[index as usize] = '\u{0647}',
                // a combining hamza above is removed
                '\u{0654}' => {
                    delete(chars, index as usize);
                    removed = true;
                }
                _ => {}
            }
            if !removed {
                index += 1;
            }
        }
    }

    /// Normalizes `term`.
    pub fn normalize_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        PersianNormalizer::normalize(&mut chars);
        chars.into_iter().collect()
    }
}

/// Applies [`PersianNormalizer`] to every token, Lucene's
/// `PersianNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PersianNormalizationFilter;

impl PersianNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        PersianNormalizationFilter
    }
}

impl TokenFilter for PersianNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = PersianNormalizer::normalize_str(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Whether `character` has Unicode general category `Cf` (format).
///
/// Rust's standard library ships no general-category table, so this lists the
/// `Cf` ranges of Unicode 15 — the format marks a Sorani term may carry.
fn is_format(character: char) -> bool {
    matches!(
        character as u32,
        0x00AD
            | 0x0600..=0x0605
            | 0x061C
            | 0x06DD
            | 0x070F
            | 0x0890..=0x0891
            | 0x08E2
            | 0x180E
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x2064
            | 0x2066..=0x206F
            | 0xFEFF
            | 0xFFF9..=0xFFFB
            | 0x110BD
            | 0x110CD
            | 0x13430..=0x1343F
            | 0x1BCA0..=0x1BCA3
            | 0x1D173..=0x1D17A
            | 0xE0001
            | 0xE0020..=0xE007F
    )
}

/// Sorani (Central Kurdish) orthography, Lucene's `SoraniNormalizer`.
///
/// Yeh and alef maksura become the Farsi yeh, kaf becomes keheh, teh marbuta and
/// a final heh become ae, heh doachashmee becomes heh, an initial reh becomes
/// rreh, rreh above becomes rreh, and tatweel, the short vowels and any format
/// character are dropped. A zero-width non-joiner after a heh turns that heh into
/// ae instead of simply vanishing.
pub struct SoraniNormalizer;

impl SoraniNormalizer {
    /// Normalizes `chars` in place.
    pub fn normalize(chars: &mut Vec<char>) {
        let mut index: i32 = 0;
        while index < chars.len() as i32 {
            let position = index as usize;
            let mut removed = false;
            match chars[position] {
                // yeh / alef maksura -> farsi yeh
                '\u{064A}' | '\u{0649}' => chars[position] = '\u{06CC}',
                // kaf -> keheh
                '\u{0643}' => chars[position] = '\u{06A9}',
                // zero-width non-joiner: an "heh + ZWNJ" pair becomes ae
                '\u{200C}' => {
                    if position > 0 && chars[position - 1] == '\u{0647}' {
                        chars[position - 1] = '\u{06D5}';
                    }
                    delete(chars, position);
                    removed = true;
                }
                // a final heh is ae
                '\u{0647}' => {
                    if index == chars.len() as i32 - 1 {
                        chars[position] = '\u{06D5}';
                    }
                }
                // teh marbuta -> ae
                '\u{0629}' => chars[position] = '\u{06D5}',
                // heh doachashmee -> heh
                '\u{06BE}' => chars[position] = '\u{0647}',
                // an initial reh is rreh
                '\u{0631}' => {
                    if index == 0 {
                        chars[position] = '\u{0695}';
                    }
                }
                // rreh above -> rreh
                '\u{0692}' => chars[position] = '\u{0695}',
                // tatweel and the short vowels
                '\u{0640}' | '\u{064B}' | '\u{064C}' | '\u{064D}' | '\u{064E}' | '\u{064F}'
                | '\u{0650}' | '\u{0651}' | '\u{0652}' => {
                    delete(chars, position);
                    removed = true;
                }
                // any other format character is dropped
                other if is_format(other) => {
                    delete(chars, position);
                    removed = true;
                }
                _ => {}
            }
            if !removed {
                index += 1;
            }
        }
    }

    /// Normalizes `term`.
    pub fn normalize_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        SoraniNormalizer::normalize(&mut chars);
        chars.into_iter().collect()
    }
}

/// Applies [`SoraniNormalizer`] to every token, Lucene's
/// `SoraniNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SoraniNormalizationFilter;

impl SoraniNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        SoraniNormalizationFilter
    }
}

impl TokenFilter for SoraniNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = SoraniNormalizer::normalize_str(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Hindi (Devanagari) orthography, Lucene's `HindiNormalizer`.
///
/// The rules come from the paper Lucene cites: `न्` becomes anusvara, the nukta
/// dot and the joined conjuncts (`क़` and friends) are decomposed to their base
/// letters, zero-width joiners and the virama are dropped, and the long vowels
/// and their composed forms shorten.
pub struct HindiNormalizer;

impl HindiNormalizer {
    /// Normalizes `chars` in place.
    pub fn normalize(chars: &mut Vec<char>) {
        let mut index: i32 = 0;
        while index < chars.len() as i32 {
            let position = index as usize;
            let mut removed = false;
            match chars[position] {
                // "na" before a virama becomes anusvara
                '\u{0928}' => {
                    if position + 1 < chars.len() && chars[position + 1] == '\u{094D}' {
                        chars[position] = '\u{0902}';
                        delete(chars, position + 1);
                    }
                }
                // chandrabindu -> anusvara
                '\u{0901}' => chars[position] = '\u{0902}',
                // nukta is dropped
                '\u{093C}' => {
                    delete(chars, position);
                    removed = true;
                }
                // the nukta composites decompose to their base letter
                '\u{0929}' => chars[position] = '\u{0928}',
                '\u{0931}' => chars[position] = '\u{0930}',
                '\u{0934}' => chars[position] = '\u{0933}',
                '\u{0958}' => chars[position] = '\u{0915}',
                '\u{0959}' => chars[position] = '\u{0916}',
                '\u{095A}' => chars[position] = '\u{0917}',
                '\u{095B}' => chars[position] = '\u{091C}',
                '\u{095C}' => chars[position] = '\u{0921}',
                '\u{095D}' => chars[position] = '\u{0922}',
                '\u{095E}' => chars[position] = '\u{092B}',
                '\u{095F}' => chars[position] = '\u{092F}',
                // zero-width joiners and the virama are dropped
                '\u{200D}' | '\u{200C}' | '\u{094D}' => {
                    delete(chars, position);
                    removed = true;
                }
                // the remaining short/long vowel shortenings
                '\u{0945}' | '\u{0946}' | '\u{0948}' => chars[position] = '\u{0947}',
                '\u{0949}' | '\u{094A}' | '\u{094C}' => chars[position] = '\u{094B}',
                '\u{090D}' | '\u{090E}' | '\u{0910}' => chars[position] = '\u{090F}',
                '\u{0911}' | '\u{0912}' | '\u{0914}' => chars[position] = '\u{0913}',
                '\u{0972}' | '\u{0906}' => chars[position] = '\u{0905}',
                '\u{0908}' => chars[position] = '\u{0907}',
                '\u{090A}' => chars[position] = '\u{0909}',
                '\u{0960}' => chars[position] = '\u{090B}',
                '\u{0961}' => chars[position] = '\u{090C}',
                '\u{0940}' => chars[position] = '\u{093F}',
                '\u{0942}' => chars[position] = '\u{0941}',
                '\u{0944}' => chars[position] = '\u{0943}',
                '\u{0963}' => chars[position] = '\u{0962}',
                _ => {}
            }
            if !removed {
                index += 1;
            }
        }
    }

    /// Normalizes `term`.
    pub fn normalize_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        HindiNormalizer::normalize(&mut chars);
        chars.into_iter().collect()
    }
}

/// Applies [`HindiNormalizer`] to every token, Lucene's
/// `HindiNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HindiNormalizationFilter;

impl HindiNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        HindiNormalizationFilter
    }
}

impl TokenFilter for HindiNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = HindiNormalizer::normalize_str(&token.term);
        }
        tokens
    }

    fn clone_box(&self) -> Box<dyn TokenFilter> {
        Box::new(*self)
    }
}

/// Bengali orthography, Lucene's `BengaliNormalizer`.
///
/// Beyond the simple letter mappings — `nga` to anusvara, the sibilants to `sa`,
/// the nukta composites to their base letters — it rewrites the `ja` and `ba`
/// phalaa conjuncts, which need the neighbouring virama and vowel signs, and it
/// handles the visarga at the end of a short word.
pub struct BengaliNormalizer;

impl BengaliNormalizer {
    /// Normalizes `chars` in place.
    pub fn normalize(chars: &mut Vec<char>) {
        let mut index: i32 = 0;
        while index < chars.len() as i32 {
            let position = index as usize;
            let mut step = 1;
            match chars[position] {
                // candrabindu is dropped
                '\u{0981}' => {
                    delete(chars, position);
                    step = 0;
                }
                // long i/u kar -> short
                '\u{09C0}' => chars[position] = '\u{09BF}',
                '\u{09C2}' => chars[position] = '\u{09C1}',
                // ka + virama + i-kar -> kha
                '\u{0995}' => {
                    if position + 2 < chars.len()
                        && chars[position + 1] == '\u{09CD}'
                        && chars[position + 2] == '\u{09BF}'
                    {
                        if index == 0 {
                            chars[position] = '\u{0996}';
                            delete(chars, position + 2);
                            delete(chars, position + 1);
                        } else {
                            chars[position + 1] = '\u{0996}';
                            delete(chars, position + 2);
                        }
                    }
                }
                // nga -> anusvara
                '\u{0999}' => chars[position] = '\u{0982}',
                // the ja phalaa forms
                '\u{09AF}' => {
                    if index - 2 == 0 && chars[(index - 1) as usize] == '\u{09CD}' {
                        chars[(index - 1) as usize] = '\u{09C7}';
                        if position + 1 < chars.len() && chars[position + 1] == '\u{09BE}' {
                            delete(chars, position + 1);
                        }
                        delete(chars, position);
                        step = 0;
                    } else if index > 0 && chars[(index - 1) as usize] == '\u{09CD}' {
                        delete(chars, position);
                        delete(chars, (index - 1) as usize);
                        step = -1;
                    }
                }
                // the ba phalaa forms
                '\u{09AC}' => {
                    if (index >= 1 && chars[position - 1] != '\u{09CD}') || index == 0 {
                        // nothing
                    } else if index - 2 == 0
                        || (index - 5 >= 0 && chars[(index - 3) as usize] == '\u{09CD}')
                    {
                        delete(chars, position);
                        delete(chars, (index - 1) as usize);
                        step = -1;
                    } else if index - 2 >= 0 {
                        chars[(index - 1) as usize] = chars[(index - 2) as usize];
                        delete(chars, position);
                        step = 0;
                    }
                }
                // visarga: a short word ends in ha, a longer one loses it
                '\u{0983}' => {
                    if index == chars.len() as i32 - 1 {
                        if chars.len() <= 3 {
                            chars[position] = '\u{09B9}';
                        } else {
                            delete(chars, position);
                            step = 0;
                        }
                    } else {
                        chars[position] = chars[position + 1];
                    }
                }
                // sibilants -> sa, nna -> na, the rra forms -> ra
                '\u{09B6}' | '\u{09B7}' => chars[position] = '\u{09B8}',
                '\u{09A3}' => chars[position] = '\u{09A8}',
                '\u{09DC}' | '\u{09DD}' => chars[position] = '\u{09B0}',
                '\u{09CE}' => chars[position] = '\u{09A4}',
                _ => {}
            }
            index += step;
        }
    }

    /// Normalizes `term`.
    pub fn normalize_str(term: &str) -> String {
        let mut chars: Vec<char> = term.chars().collect();
        BengaliNormalizer::normalize(&mut chars);
        chars.into_iter().collect()
    }
}

/// Applies [`BengaliNormalizer`] to every token, Lucene's
/// `BengaliNormalizationFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BengaliNormalizationFilter;

impl BengaliNormalizationFilter {
    /// Creates the filter.
    pub const fn new() -> Self {
        BengaliNormalizationFilter
    }
}

impl TokenFilter for BengaliNormalizationFilter {
    fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        for token in &mut tokens {
            token.term = BengaliNormalizer::normalize_str(&token.term);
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

    /// Normalizes every pair and asserts the expected output, Lucene's `check`.
    fn check_all(normalize: fn(&str) -> String, cases: &[(&str, &str)]) {
        for (input, expected) in cases {
            assert_eq!(normalize(input), *expected, "normalizing {input:?}");
        }
    }

    fn token(term: &str) -> Token {
        Token {
            term: term.to_string(),
            ..Token::default()
        }
    }

    #[test]
    fn arabic_normalizer_matches_lucene() {
        check_all(
            ArabicNormalizer::normalize_str,
            &[
                ("\u{0622}\u{062C}\u{0646}", "\u{0627}\u{062C}\u{0646}"), // آجن -> اجن
                (
                    "\u{0623}\u{062D}\u{0645}\u{062F}",
                    "\u{0627}\u{062D}\u{0645}\u{062F}",
                ), // أحمد -> احمد
                (
                    "\u{0625}\u{0639}\u{0627}\u{0630}",
                    "\u{0627}\u{0639}\u{0627}\u{0630}",
                ), // إعاذ -> اعاذ
                ("\u{0628}\u{0646}\u{0649}", "\u{0628}\u{0646}\u{064A}"), // بنى -> بني
                (
                    "\u{0641}\u{0627}\u{0637}\u{0645}\u{0629}",
                    "\u{0641}\u{0627}\u{0637}\u{0645}\u{0647}",
                ), // فاطمة -> فاطمه
                (
                    "\u{0631}\u{0648}\u{0628}\u{0631}\u{0640}\u{0640}\u{0640}\u{062A}",
                    "\u{0631}\u{0648}\u{0628}\u{0631}\u{062A}",
                ), // tatweel dropped
                (
                    "\u{0645}\u{064E}\u{0628}\u{0646}\u{0627}",
                    "\u{0645}\u{0628}\u{0646}\u{0627}",
                ), // fatha dropped
                (
                    "\u{0639}\u{0644}\u{0650}\u{064A}",
                    "\u{0639}\u{0644}\u{064A}",
                ), // kasra dropped
                (
                    "\u{0628}\u{064F}\u{0648}\u{0627}\u{062A}",
                    "\u{0628}\u{0648}\u{0627}\u{062A}",
                ), // damma dropped
                (
                    "\u{0648}\u{0644}\u{062F}\u{0627}\u{064B}",
                    "\u{0648}\u{0644}\u{062F}\u{0627}",
                ), // fathatan dropped
                (
                    "\u{0648}\u{0644}\u{062F}\u{064D}",
                    "\u{0648}\u{0644}\u{062F}",
                ), // kasratan dropped
                (
                    "\u{0648}\u{0644}\u{062F}\u{064C}",
                    "\u{0648}\u{0644}\u{062F}",
                ), // dammatan dropped
                (
                    "\u{0646}\u{0644}\u{0652}\u{0633}\u{0648}\u{0646}",
                    "\u{0646}\u{0644}\u{0633}\u{0648}\u{0646}",
                ), // sukun dropped
                (
                    "\u{0647}\u{062A}\u{0645}\u{064A}\u{0651}",
                    "\u{0647}\u{062A}\u{0645}\u{064A}",
                ), // shadda dropped
                ("", ""),
            ],
        );

        // The filter rewrites every token and clones itself.
        let filter = ArabicNormalizationFilter::new();
        let out = filter.filter(vec![
            token("\u{0623}\u{0645}"),
            token("\u{0628}\u{0646}\u{0649}"),
        ]);
        assert_eq!(out[0].term, "\u{0627}\u{0645}");
        assert_eq!(out[1].term, "\u{0628}\u{0646}\u{064A}");
        let clone = filter.clone_box();
        assert_eq!(clone.filter(vec![token("\u{0649}")])[0].term, "\u{064A}");
    }

    #[test]
    fn persian_normalizer_matches_lucene() {
        check_all(
            PersianNormalizer::normalize_str,
            &[
                ("\u{0647}\u{0627}\u{06CC}", "\u{0647}\u{0627}\u{064A}"), // های -> هاي
                ("\u{0647}\u{0627}\u{06D2}", "\u{0647}\u{0627}\u{064A}"), // هاے -> هاي
                (
                    "\u{06A9}\u{0634}\u{0627}\u{0646}\u{062F}\u{0646}",
                    "\u{0643}\u{0634}\u{0627}\u{0646}\u{062F}\u{0646}",
                ), // keheh -> kaf
                (
                    "\u{0643}\u{062A}\u{0627}\u{0628}\u{06C0}",
                    "\u{0643}\u{062A}\u{0627}\u{0628}\u{0647}",
                ), // heh yeh -> heh
                (
                    "\u{0643}\u{062A}\u{0627}\u{0628}\u{0647}\u{0654}",
                    "\u{0643}\u{062A}\u{0627}\u{0628}\u{0647}",
                ), // hamza above dropped
                (
                    "\u{0632}\u{0627}\u{062F}\u{06C1}",
                    "\u{0632}\u{0627}\u{062F}\u{0647}",
                ), // heh goal -> heh
                ("", ""),
            ],
        );

        let filter = PersianNormalizationFilter::new();
        assert_eq!(
            filter.filter(vec![token("\u{0647}\u{0627}\u{06CC}")])[0].term,
            "\u{0647}\u{0627}\u{064A}"
        );
        let clone = filter.clone_box();
        assert_eq!(clone.filter(vec![token("\u{06C1}")])[0].term, "\u{0647}");
    }

    #[test]
    fn sorani_normalizer_matches_lucene() {
        check_all(
            SoraniNormalizer::normalize_str,
            &[
                ("\u{064A}", "\u{06CC}"),
                ("\u{0649}", "\u{06CC}"),
                ("\u{06CC}", "\u{06CC}"),
                ("\u{0643}", "\u{06A9}"),
                ("\u{06A9}", "\u{06A9}"),
                // A heh before a zero-width non-joiner becomes ae.
                ("\u{0647}\u{200C}", "\u{06D5}"),
                ("\u{0647}\u{200C}\u{06A9}", "\u{06D5}\u{06A9}"),
                ("\u{06BE}", "\u{0647}"),
                ("\u{0629}", "\u{06D5}"),
                // Only the final heh becomes ae.
                ("\u{0647}\u{0647}\u{0647}", "\u{0647}\u{0647}\u{06D5}"),
                ("\u{0692}", "\u{0695}"),
                // Only an initial reh becomes rreh.
                ("\u{0631}\u{0631}\u{0631}", "\u{0695}\u{0631}\u{0631}"),
                // Tatweel, the short vowels and a lone ZWNJ vanish.
                ("\u{0640}", ""),
                ("\u{064B}", ""),
                ("\u{064C}", ""),
                ("\u{064D}", ""),
                ("\u{064E}", ""),
                ("\u{064F}", ""),
                ("\u{0650}", ""),
                ("\u{0651}", ""),
                ("\u{0652}", ""),
                ("\u{200C}", ""),
                ("", ""),
            ],
        );
        assert!(is_format('\u{200D}'));
        assert!(!is_format('a'));

        // A format character that is not otherwise special is dropped too.
        assert_eq!(SoraniNormalizer::normalize_str("a\u{200D}b"), "ab");

        let filter = SoraniNormalizationFilter::new();
        assert_eq!(filter.filter(vec![token("\u{0629}")])[0].term, "\u{06D5}");
        let clone = filter.clone_box();
        assert_eq!(clone.filter(vec![token("\u{0643}")])[0].term, "\u{06A9}");
    }

    #[test]
    fn hindi_normalizer_matches_lucene() {
        check_all(
            HindiNormalizer::normalize_str,
            &[
                // An example from the paper the Java cites.
                (
                    "\u{0905}\u{0901}\u{0917}\u{0930}\u{0947}\u{091C}\u{093C}\u{0940}",
                    "\u{0905}\u{0902}\u{0917}\u{0930}\u{0947}\u{091C}\u{093F}",
                ),
                (
                    "\u{0905}\u{0902}\u{0917}\u{0930}\u{0947}\u{091C}\u{093C}\u{0940}",
                    "\u{0905}\u{0902}\u{0917}\u{0930}\u{0947}\u{091C}\u{093F}",
                ),
                (
                    "\u{0905}\u{0902}\u{0917}\u{094D}\u{0930}\u{0947}\u{091C}\u{093C}\u{0940}",
                    "\u{0905}\u{0902}\u{0917}\u{0930}\u{0947}\u{091C}\u{093F}",
                ),
                // Nukta composites decompose to their base letter.
                (
                    "\u{0958}\u{093F}\u{0924}\u{093E}\u{092C}",
                    "\u{0915}\u{093F}\u{0924}\u{093E}\u{092C}",
                ),
                (
                    "\u{095E}\u{0930}\u{094D}\u{095B}",
                    "\u{092B}\u{0930}\u{091C}",
                ),
                (
                    "\u{0958}\u{0930}\u{094D}\u{095B}",
                    "\u{0915}\u{0930}\u{091C}",
                ),
                (
                    "\u{0931}\u{0934}\u{0959}\u{095A}\u{095C}\u{095D}\u{095F}",
                    "\u{0930}\u{0933}\u{0916}\u{0917}\u{0921}\u{0922}\u{092F}",
                ),
                // Zero-width joiners and the virama vanish.
                (
                    "\u{0936}\u{093E}\u{0930}\u{094D}\u{200D}\u{092E}\u{093E}",
                    "\u{0936}\u{093E}\u{0930}\u{092E}\u{093E}",
                ),
                (
                    "\u{0936}\u{093E}\u{0930}\u{094D}\u{200C}\u{092E}\u{093E}",
                    "\u{0936}\u{093E}\u{0930}\u{092E}\u{093E}",
                ),
                // The chandra forms and their long vowels shorten.
                (
                    "\u{0945}\u{0946}\u{0949}\u{094A}\u{090D}\u{090E}\u{0911}\u{0912}\u{0972}",
                    "\u{0947}\u{0947}\u{094B}\u{094B}\u{090F}\u{090F}\u{0913}\u{0913}\u{0905}",
                ),
                (
                    "\u{0906}\u{0908}\u{090A}\u{0960}\u{0961}\u{0910}\u{0914}\u{0940}\u{0942}\u{0944}\u{0963}\u{0948}\u{094C}",
                    "\u{0905}\u{0907}\u{0909}\u{090B}\u{090C}\u{090F}\u{0913}\u{093F}\u{0941}\u{0943}\u{0962}\u{0947}\u{094B}",
                ),
                ("", ""),
            ],
        );

        let filter = HindiNormalizationFilter::new();
        assert_eq!(filter.filter(vec![token("\u{0958}")])[0].term, "\u{0915}");
        let clone = filter.clone_box();
        assert_eq!(clone.filter(vec![token("\u{0906}")])[0].term, "\u{0905}");
    }

    #[test]
    fn bengali_normalizer_matches_lucene() {
        check_all(
            BengaliNormalizer::normalize_str,
            &[
                (
                    "\u{099A}\u{09BE}\u{0981}\u{09A6}",
                    "\u{099A}\u{09BE}\u{09A6}",
                ), // চাঁদ -> চাদ
                (
                    "\u{09AC}\u{09BE}\u{09DC}\u{09C0}",
                    "\u{09AC}\u{09BE}\u{09B0}\u{09BF}",
                ), // বাড়ী -> বারি
                ("\u{09A4}\u{09C0}\u{09B0}", "\u{09A4}\u{09BF}\u{09B0}"), // তীর -> তির
                ("\u{09AD}\u{09C2}\u{09B2}", "\u{09AD}\u{09C1}\u{09B2}"), // ভূল -> ভুল
                (
                    "\u{0985}\u{09A8}\u{09C2}\u{09AA}",
                    "\u{0985}\u{09A8}\u{09C1}\u{09AA}",
                ), // অনূপ -> অনুপ
                (
                    "\u{09AC}\u{09BE}\u{0999}\u{09B2}\u{09BE}",
                    "\u{09AC}\u{09BE}\u{0982}\u{09B2}\u{09BE}",
                ), // বাঙলা -> বাংলা
                (
                    "\u{09AC}\u{09CD}\u{09AF}\u{09BE}\u{0995}\u{09CD}\u{09A4}\u{09BF}",
                    "\u{09AC}\u{09C7}\u{0995}\u{09CD}\u{09A4}\u{09BF}",
                ), // ব্যাক্তি -> বেক্তি
                (
                    "\u{09B8}\u{09A8}\u{09CD}\u{09A7}\u{09CD}\u{09AF}\u{09BE}",
                    "\u{09B8}\u{09A8}\u{09CD}\u{09A7}\u{09BE}",
                ), // সন্ধ্যা -> সন্ধা
                (
                    "\u{09B8}\u{09CD}\u{09AC}\u{09A6}\u{09C7}\u{09B6}",
                    "\u{09B8}\u{09A6}\u{09C7}\u{09B8}",
                ), // স্বদেশ -> সদেস
                (
                    "\u{09A4}\u{09A4}\u{09CD}\u{09A4}\u{09CD}\u{09AC}",
                    "\u{09A4}\u{09A4}\u{09CD}\u{09A4}",
                ), // তত্ত্ব -> তত্ত
                (
                    "\u{09AC}\u{09BF}\u{09B6}\u{09CD}\u{09AC}",
                    "\u{09AC}\u{09BF}\u{09B8}\u{09B8}",
                ), // বিশ্ব -> বিসস
                (
                    "\u{09A6}\u{09C1}\u{0983}\u{0996}",
                    "\u{09A6}\u{09C1}\u{0996}\u{0996}",
                ), // দুঃখ -> দুখখ
                ("\u{0989}\u{0983}", "\u{0989}\u{09B9}"),                 // উঃ -> উহ
                (
                    "\u{09AA}\u{09C1}\u{09A8}\u{0983}",
                    "\u{09AA}\u{09C1}\u{09A8}",
                ), // পুনঃ -> পুন
                ("\u{0995}\u{09A3}\u{09BE}", "\u{0995}\u{09A8}\u{09BE}"), // কণা -> কনা
                (
                    "\u{09B6}\u{09B0}\u{09C0}\u{09B0}",
                    "\u{09B8}\u{09B0}\u{09BF}\u{09B0}",
                ), // শরীর -> সরির
                ("", ""),
            ],
        );

        let filter = BengaliNormalizationFilter::new();
        assert_eq!(filter.filter(vec![token("\u{09A3}")])[0].term, "\u{09A8}");
        let clone = filter.clone_box();
        assert_eq!(clone.filter(vec![token("\u{09B7}")])[0].term, "\u{09B8}");
    }
}
