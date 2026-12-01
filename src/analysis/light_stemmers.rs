//! The "light" and "minimal" stemmers of Lucene's language packages.
//!
//! These are the rule-based stemmers that only remove common inflections — far
//! lighter than the Snowball algorithms — and each ships with its
//! `TokenFilter`. The tables below are the Java ones, thresholds included.

use super::token_filter::TokenFilter;
use super::tokenizer::Token;

/// Whether the first `len` characters of `chars` end with `suffix`.
fn ends_with(chars: &[char], len: usize, suffix: &str) -> bool {
    let suffix: Vec<char> = suffix.chars().collect();
    len >= suffix.len() && chars[len - suffix.len()..len] == suffix[..]
}

/// Builds a filter that applies `$stemmer` to every non-keyword token.
macro_rules! stem_filter {
    ($filter:ident, $stemmer:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, Default)]
        pub struct $filter;

        impl $filter {
            /// Creates the filter.
            pub const fn new() -> Self {
                $filter
            }
        }

        impl TokenFilter for $filter {
            fn filter(&self, mut tokens: Vec<Token>) -> Vec<Token> {
                for token in &mut tokens {
                    if !token.keyword {
                        token.term = $stemmer::stem_str(&token.term);
                    }
                }
                tokens
            }

            fn clone_box(&self) -> Box<dyn TokenFilter> {
                Box::new(*self)
            }
        }
    };
}

/// A wrapper that runs a `stem` function over a term and collects the result.
macro_rules! stemmer {
    ($stemmer:ident, $doc:literal) => {
        #[doc = $doc]
        pub struct $stemmer;

        impl $stemmer {
            /// Stems `term`.
            pub fn stem_str(term: &str) -> String {
                let mut chars: Vec<char> = term.chars().collect();
                $stemmer::stem(&mut chars);
                chars.into_iter().collect()
            }
        }
    };
}

stemmer!(
    EnglishMinimalStemmer,
    "Removes plural `-s`/`-es`, Lucene's `EnglishMinimalStemmer`."
);

impl EnglishMinimalStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let len = chars.len();
        if len < 3 || chars[len - 1] != 's' {
            return;
        }
        let new_len = match chars[len - 2] {
            'u' | 's' => len,
            'e' => {
                if len > 3
                    && chars[len - 3] == 'i'
                    && chars[len - 4] != 'a'
                    && chars[len - 4] != 'e'
                {
                    chars[len - 3] = 'y';
                    len - 2
                } else if chars[len - 3] == 'i'
                    || chars[len - 3] == 'a'
                    || chars[len - 3] == 'o'
                    || chars[len - 3] == 'e'
                {
                    len
                } else {
                    len - 1
                }
            }
            _ => len - 1,
        };
        chars.truncate(new_len);
    }
}

stem_filter!(
    EnglishMinimalStemFilter,
    EnglishMinimalStemmer,
    "Applies [`EnglishMinimalStemmer`], Lucene's `EnglishMinimalStemFilter`."
);

stemmer!(
    GermanMinimalStemmer,
    "Removes German plural endings and folds umlauts, Lucene's `GermanMinimalStemmer`."
);

impl GermanMinimalStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let len = chars.len();
        if len < 5 {
            return;
        }
        for ch in chars.iter_mut() {
            match *ch {
                'ä' => *ch = 'a',
                'ö' => *ch = 'o',
                'ü' => *ch = 'u',
                _ => {}
            }
        }

        if len > 6 && chars[len - 3] == 'n' && chars[len - 2] == 'e' && chars[len - 1] == 'n' {
            chars.truncate(len - 3);
            return;
        }

        if len > 5 {
            let shortened = match chars[len - 1] {
                'n' if chars[len - 2] == 'e' => Some(len - 2),
                'e' if chars[len - 2] == 's' => Some(len - 2),
                's' if chars[len - 2] == 'e' => Some(len - 2),
                'r' if chars[len - 2] == 'e' => Some(len - 2),
                _ => None,
            };
            if let Some(new_len) = shortened {
                chars.truncate(new_len);
                return;
            }
        }

        match chars[len - 1] {
            'n' | 'e' | 's' | 'r' => chars.truncate(len - 1),
            _ => {}
        }
    }
}

stem_filter!(
    GermanMinimalStemFilter,
    GermanMinimalStemmer,
    "Applies [`GermanMinimalStemmer`], Lucene's `GermanMinimalStemFilter`."
);

stemmer!(
    GermanLightStemmer,
    "Removes German plural endings with a two-step rule, Lucene's `GermanLightStemmer`."
);

/// Whether `ch` may end a German stem before an `s`.
fn st_ending(ch: char) -> bool {
    matches!(
        ch,
        'b' | 'd' | 'f' | 'g' | 'h' | 'k' | 'l' | 'm' | 'n' | 't'
    )
}

