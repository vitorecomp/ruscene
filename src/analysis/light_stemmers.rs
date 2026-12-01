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