impl GermanLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        for ch in chars.iter_mut() {
            match *ch {
                'ä' | 'à' | 'á' | 'â' => *ch = 'a',
                'ö' | 'ò' | 'ó' | 'ô' => *ch = 'o',
                'ï' | 'ì' | 'í' | 'î' => *ch = 'i',
                'ü' | 'ù' | 'ú' | 'û' => *ch = 'u',
                _ => {}
            }
        }
        let len = GermanLightStemmer::step1(chars);
        let len = GermanLightStemmer::step2(chars, len);
        chars.truncate(len);
    }

    fn step1(chars: &[char]) -> usize {
        let len = chars.len();
        if len > 5 && chars[len - 3..len] == ['e', 'r', 'n'] {
            return len - 3;
        }
        if len > 4 && chars[len - 2] == 'e' && matches!(chars[len - 1], 'm' | 'n' | 'r' | 's') {
            return len - 2;
        }
        if len > 3 && chars[len - 1] == 'e' {
            return len - 1;
        }
        if len > 3 && chars[len - 1] == 's' && st_ending(chars[len - 2]) {
            return len - 1;
        }
        len
    }

    fn step2(chars: &[char], len: usize) -> usize {
        if len > 5 && chars[len - 3..len] == ['e', 's', 't'] {
            return len - 3;
        }
        if len > 4 && chars[len - 2] == 'e' && (chars[len - 1] == 'r' || chars[len - 1] == 'n') {
            return len - 2;
        }
        if len > 4 && chars[len - 2] == 's' && chars[len - 1] == 't' && st_ending(chars[len - 3]) {
            return len - 2;
        }
        len
    }
}

stem_filter!(
    GermanLightStemFilter,
    GermanLightStemmer,
    "Applies [`GermanLightStemmer`], Lucene's `GermanLightStemFilter`."
);

stemmer!(
    PortugueseLightStemmer,
    "Removes Portuguese plurals and feminine endings, Lucene's `PortugueseLightStemmer`."
);

impl PortugueseLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let mut len = chars.len();
        if len < 4 {
            return;
        }
        len = PortugueseLightStemmer::remove_suffix(chars, len);
        if len > 3 && chars[len - 1] == 'a' {
            len = PortugueseLightStemmer::norm_feminine(chars, len);
        }
        if len > 4 && matches!(chars[len - 1], 'e' | 'a' | 'o') {
            len -= 1;
        }
        for ch in chars.iter_mut().take(len) {
            match *ch {
                'à' | 'á' | 'â' | 'ä' | 'ã' => *ch = 'a',
                'ò' | 'ó' | 'ô' | 'ö' | 'õ' => *ch = 'o',
                'è' | 'é' | 'ê' | 'ë' => *ch = 'e',
                'ù' | 'ú' | 'û' | 'ü' => *ch = 'u',
                'ì' | 'í' | 'î' | 'ï' => *ch = 'i',
                'ç' => *ch = 'c',
                _ => {}
            }
        }
        chars.truncate(len);
    }

    fn remove_suffix(chars: &mut [char], len: usize) -> usize {
        if len > 4 && ends_with(chars, len, "es") && matches!(chars[len - 3], 'r' | 's' | 'l' | 'z')
        {
            return len - 2;
        }

        if len > 3 && ends_with(chars, len, "ns") {
            chars[len - 2] = 'm';
            return len - 1;
        }

        if len > 4 && (ends_with(chars, len, "eis") || ends_with(chars, len, "éis")) {
            chars[len - 3] = 'e';
            chars[len - 2] = 'l';
            return len - 1;
        }

        if len > 4 && ends_with(chars, len, "ais") {
            chars[len - 2] = 'l';
            return len - 1;
        }

        if len > 4 && ends_with(chars, len, "óis") {
            chars[len - 3] = 'o';
            chars[len - 2] = 'l';
            return len - 1;
        }

        if len > 4 && ends_with(chars, len, "is") {
            chars[len - 1] = 'l';
            return len;
        }

        if len > 3 && (ends_with(chars, len, "ões") || ends_with(chars, len, "ães")) {
            let shortened = len - 1;
            chars[shortened - 2] = 'ã';
            chars[shortened - 1] = 'o';
            return shortened;
        }

        if len > 6 && ends_with(chars, len, "mente") {
            return len - 5;
        }

        if len > 3 && chars[len - 1] == 's' {
            return len - 1;
        }
        len
    }

    fn norm_feminine(chars: &mut [char], len: usize) -> usize {
        if len > 7
            && (ends_with(chars, len, "inha")
                || ends_with(chars, len, "iaca")
                || ends_with(chars, len, "eira"))
        {
            chars[len - 1] = 'o';
            return len;
        }

        if len > 6 {
            if ends_with(chars, len, "osa")
                || ends_with(chars, len, "ica")
                || ends_with(chars, len, "ida")
                || ends_with(chars, len, "ada")
                || ends_with(chars, len, "iva")
                || ends_with(chars, len, "ama")
            {
                chars[len - 1] = 'o';
                return len;
            }

            if ends_with(chars, len, "ona") {
                chars[len - 3] = 'ã';
                chars[len - 2] = 'o';
                return len - 1;
            }

            if ends_with(chars, len, "ora") {
                return len - 1;
            }

            if ends_with(chars, len, "esa") {
                chars[len - 3] = 'ê';
                return len - 1;
            }

            if ends_with(chars, len, "na") {
                chars[len - 1] = 'o';
                return len;
            }
        }
        len
    }
}

stem_filter!(
    PortugueseLightStemFilter,
    PortugueseLightStemmer,
    "Applies [`PortugueseLightStemmer`], Lucene's `PortugueseLightStemFilter`."
);

stemmer!(
    SpanishLightStemmer,
    "Removes Spanish gender and plural endings, Lucene's `SpanishLightStemmer`."
);

impl SpanishLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let len = chars.len();
        if len < 5 {
            return;
        }
        for ch in chars.iter_mut() {
            match *ch {
                'à' | 'á' | 'â' | 'ä' => *ch = 'a',
                'ò' | 'ó' | 'ô' | 'ö' => *ch = 'o',
                'è' | 'é' | 'ê' | 'ë' => *ch = 'e',
                'ù' | 'ú' | 'û' | 'ü' => *ch = 'u',
                'ì' | 'í' | 'î' | 'ï' => *ch = 'i',
                _ => {}
            }
        }
        let new_len = match chars[len - 1] {
            'o' | 'a' | 'e' => len - 1,
            's' => {
                if chars[len - 2] == 'e' && chars[len - 3] == 's' && chars[len - 4] == 'e' {
                    len - 2
                } else if chars[len - 2] == 'e' && chars[len - 3] == 'c' {
                    chars[len - 3] = 'z';
                    len - 2
                } else if chars[len - 2] == 'o' || chars[len - 2] == 'a' || chars[len - 2] == 'e' {
                    len - 2
                } else {
                    len
                }
            }
            _ => len,
        };
        chars.truncate(new_len);
    }
}

stem_filter!(
    SpanishLightStemFilter,
    SpanishLightStemmer,
    "Applies [`SpanishLightStemmer`], Lucene's `SpanishLightStemFilter`."
);

stemmer!(
    RussianLightStemmer,
    "Removes Russian case endings, Lucene's `RussianLightStemmer`."
);

impl RussianLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let len = RussianLightStemmer::remove_case(chars);
        let len = RussianLightStemmer::normalize(chars, len);
        chars.truncate(len);
    }

    fn normalize(chars: &[char], len: usize) -> usize {
        if len > 3 {
            match chars[len - 1] {
                'ь' | 'и' => return len - 1,
                'н' if chars[len - 2] == 'н' => return len - 1,
                _ => {}
            }
        }
        len
    }

    fn remove_case(chars: &[char]) -> usize {
        let len = chars.len();
        if len > 6 && (ends_with(chars, len, "иями") || ends_with(chars, len, "оями")) {
            return len - 4;
        }

        if len > 5
            && [
                "иям", "иях", "оях", "ями", "оям", "оьв", "ами", "его", "ему", "ери", "ими", "ого",
                "ому", "ыми", "оев",
            ]
            .iter()
            .any(|suffix| ends_with(chars, len, suffix))
        {
            return len - 3;
        }

        if len > 4
            && [
                "ая", "яя", "ях", "юю", "ах", "ею", "их", "ия", "ию", "ьв", "ою", "ую", "ям", "ых",
                "ея", "ам", "ем", "ей", "ём", "ев", "ий", "им", "ое", "ой", "ом", "ов", "ые", "ый",
                "ым", "ми",
            ]
            .iter()
            .any(|suffix| ends_with(chars, len, suffix))
        {
            return len - 2;
        }

        if len > 3 {
            match chars[len - 1] {
                'а' | 'е' | 'и' | 'о' | 'у' | 'й' | 'ы' | 'я' | 'ь' => return len - 1,
                _ => {}
            }
        }

        len
    }
}

stem_filter!(
    RussianLightStemFilter,
    RussianLightStemmer,
    "Applies [`RussianLightStemmer`], Lucene's `RussianLightStemFilter`."
);

stemmer!(
    SwedishLightStemmer,
    "Removes Swedish plural and definite endings, Lucene's `SwedishLightStemmer`."
);

impl SwedishLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let mut len = chars.len();
        if len > 4 && chars[len - 1] == 's' {
            len -= 1;
        }
        let new_len =
            if len > 7 && (ends_with(chars, len, "elser") || ends_with(chars, len, "heten")) {
                len - 5
            } else if len > 6
                && ["arne", "erna", "ande", "else", "aste", "orna", "aren"]
                    .iter()
                    .any(|suffix| ends_with(chars, len, suffix))
            {
                len - 4
            } else if len > 5
                && ["are", "ast", "het"]
                    .iter()
                    .any(|suffix| ends_with(chars, len, suffix))
            {
                len - 3
            } else if len > 4
                && ["ar", "er", "or", "en", "at", "te", "et"]
                    .iter()
                    .any(|suffix| ends_with(chars, len, suffix))
            {
                len - 2
            } else if len > 3 && matches!(chars[len - 1], 't' | 'a' | 'e' | 'n') {
                len - 1
            } else {
                len
            };
        chars.truncate(new_len);
    }
}

stem_filter!(
    SwedishLightStemFilter,
    SwedishLightStemmer,
    "Applies [`SwedishLightStemmer`], Lucene's `SwedishLightStemFilter`."
);

stemmer!(
    FrenchLightStemmer,
    "The UniNE light stemmer for French (Savoy), Lucene's `FrenchLightStemmer`."
);

impl FrenchLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let mut len = chars.len();
        if len > 5 && chars[len - 1] == 'x' {
            if chars[len - 3] == 'a' && chars[len - 2] == 'u' && chars[len - 4] != 'e' {
                chars[len - 2] = 'l';
            }
            len -= 1;
        }
        if len > 3 && chars[len - 1] == 'x' {
            len -= 1;
        }
        if len > 3 && chars[len - 1] == 's' {
            len -= 1;
        }

        if len > 9 && ends_with(chars, len, "issement") {
            len -= 6;
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 8 && ends_with(chars, len, "issant") {
            len -= 4;
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 6 && ends_with(chars, len, "ement") {
            len -= 4;
            if len > 3 && ends_with(chars, len, "ive") {
                len -= 1;
                chars[len - 1] = 'f';
            }
            Self::finish(chars, len);
            return;
        }
        if len > 11 && ends_with(chars, len, "ficatrice") {
            len -= 5;
            chars[len - 2] = 'e';
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 10 && ends_with(chars, len, "ficateur") {
            len -= 4;
            chars[len - 2] = 'e';
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 9 && ends_with(chars, len, "catrice") {
            len -= 3;
            chars[len - 4] = 'q';
            chars[len - 3] = 'u';
            chars[len - 2] = 'e';
            Self::finish(chars, len);
            return;
        }
        if len > 8 && ends_with(chars, len, "cateur") {
            len -= 2;
            chars[len - 4] = 'q';
            chars[len - 3] = 'u';
            chars[len - 2] = 'e';
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 8 && ends_with(chars, len, "atrice") {
            len -= 4;
            chars[len - 2] = 'e';
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 7 && ends_with(chars, len, "ateur") {
            len -= 3;
            chars[len - 2] = 'e';
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 6 && ends_with(chars, len, "trice") {
            len -= 1;
            chars[len - 3] = 'e';
            chars[len - 2] = 'u';
            chars[len - 1] = 'r';
        }
        if len > 5 && ends_with(chars, len, "ième") {
            len -= 4;
            Self::finish(chars, len);
            return;
        }
        if len > 7 && ends_with(chars, len, "teuse") {
            len -= 2;
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 6 && ends_with(chars, len, "teur") {
            len -= 1;
            chars[len - 1] = 'r';
            Self::finish(chars, len);
            return;
        }
        if len > 5 && ends_with(chars, len, "euse") {
            len -= 2;
            Self::finish(chars, len);
            return;
        }
        if len > 8 && ends_with(chars, len, "ère") {
            len -= 1;
            chars[len - 2] = 'e';
            Self::finish(chars, len);
            return;
        }
        if len > 7 && ends_with(chars, len, "ive") {
            len -= 1;
            chars[len - 1] = 'f';
            Self::finish(chars, len);
            return;
        }
        if len > 4 && (ends_with(chars, len, "folle") || ends_with(chars, len, "molle")) {
            len -= 2;
            chars[len - 1] = 'u';
            Self::finish(chars, len);
            return;
        }
        if len > 9 && ends_with(chars, len, "nnelle") {
            len -= 5;
            Self::finish(chars, len);
            return;
        }
        if len > 9 && ends_with(chars, len, "nnel") {
            len -= 3;
            Self::finish(chars, len);
            return;
        }
        if len > 4 && ends_with(chars, len, "ète") {
            len -= 1;
            chars[len - 2] = 'e';
        }
        if len > 8 && ends_with(chars, len, "ique") {
            len -= 4;
        }
        if len > 8 && ends_with(chars, len, "esse") {
            len -= 3;
            Self::finish(chars, len);
            return;
        }
        if len > 7 && ends_with(chars, len, "inage") {
            len -= 3;
            Self::finish(chars, len);
            return;
        }
        if len > 9 && ends_with(chars, len, "isation") {
            len -= 7;
            if len > 5 && ends_with(chars, len, "ual") {
                chars[len - 2] = 'e';
            }
            Self::finish(chars, len);
            return;
        }
        if len > 9 && ends_with(chars, len, "isateur") {
            len -= 7;
            Self::finish(chars, len);
            return;
        }
        if len > 8 && ends_with(chars, len, "ation") {
            len -= 5;
            Self::finish(chars, len);
            return;
        }
        if len > 8 && ends_with(chars, len, "ition") {
            len -= 5;
            Self::finish(chars, len);
            return;
        }
        Self::finish(chars, len);
    }

    /// Runs [`FrenchLightStemmer::norm`] and truncates to its result.
    fn finish(chars: &mut Vec<char>, len: usize) {
        let new_len = Self::norm(chars, len);
        chars.truncate(new_len);
    }

    /// Folds the accents and drops doubled letters, Lucene's `norm`.
    fn norm(chars: &mut Vec<char>, len: usize) -> usize {
        let mut len = len;
        if len > 4 {
            for ch in chars.iter_mut().take(len) {
                match *ch {
                    'à' | 'á' | 'â' => *ch = 'a',
                    'ô' => *ch = 'o',
                    'è' | 'é' | 'ê' => *ch = 'e',
                    'ù' | 'û' => *ch = 'u',
                    'î' => *ch = 'i',
                    'ç' => *ch = 'c',
                    _ => {}
                }
            }

            let mut ch = chars[0];
            let mut i = 1;
            while i < len {
                if chars[i] == ch && ch.is_alphabetic() {
                    chars.remove(i);
                    len -= 1;
                } else {
                    ch = chars[i];
                    i += 1;
                }
            }
        }

        if len > 4 && ends_with(chars, len, "ie") {
            len -= 2;
        }

        if len > 4 {
            if chars[len - 1] == 'r' {
                len -= 1;
            }
            if chars[len - 1] == 'e' {
                len -= 1;
            }
            if chars[len - 1] == 'e' {
                len -= 1;
            }
            if chars[len - 1] == chars[len - 2] && chars[len - 1].is_alphabetic() {
                len -= 1;
            }
        }
        len
    }
}

stem_filter!(
    FrenchLightStemFilter,
    FrenchLightStemmer,
    "Applies [`FrenchLightStemmer`], Lucene's `FrenchLightStemFilter`."
);

stemmer!(
    FrenchMinimalStemmer,
    "Removes the French plural inflections (Savoy), Lucene's `FrenchMinimalStemmer`."
);

impl FrenchMinimalStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let mut len = chars.len();
        if len < 6 {
            return;
        }

        if chars[len - 1] == 'x' {
            if chars[len - 3] == 'a' && chars[len - 2] == 'u' {
                chars[len - 2] = 'l';
            }
            chars.truncate(len - 1);
            return;
        }

        if chars[len - 1] == 's' {
            len -= 1;
        }
        if chars[len - 1] == 'r' {
            len -= 1;
        }
        if chars[len - 1] == 'e' {
            len -= 1;
        }
        if chars[len - 1] == 'é' {
            len -= 1;
        }
        if chars[len - 1] == chars[len - 2] && chars[len - 1].is_alphabetic() {
            len -= 1;
        }
        chars.truncate(len);
    }
}

stem_filter!(
    FrenchMinimalStemFilter,
    FrenchMinimalStemmer,
    "Applies [`FrenchMinimalStemmer`], Lucene's `FrenchMinimalStemFilter`."
);

stemmer!(
    ItalianLightStemmer,
    "The light stemmer for Italian (Savoy), Lucene's `ItalianLightStemmer`."
);

impl ItalianLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let len = chars.len();
        if len < 6 {
            return;
        }

        for ch in chars.iter_mut() {
            match *ch {
                'à' | 'á' | 'â' | 'ä' => *ch = 'a',
                'ò' | 'ó' | 'ô' | 'ö' => *ch = 'o',
                'è' | 'é' | 'ê' | 'ë' => *ch = 'e',
                'ù' | 'ú' | 'û' | 'ü' => *ch = 'u',
                'ì' | 'í' | 'î' | 'ï' => *ch = 'i',
                _ => {}
            }
        }

        let new_len = match chars[len - 1] {
            'e' => {
                if chars[len - 2] == 'i' || chars[len - 2] == 'h' {
                    len - 2
                } else {
                    len - 1
                }
            }
            'i' => {
                if chars[len - 2] == 'h' || chars[len - 2] == 'i' {
                    len - 2
                } else {
                    len - 1
                }
            }
            'a' | 'o' => {
                if chars[len - 2] == 'i' {
                    len - 2
                } else {
                    len - 1
                }
            }
            _ => len,
        };
        chars.truncate(new_len);
    }
}

stem_filter!(
    ItalianLightStemFilter,
    ItalianLightStemmer,
    "Applies [`ItalianLightStemmer`], Lucene's `ItalianLightStemFilter`."
);

stemmer!(
    FinnishLightStemmer,
    "The light stemmer for Finnish (Savoy), Lucene's `FinnishLightStemmer`."
);

impl FinnishLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let mut len = chars.len();
        if len < 4 {
            return;
        }

        for ch in chars.iter_mut() {
            match *ch {
                'ä' | 'å' => *ch = 'a',
                'ö' => *ch = 'o',
                _ => {}
            }
        }

        len = Self::step1(chars, len);
        len = Self::step2(chars, len);
        len = Self::step3(chars, len);
        len = Self::norm1(chars, len);
        len = Self::norm2(chars, len);
        chars.truncate(len);
    }

    /// Whether `ch` is a Finnish vowel.
    fn is_vowel(ch: char) -> bool {
        matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }

    /// Removes the enclitic `-kin`/`-ko` suffixes, Lucene's `step1`.
    fn step1(chars: &[char], len: usize) -> usize {
        let mut len = len;
        while len > 8 {
            if ends_with(chars, len, "kin") {
                len -= 3;
            } else if ends_with(chars, len, "ko") {
                len -= 2;
            } else {
                break;
            }
        }

        if len > 11 {
            if ends_with(chars, len, "dellinen") {
                return len - 8;
            }
            if ends_with(chars, len, "dellisuus") {
                return len - 9;
            }
        }
        len
    }

    /// Removes the case suffixes, Lucene's `step2`.
    fn step2(chars: &[char], len: usize) -> usize {
        if len > 5 {
            if ends_with(chars, len, "lla")
                || ends_with(chars, len, "tse")
                || ends_with(chars, len, "sti")
            {
                return len - 3;
            }
            if ends_with(chars, len, "ni") {
                return len - 2;
            }
            if ends_with(chars, len, "aa") {
                // aa -> a
                return len - 1;
            }
        }
        len
    }

    /// Removes the remaining noun endings, Lucene's `step3`.
    fn step3(chars: &mut [char], len: usize) -> usize {
        if len > 8 {
            if ends_with(chars, len, "nnen") {
                chars[len - 4] = 's';
                return len - 3;
            }
            if ends_with(chars, len, "ntena") {
                chars[len - 5] = 's';
                return len - 4;
            }
            if ends_with(chars, len, "tten") {
                return len - 4;
            }
            if ends_with(chars, len, "eiden") {
                return len - 5;
            }
        }

        if len > 6 {
            if ends_with(chars, len, "neen")
                || ends_with(chars, len, "niin")
                || ends_with(chars, len, "seen")
                || ends_with(chars, len, "teen")
                || ends_with(chars, len, "inen")
            {
                return len - 4;
            }
            if chars[len - 3] == 'h' && Self::is_vowel(chars[len - 2]) && chars[len - 1] == 'n' {
                return len - 3;
            }
            if ends_with(chars, len, "den") {
                chars[len - 3] = 's';
                return len - 2;
            }
            if ends_with(chars, len, "ksen") {
                chars[len - 4] = 's';
                return len - 3;
            }
            if ends_with(chars, len, "ssa")
                || ends_with(chars, len, "sta")
                || ends_with(chars, len, "lla")
                || ends_with(chars, len, "lta")
                || ends_with(chars, len, "tta")
                || ends_with(chars, len, "ksi")
                || ends_with(chars, len, "lle")
            {
                return len - 3;
            }
        }

        if len > 5 {
            if ends_with(chars, len, "na") || ends_with(chars, len, "ne") {
                return len - 2;
            }
            if ends_with(chars, len, "nei") {
                return len - 3;
            }
        }

        if len > 4 {
            if ends_with(chars, len, "ja") || ends_with(chars, len, "ta") {
                return len - 2;
            }
            if chars[len - 1] == 'a' {
                return len - 1;
            }
            if chars[len - 1] == 'n' && Self::is_vowel(chars[len - 2]) {
                return len - 2;
            }
            if chars[len - 1] == 'n' {
                return len - 1;
            }
        }

        len
    }

    /// Removes the `-hde` and trailing-vowel endings, Lucene's `norm1`.
    fn norm1(chars: &mut [char], len: usize) -> usize {
        if len > 5 && ends_with(chars, len, "hde") {
            chars[len - 3] = 'k';
            chars[len - 2] = 's';
            chars[len - 1] = 'i';
        }

        if len > 4 && (ends_with(chars, len, "ei") || ends_with(chars, len, "at")) {
            return len - 2;
        }

        if len > 3 && matches!(chars[len - 1], 't' | 's' | 'j' | 'e' | 'a' | 'i') {
            return len - 1;
        }

        len
    }

    /// Removes trailing `i` and the doubled `k`/`p`/`t`, Lucene's `norm2`.
    fn norm2(chars: &mut Vec<char>, len: usize) -> usize {
        let mut len = len;
        if len > 8 && matches!(chars[len - 1], 'e' | 'o' | 'u') {
            len -= 1;
        }

        if len > 4 {
            if chars[len - 1] == 'i' {
                len -= 1;
            }
            if len > 4 {
                let mut ch = chars[0];
                let mut i = 1;
                while i < len {
                    if chars[i] == ch && matches!(ch, 'k' | 'p' | 't') {
                        chars.remove(i);
                        len -= 1;
                    } else {
                        ch = chars[i];
                        i += 1;
                    }
                }
            }
        }

        len
    }
}

stem_filter!(
    FinnishLightStemFilter,
    FinnishLightStemmer,
    "Applies [`FinnishLightStemmer`], Lucene's `FinnishLightStemFilter`."
);

stemmer!(
    HungarianLightStemmer,
    "The UniNE light stemmer for Hungarian (Savoy), Lucene's `HungarianLightStemmer`."
);

impl HungarianLightStemmer {
    /// Stems `chars` in place.
    pub fn stem(chars: &mut Vec<char>) {
        let mut len = chars.len();
        for ch in chars.iter_mut() {
            match *ch {
                'á' => *ch = 'a',
                'ë' | 'é' => *ch = 'e',
                'í' => *ch = 'i',
                'ó' | 'ő' | 'õ' | 'ö' => *ch = 'o',
                'ú' | 'ű' | 'ũ' | 'û' | 'ü' => *ch = 'u',
                _ => {}
            }
        }

        len = Self::remove_case(chars, len);
        len = Self::remove_possessive(chars, len);
        len = Self::remove_plural(chars, len);
        chars.truncate(Self::normalize(chars, len));
    }

    /// Whether `ch` is a Hungarian vowel.
    fn is_vowel(ch: char) -> bool {
        matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }

    /// Removes the case endings, Lucene's `removeCase`.
    fn remove_case(chars: &[char], len: usize) -> usize {
        if len > 6 && ends_with(chars, len, "kent") {
            return len - 4;
        }

        if len > 5 {
            if ends_with(chars, len, "nak")
                || ends_with(chars, len, "nek")
                || ends_with(chars, len, "val")
                || ends_with(chars, len, "vel")
                || ends_with(chars, len, "ert")
                || ends_with(chars, len, "rol")
                || ends_with(chars, len, "ban")
                || ends_with(chars, len, "ben")
                || ends_with(chars, len, "bol")
                || ends_with(chars, len, "nal")
                || ends_with(chars, len, "nel")
                || ends_with(chars, len, "hoz")
                || ends_with(chars, len, "hez")
                || ends_with(chars, len, "tol")
            {
                return len - 3;
            }
            if (ends_with(chars, len, "al") || ends_with(chars, len, "el"))
                && !Self::is_vowel(chars[len - 3])
                && chars[len - 3] == chars[len - 4]
            {
                return len - 3;
            }
        }

        if len > 4 {
            if ends_with(chars, len, "at")
                || ends_with(chars, len, "et")
                || ends_with(chars, len, "ot")
                || ends_with(chars, len, "va")
                || ends_with(chars, len, "ve")
                || ends_with(chars, len, "ra")
                || ends_with(chars, len, "re")
                || ends_with(chars, len, "ba")
                || ends_with(chars, len, "be")
                || ends_with(chars, len, "ul")
                || ends_with(chars, len, "ig")
            {
                return len - 2;
            }
            if (ends_with(chars, len, "on") || ends_with(chars, len, "en"))
                && !Self::is_vowel(chars[len - 3])
            {
                return len - 2;
            }
            match chars[len - 1] {
                't' | 'n' => return len - 1,
                'a' | 'e'
                    if chars[len - 2] == chars[len - 3] && !Self::is_vowel(chars[len - 2]) =>
                {
                    return len - 2;
                }
                _ => {}
            }
        }

        len
    }

    /// Removes the possessive endings, Lucene's `removePossessive`.
    fn remove_possessive(chars: &[char], len: usize) -> usize {
        if len > 6 {
            if !Self::is_vowel(chars[len - 5])
                && (ends_with(chars, len, "atok")
                    || ends_with(chars, len, "otok")
                    || ends_with(chars, len, "etek"))
            {
                return len - 4;
            }
            if ends_with(chars, len, "itek") || ends_with(chars, len, "itok") {
                return len - 4;
            }
        }

        if len > 5 {
            if !Self::is_vowel(chars[len - 4])
                && (ends_with(chars, len, "unk")
                    || ends_with(chars, len, "tok")
                    || ends_with(chars, len, "tek"))
            {
                return len - 3;
            }
            if Self::is_vowel(chars[len - 4]) && ends_with(chars, len, "juk") {
                return len - 3;
            }
            if ends_with(chars, len, "ink") {
                return len - 3;
            }
        }

        if len > 4 {
            if !Self::is_vowel(chars[len - 3])
                && (ends_with(chars, len, "am")
                    || ends_with(chars, len, "em")
                    || ends_with(chars, len, "om")
                    || ends_with(chars, len, "ad")
                    || ends_with(chars, len, "ed")
                    || ends_with(chars, len, "od")
                    || ends_with(chars, len, "uk"))
            {
                return len - 2;
            }
            if Self::is_vowel(chars[len - 3])
                && (ends_with(chars, len, "nk")
                    || ends_with(chars, len, "ja")
                    || ends_with(chars, len, "je"))
            {
                return len - 2;
            }
            if ends_with(chars, len, "im")
                || ends_with(chars, len, "id")
                || ends_with(chars, len, "ik")
            {
                return len - 2;
            }
        }

        if len > 3 {
            match chars[len - 1] {
                'a' | 'e' if !Self::is_vowel(chars[len - 2]) => return len - 1,
                'm' | 'd' if Self::is_vowel(chars[len - 2]) => return len - 1,
                'i' => return len - 1,
                _ => {}
            }
        }

        len
    }

    /// Removes the plural `-k`, Lucene's `removePlural`.
    fn remove_plural(chars: &[char], len: usize) -> usize {
        if len > 3 && chars[len - 1] == 'k' {
            if matches!(chars[len - 2], 'a' | 'o' | 'e') && len > 4 {
                len - 2
            } else {
                len - 1
            }
        } else {
            len
        }
    }

    /// Removes a final vowel, Lucene's `normalize`.
    fn normalize(chars: &[char], len: usize) -> usize {
        if len > 3 && matches!(chars[len - 1], 'a' | 'e' | 'i' | 'o') {
            len - 1
        } else {
            len
        }
    }
}

stem_filter!(
    HungarianLightStemFilter,
    HungarianLightStemmer,
    "Applies [`HungarianLightStemmer`], Lucene's `HungarianLightStemFilter`."
);

#[cfg(test)]
mod tests {
    use super::*;

    fn check_all(stem: fn(&str) -> String, cases: &[(&str, &str)]) {
        for (input, expected) in cases {
            assert_eq!(stem(input), *expected, "stemming {input:?}");
        }
    }

    fn token(term: &str) -> Token {
        Token {
            term: term.to_string(),
            ..Token::default()
        }
    }

    #[test]
    fn english_minimal_matches_lucene() {
        check_all(
            EnglishMinimalStemmer::stem_str,
            &[
                ("queries", "query"),
                ("phrases", "phrase"),
                ("corpus", "corpus"),
                ("stress", "stress"),
                ("kings", "king"),
                ("panels", "panel"),
                ("aerodynamics", "aerodynamic"),
                ("congress", "congress"),
                ("serious", "serious"),
                ("", ""),
            ],
        );
        let filter = EnglishMinimalStemFilter::new();
        assert_eq!(filter.filter(vec![token("queries")])[0].term, "query");
        assert_eq!(filter.clone_box().filter(vec![]).len(), 0);
    }

    #[test]
    fn german_minimal_matches_lucene() {
        check_all(
            GermanMinimalStemmer::stem_str,
            &[
                ("s\u{e4}ngerinnen", "sangerin"),
                ("frauen", "frau"),
                ("kenntnisse", "kenntnis"),
                ("staates", "staat"),
                ("bilder", "bild"),
                ("boote", "boot"),
                ("g\u{f6}tter", "gott"),
                ("\u{e4}pfel", "apfel"),
                ("", ""),
            ],
        );
        let filter = GermanMinimalStemFilter::new();
        assert_eq!(filter.filter(vec![token("bilder")])[0].term, "bild");
    }

    #[test]
    fn german_light_matches_the_vocabulary() {
        check_all(
            GermanLightStemmer::stem_str,
            &[
                ("aalglatten", "aalglatt"),
                ("aargauer", "aargau"),
                ("aasen", "aas"),
                ("aash\u{f6}llen", "aasholl"),
                ("abarten", "abart"),
                ("abbrechen", "abbrech"),
                ("", ""),
            ],
        );
        let filter = GermanLightStemFilter::new();
        assert_eq!(filter.filter(vec![token("abarten")])[0].term, "abart");
    }

    #[test]
    fn portuguese_light_matches_the_vocabulary() {
        check_all(
            PortugueseLightStemmer::stem_str,
            &[
                ("aacho", "aach"),
                ("abade", "abad"),
                ("abaixa", "abaix"),
                ("abalos", "abal"),
                ("abandona", "abanda"),
                ("abandonada", "abandonad"),
                ("abandonadas", "abandonad"),
                ("abandonado", "abandonad"),
                ("abandono", "abandon"),
                ("abacaxi", "abacaxi"),
                ("", ""),
            ],
        );
        let filter = PortugueseLightStemFilter::new();
        assert_eq!(
            filter.filter(vec![token("abandonadas")])[0].term,
            "abandonad"
        );
    }

    #[test]
    fn spanish_light_matches_the_vocabulary() {
        check_all(
            SpanishLightStemmer::stem_str,
            &[
                ("abaco", "abac"),
                ("abajo", "abaj"),
                ("abandera", "abander"),
                ("abandona", "abandon"),
                ("abandonada", "abandonad"),
                ("abandonado", "abandonad"),
                ("abandono", "abandon"),
                ("aar\u{f3}n", "aaron"),
                ("", ""),
            ],
        );
        let filter = SpanishLightStemFilter::new();
        assert_eq!(filter.filter(vec![token("abandono")])[0].term, "abandon");
    }

    #[test]
    fn russian_light_matches_the_vocabulary() {
        // The Cyrillic cases are escapes, taken from Lucene's `rulight.txt`.
        check_all(
            RussianLightStemmer::stem_str,
            &[
                (
                    "\u{430}\u{431}\u{438}\u{441}\u{441}\u{438}\u{43d}\u{438}\u{44e}",
                    "\u{430}\u{431}\u{438}\u{441}\u{441}\u{438}\u{43d}",
                ),
                (
                    "\u{430}\u{431}\u{43e}\u{43d}\u{435}\u{43c}\u{435}\u{43d}\u{442}\u{430}",
                    "\u{430}\u{431}\u{43e}\u{43d}\u{435}\u{43c}\u{435}\u{43d}\u{442}",
                ),
                (
                    "\u{430}\u{431}\u{43e}\u{43d}\u{438}\u{440}\u{43e}\u{432}\u{430}\u{43b}\u{441}\u{44f}",
                    "\u{430}\u{431}\u{43e}\u{43d}\u{438}\u{440}\u{43e}\u{432}\u{430}\u{43b}\u{441}",
                ),
                (
                    "\u{430}\u{431}\u{440}\u{438}\u{43a}\u{43e}\u{441}\u{44b}",
                    "\u{430}\u{431}\u{440}\u{438}\u{43a}\u{43e}\u{441}",
                ),
                ("", ""),
            ],
        );
        let filter = RussianLightStemFilter::new();
        assert_eq!(
            filter.filter(vec![token(
                "\u{430}\u{431}\u{440}\u{438}\u{43a}\u{43e}\u{441}\u{44b}"
            )])[0]
                .term,
            "\u{430}\u{431}\u{440}\u{438}\u{43a}\u{43e}\u{441}"
        );
    }

    #[test]
    fn swedish_light_matches_the_vocabulary() {
        check_all(
            SwedishLightStemmer::stem_str,
            &[
                ("aaele", "aael"),
                ("abba", "abb"),
                ("abborrar", "abborr"),
                ("abborrarna", "abborrarn"),
                ("abborre", "abborr"),
                ("abborrpinne", "abborrpinn"),
                ("abort", "abor"),
                ("abrahams", "abraham"),
                ("absint", "absin"),
                ("abskons", "absko"),
                ("absolut", "absolu"),
                ("ackompanjerade", "ackompanjerad"),
                ("", ""),
            ],
        );
        let filter = SwedishLightStemFilter::new();
        assert_eq!(filter.filter(vec![token("abborrar")])[0].term, "abborr");
    }
}
