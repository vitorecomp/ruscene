//! The full analyzers of the language packages whose pieces live in
//! [`super::normalization`], [`super::stemmers`], [`super::indic`],
//! [`super::rslp`] and [`super::light_stemmers`].
//!
//! Each one mirrors the `createComponents` chain of its Lucene analyzer:
//! standard tokenization, lowercasing, an optional decimal-digit folding, the
//! language's normalizer and stemmer, and its default stop word list.

use std::collections::BTreeSet;

use super::albanian::{AlbanianLightStemFilter, AlbanianNormalizationFilter, AlbanianNormalizer};
use super::analyzer::Analyzer;
use super::bulgarian::BulgarianStemFilter;
use super::czech::CzechStemFilter;
use super::greek::GreekStemFilter;
use super::indic::IndicNormalizationFilter;
use super::indonesian::IndonesianStemFilter;
use super::latvian::LatvianStemFilter;
use super::light_stemmers::{
    FrenchLightStemFilter, GermanLightStemFilter, ItalianLightStemFilter,
    PortugueseLightStemFilter, SpanishLightStemFilter,
};
use super::normalization::{
    ArabicNormalizationFilter, BengaliNormalizationFilter, HindiNormalizationFilter,
    PersianNormalizationFilter, SoraniNormalizationFilter,
};
use super::rslp::GalicianStemFilter;
use super::serbian::SerbianNormalizationFilter;
use super::snowball_gen::{self, SnowballStemFilter};
use super::standard_analyzer::StandardAnalyzer;
use super::stemmers::{
    ArabicStemFilter, BengaliStemFilter, HindiStemFilter, PersianStemFilter, SoraniStemFilter,
};
use super::telugu::{TeluguNormalizationFilter, TeluguStemFilter};
use super::token_filter::{
    ApostropheFilter, DecimalDigitFilter, ElisionFilter, GermanNormalizationFilter,
    GreekLowerCaseFilter, IrishLowerCaseFilter, LowerCaseFilter, RomanianNormalizationFilter,
    SetKeywordMarkerFilter, StopFilter, TokenFilter, TurkishLowerCaseFilter,
};
use super::tokenizer::Token;

/// The Arabic default stop word list.
const ARABIC_STOPWORDS: &str = include_str!("stopwords/ar.txt");
/// The Persian default stop word list.
const PERSIAN_STOPWORDS: &str = include_str!("stopwords/fa.txt");
/// The Sorani default stop word list.
const SORANI_STOPWORDS: &str = include_str!("stopwords/ckb.txt");
/// The Hindi default stop word list.
const HINDI_STOPWORDS: &str = include_str!("stopwords/hi.txt");
/// The Bengali default stop word list.
const BENGALI_STOPWORDS: &str = include_str!("stopwords/bn.txt");
/// The Galician default stop word list.
const GALICIAN_STOPWORDS: &str = include_str!("stopwords/gl.txt");
/// The Portuguese (Snowball) default stop word list.
const PORTUGUESE_STOPWORDS: &str = include_str!("stopwords/pt.txt");
/// The Czech default stop word list.
const CZECH_STOPWORDS: &str = include_str!("stopwords/cz.txt");
/// The Latvian default stop word list.
const LATVIAN_STOPWORDS: &str = include_str!("stopwords/lv.txt");
/// The Indonesian default stop word list.
const INDONESIAN_STOPWORDS: &str = include_str!("stopwords/id.txt");
/// The Bulgarian default stop word list.
const BULGARIAN_STOPWORDS: &str = include_str!("stopwords/bg.txt");
/// The Albanian default stop word list.
const ALBANIAN_STOPWORDS: &str = include_str!("stopwords/sq.txt");
/// The Telugu default stop word list.
const TELUGU_STOPWORDS: &str = include_str!("stopwords/te.txt");
/// The Greek default stop word list.
const GREEK_STOPWORDS: &str = include_str!("stopwords/el.txt");
/// The Armenian default stop word list.
const ARMENIAN_STOPWORDS: &str = include_str!("stopwords/hy.txt");
/// The Basque default stop word list.
const BASQUE_STOPWORDS: &str = include_str!("stopwords/eu.txt");
/// The Catalan default stop word list.
const CATALAN_STOPWORDS: &str = include_str!("stopwords/ca.txt");
/// The Danish default stop word list.
const DANISH_STOPWORDS: &str = include_str!("stopwords/da.txt");
/// The Dutch default stop word list.
const DUTCH_STOPWORDS: &str = include_str!("stopwords/nl.txt");
/// The Estonian default stop word list.
const ESTONIAN_STOPWORDS: &str = include_str!("stopwords/et.txt");
/// The Finnish default stop word list.
const FINNISH_STOPWORDS: &str = include_str!("stopwords/fi.txt");
/// The French default stop word list.
const FRENCH_STOPWORDS: &str = include_str!("stopwords/fr.txt");
/// The German default stop word list.
const GERMAN_STOPWORDS: &str = include_str!("stopwords/de.txt");
/// The Hungarian default stop word list.
const HUNGARIAN_STOPWORDS: &str = include_str!("stopwords/hu.txt");
/// The Irish default stop word list.
const IRISH_STOPWORDS: &str = include_str!("stopwords/ga.txt");
/// The Italian default stop word list.
const ITALIAN_STOPWORDS: &str = include_str!("stopwords/it.txt");
/// The Lithuanian default stop word list.
const LITHUANIAN_STOPWORDS: &str = include_str!("stopwords/lt.txt");
/// The Nepali default stop word list.
const NEPALI_STOPWORDS: &str = include_str!("stopwords/ne.txt");
/// The Norwegian default stop word list.
const NORWEGIAN_STOPWORDS: &str = include_str!("stopwords/no.txt");
/// The Romanian default stop word list.
const ROMANIAN_STOPWORDS: &str = include_str!("stopwords/ro.txt");
/// The Russian default stop word list.
const RUSSIAN_STOPWORDS: &str = include_str!("stopwords/ru.txt");
/// The Serbian default stop word list.
const SERBIAN_STOPWORDS: &str = include_str!("stopwords/sr.txt");
/// The Spanish default stop word list.
const SPANISH_STOPWORDS: &str = include_str!("stopwords/es.txt");
/// The Swedish default stop word list.
const SWEDISH_STOPWORDS: &str = include_str!("stopwords/sv.txt");
/// The Tamil default stop word list.
const TAMIL_STOPWORDS: &str = include_str!("stopwords/ta.txt");
/// The Turkish default stop word list.
const TURKISH_STOPWORDS: &str = include_str!("stopwords/tr.txt");

/// The Catalan elision articles, `CatalanAnalyzer.DEFAULT_ARTICLES`.
const CATALAN_ARTICLES: [&str; 6] = ["d", "l", "m", "n", "s", "t"];
/// The French elision articles, `FrenchAnalyzer.DEFAULT_ARTICLES`.
const FRENCH_ARTICLES: [&str; 13] = [
    "l", "m", "t", "qu", "n", "s", "j", "d", "c", "jusqu", "quoiqu", "lorsqu", "puisqu",
];
/// The Italian elision articles, `ItalianAnalyzer.DEFAULT_ARTICLES`.
const ITALIAN_ARTICLES: [&str; 21] = [
    "c", "l", "all", "dall", "dell", "nell", "sull", "coll", "pell", "gl", "agl", "dagl", "degl",
    "negl", "sugl", "un", "m", "t", "s", "v", "d",
];
/// The Irish hyphenated prefixes, `IrishAnalyzer.HYPHENATIONS`.
const IRISH_HYPHENATIONS: [&str; 3] = ["h", "n", "t"];
/// The Irish elision articles, `IrishAnalyzer.DEFAULT_ARTICLES`.
const IRISH_ARTICLES: [&str; 3] = ["d", "m", "b"];

/// Parses a stop word list, Lucene's `WordlistLoader.getWordSet`.
///
/// Lines beginning with `#` are comments; every other line is split on
/// whitespace and each word is kept.
fn parse_wordlist(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        for word in line.split_whitespace() {
            words.push(word.to_string());
        }
    }
    words
}

/// Parses a Snowball word list, which uses `|` as its comment character and
/// allows a trailing comment on a word's line — Lucene's
/// `WordlistLoader.getSnowballWordSet`.
fn parse_snowball_wordlist(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for line in text.lines() {
        let line = match line.split_once('|') {
            Some((before, _)) => before,
            None => line,
        }
        .trim();
        if line.is_empty() {
            continue;
        }
        words.push(line.to_string());
    }
    words
}

/// An analyzer made of a standard tokenizer, a stop word set and a stem
/// exclusion set.
///
/// The five language analyzers differ only in the normalizer and stemmer they
/// insert, so they share this state and the [`standard_chain`] builder below.
#[derive(Clone, Debug)]
struct LanguageState {
    stop: StopFilter,
    stem_exclusions: BTreeSet<String>,
}

impl LanguageState {
    fn new(default: &str) -> Self {
        LanguageState {
            stop: StopFilter::new(parse_wordlist(default)),
            stem_exclusions: BTreeSet::new(),
        }
    }

    fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        LanguageState {
            stop: StopFilter::new(stopwords),
            stem_exclusions: BTreeSet::new(),
        }
    }

    fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        LanguageState {
            stop: StopFilter::new(stopwords),
            stem_exclusions: exclusions.into_iter().map(Into::into).collect(),
        }
    }

    /// Runs the common prefix: tokenize, lowercase, fold decimal digits and mark
    /// any stem exclusions.
    fn prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = DecimalDigitFilter::new().filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// The common prefix without the decimal-digit folding, which only the
    /// Arabic-script analyzers apply: tokenize, lowercase and mark any stem
    /// exclusions.
    fn plain_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = LowerCaseFilter::new().filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// The common prefix for analyzers that fold between lowercasing and the
    /// stop list (Albanian): tokenize, lowercase, apply `normalizer`, the stop
    /// words, then mark any stem exclusions — Lucene places the exclusion
    /// marker *after* the stop list here, so an excluded stop word is still
    /// removed.
    fn normalized_prelude<F: TokenFilter>(&self, text: &str, normalizer: &F) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = normalizer.filter(tokens);
        let tokens = self.stop_filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// The Telugu prefix, which has no lowercasing: tokenize, fold the
    /// decimal digits, mark any stem exclusions, then the Indic and Telugu
    /// normalizers, then the stop words — Lucene's `TeluguAnalyzer` order.
    fn telugu_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = DecimalDigitFilter::new().filter(tokens);
        let tokens = self.mark_exclusions(tokens);
        let tokens = IndicNormalizationFilter::new().filter(tokens);
        let tokens = TeluguNormalizationFilter::new().filter(tokens);
        self.stop_filter(tokens)
    }

    /// The Greek prefix: tokenize, then the Greek lowercasing and diacritic
    /// folding, and the stop words — Lucene's `GreekAnalyzer` order (there is
    /// no digit folding and no stem exclusion set).
    fn greek_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = GreekLowerCaseFilter::new().filter(tokens);
        self.stop_filter(tokens)
    }

    /// The prefix shared by Lucene's Snowball-based analyzers: tokenize,
    /// lowercase, the stop words, then mark the stem exclusions — Lucene places
    /// the exclusion marker *after* the stop list, so an excluded stop word is
    /// still removed.
    fn snowball_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = self.stop_filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// The Nepali and Tamil prefix, which folds decimal digits and runs the
    /// Indic normalizer *before* the stop list — Lucene's order in those
    /// analyzers, whose exclusion marker sits between the two.
    fn digit_indic_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = DecimalDigitFilter::new().filter(tokens);
        let tokens = self.mark_exclusions(tokens);
        let tokens = IndicNormalizationFilter::new().filter(tokens);
        self.stop_filter(tokens)
    }

    /// The Romanian prefix: tokenize, lowercase, the stop words, the
    /// cedilla-to-comma normalizer, then mark the stem exclusions.
    fn romanian_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = self.stop_filter(tokens);
        let tokens = RomanianNormalizationFilter::new().filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// The Catalan, French and Italian prefix: the elision filter runs *before*
    /// lowercasing (its article set is compared case-insensitively), then the
    /// stop words and the exclusion marker.
    fn elision_prelude<I, S>(&self, text: &str, articles: I) -> Vec<Token>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = ElisionFilter::new(articles).filter(tokens);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = self.stop_filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// The Irish prefix: the hyphenation stop list runs before the elision
    /// filter and the Irish lowercasing, then the ordinary stop list and the
    /// exclusion marker. Lucene builds the hyphenation set case-insensitively,
    /// so an upper-case `T` or `N` is dropped too.
    fn irish_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = StopFilter::new_ignore_case(IRISH_HYPHENATIONS).filter(tokens);
        let tokens = ElisionFilter::new(IRISH_ARTICLES).filter(tokens);
        let tokens = IrishLowerCaseFilter::new().filter(tokens);
        let tokens = self.stop_filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// The Turkish prefix: tokenize, the apostrophe filter, the Turkish
    /// lowercasing, the stop words, then the exclusion marker.
    fn turkish_prelude(&self, text: &str) -> Vec<Token> {
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = ApostropheFilter::new().filter(tokens);
        let tokens = TurkishLowerCaseFilter::new().filter(tokens);
        let tokens = self.stop_filter(tokens);
        self.mark_exclusions(tokens)
    }

    /// Marks the stem exclusions as keywords, if any are configured.
    fn mark_exclusions(&self, tokens: Vec<Token>) -> Vec<Token> {
        if self.stem_exclusions.is_empty() {
            tokens
        } else {
            SetKeywordMarkerFilter::new(self.stem_exclusions.iter().cloned()).filter(tokens)
        }
    }

    fn stop_filter(&self, tokens: Vec<Token>) -> Vec<Token> {
        self.stop.filter(tokens)
    }
}

/// The default Arabic stop words.
pub fn arabic_stopwords() -> Vec<String> {
    parse_wordlist(ARABIC_STOPWORDS)
}

/// The default Persian stop words.
pub fn persian_stopwords() -> Vec<String> {
    parse_wordlist(PERSIAN_STOPWORDS)
}

/// The default Sorani stop words.
pub fn sorani_stopwords() -> Vec<String> {
    parse_wordlist(SORANI_STOPWORDS)
}

/// The default Hindi stop words.
pub fn hindi_stopwords() -> Vec<String> {
    parse_wordlist(HINDI_STOPWORDS)
}

/// The default Bengali stop words.
pub fn bengali_stopwords() -> Vec<String> {
    parse_wordlist(BENGALI_STOPWORDS)
}

/// The default Galician stop words.
pub fn galician_stopwords() -> Vec<String> {
    parse_wordlist(GALICIAN_STOPWORDS)
}

/// The default Portuguese (Snowball) stop words.
pub fn portuguese_stopwords() -> Vec<String> {
    parse_snowball_wordlist(PORTUGUESE_STOPWORDS)
}

/// The default Czech stop words.
pub fn czech_stopwords() -> Vec<String> {
    parse_wordlist(CZECH_STOPWORDS)
}

/// The default Latvian stop words.
pub fn latvian_stopwords() -> Vec<String> {
    parse_wordlist(LATVIAN_STOPWORDS)
}

/// The default Indonesian stop words.
pub fn indonesian_stopwords() -> Vec<String> {
    parse_wordlist(INDONESIAN_STOPWORDS)
}

/// The default Bulgarian stop words.
pub fn bulgarian_stopwords() -> Vec<String> {
    parse_wordlist(BULGARIAN_STOPWORDS)
}

/// The default Albanian stop words, folded the way the analyzer will see them
/// (Lucene's `AlbanianAnalyzer.normalized`).
pub fn albanian_stopwords() -> Vec<String> {
    let normalizer = AlbanianNormalizer::new();
    parse_wordlist(ALBANIAN_STOPWORDS)
        .into_iter()
        .map(|word| normalizer.normalize_str(&word))
        .collect()
}

/// The default Telugu stop words.
pub fn telugu_stopwords() -> Vec<String> {
    parse_wordlist(TELUGU_STOPWORDS)
}

/// The default Greek stop words.
pub fn greek_stopwords() -> Vec<String> {
    parse_wordlist(GREEK_STOPWORDS)
}

/// The default Armenian stop words.
pub fn armenian_stopwords() -> Vec<String> {
    parse_wordlist(ARMENIAN_STOPWORDS)
}

/// The default Basque stop words.
pub fn basque_stopwords() -> Vec<String> {
    parse_wordlist(BASQUE_STOPWORDS)
}

/// The default Catalan stop words.
pub fn catalan_stopwords() -> Vec<String> {
    parse_wordlist(CATALAN_STOPWORDS)
}

/// The default Danish stop words.
pub fn danish_stopwords() -> Vec<String> {
    parse_snowball_wordlist(DANISH_STOPWORDS)
}

/// The default Dutch stop words.
pub fn dutch_stopwords() -> Vec<String> {
    parse_snowball_wordlist(DUTCH_STOPWORDS)
}

/// The default Estonian stop words.
pub fn estonian_stopwords() -> Vec<String> {
    parse_wordlist(ESTONIAN_STOPWORDS)
}

/// The default Finnish stop words.
pub fn finnish_stopwords() -> Vec<String> {
    parse_snowball_wordlist(FINNISH_STOPWORDS)
}

/// The default French stop words.
pub fn french_stopwords() -> Vec<String> {
    parse_snowball_wordlist(FRENCH_STOPWORDS)
}

/// The default German stop words.
pub fn german_stopwords() -> Vec<String> {
    parse_snowball_wordlist(GERMAN_STOPWORDS)
}

/// The default Hungarian stop words.
pub fn hungarian_stopwords() -> Vec<String> {
    parse_snowball_wordlist(HUNGARIAN_STOPWORDS)
}

/// The default Irish stop words.
pub fn irish_stopwords() -> Vec<String> {
    parse_snowball_wordlist(IRISH_STOPWORDS)
}

/// The default Italian stop words.
pub fn italian_stopwords() -> Vec<String> {
    parse_snowball_wordlist(ITALIAN_STOPWORDS)
}

/// The default Lithuanian stop words.
pub fn lithuanian_stopwords() -> Vec<String> {
    parse_wordlist(LITHUANIAN_STOPWORDS)
}

/// The default Nepali stop words.
pub fn nepali_stopwords() -> Vec<String> {
    parse_wordlist(NEPALI_STOPWORDS)
}

/// The default Norwegian stop words.
pub fn norwegian_stopwords() -> Vec<String> {
    parse_snowball_wordlist(NORWEGIAN_STOPWORDS)
}

/// The default Romanian stop words.
pub fn romanian_stopwords() -> Vec<String> {
    parse_wordlist(ROMANIAN_STOPWORDS)
}

/// The default Russian stop words.
pub fn russian_stopwords() -> Vec<String> {
    parse_snowball_wordlist(RUSSIAN_STOPWORDS)
}

/// The default Serbian stop words.
pub fn serbian_stopwords() -> Vec<String> {
    parse_wordlist(SERBIAN_STOPWORDS)
}

/// The default Spanish stop words.
pub fn spanish_stopwords() -> Vec<String> {
    parse_snowball_wordlist(SPANISH_STOPWORDS)
}

/// The default Swedish stop words.
pub fn swedish_stopwords() -> Vec<String> {
    parse_snowball_wordlist(SWEDISH_STOPWORDS)
}

/// The default Tamil stop words.
pub fn tamil_stopwords() -> Vec<String> {
    parse_wordlist(TAMIL_STOPWORDS)
}

/// The default Turkish stop words.
pub fn turkish_stopwords() -> Vec<String> {
    parse_wordlist(TURKISH_STOPWORDS)
}

/// The Arabic analyzer, Lucene's `ArabicAnalyzer`.
#[derive(Clone, Debug)]
pub struct ArabicAnalyzer {
    state: LanguageState,
}

impl Default for ArabicAnalyzer {
    fn default() -> Self {
        ArabicAnalyzer::new()
    }
}

impl ArabicAnalyzer {
    /// Creates an analyzer using the default Arabic stop words.
    pub fn new() -> Self {
        ArabicAnalyzer {
            state: LanguageState::new(ARABIC_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        ArabicAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        ArabicAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for ArabicAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        let tokens = self.state.stop_filter(tokens);
        let tokens = ArabicNormalizationFilter::new().filter(tokens);
        ArabicStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Persian analyzer, Lucene's `PersianAnalyzer`.
#[derive(Clone, Debug)]
pub struct PersianAnalyzer {
    state: LanguageState,
}

impl Default for PersianAnalyzer {
    fn default() -> Self {
        PersianAnalyzer::new()
    }
}

impl PersianAnalyzer {
    /// Creates an analyzer using the default Persian stop words.
    pub fn new() -> Self {
        PersianAnalyzer {
            state: LanguageState::new(PERSIAN_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        PersianAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        PersianAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for PersianAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        // Persian applies the Arabic normalizer first, then its own.
        let tokens = ArabicNormalizationFilter::new().filter(tokens);
        let tokens = PersianNormalizationFilter::new().filter(tokens);
        let tokens = self.state.stop_filter(tokens);
        PersianStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Sorani (Central Kurdish) analyzer, Lucene's `SoraniAnalyzer`.
#[derive(Clone, Debug)]
pub struct SoraniAnalyzer {
    state: LanguageState,
}

impl Default for SoraniAnalyzer {
    fn default() -> Self {
        SoraniAnalyzer::new()
    }
}

impl SoraniAnalyzer {
    /// Creates an analyzer using the default Sorani stop words.
    pub fn new() -> Self {
        SoraniAnalyzer {
            state: LanguageState::new(SORANI_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SoraniAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        SoraniAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for SoraniAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        // Sorani normalizes before lowercasing, matching its `createComponents`.
        let tokens = StandardAnalyzer::new().tokenize(text);
        let tokens = SoraniNormalizationFilter::new().filter(tokens);
        let tokens = LowerCaseFilter::new().filter(tokens);
        let tokens = DecimalDigitFilter::new().filter(tokens);
        let tokens = if self.state.stem_exclusions.is_empty() {
            tokens
        } else {
            SetKeywordMarkerFilter::new(self.state.stem_exclusions.iter().cloned()).filter(tokens)
        };
        let tokens = self.state.stop_filter(tokens);
        SoraniStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Hindi analyzer, Lucene's `HindiAnalyzer`.
#[derive(Clone, Debug)]
pub struct HindiAnalyzer {
    state: LanguageState,
}

impl Default for HindiAnalyzer {
    fn default() -> Self {
        HindiAnalyzer::new()
    }
}

impl HindiAnalyzer {
    /// Creates an analyzer using the default Hindi stop words.
    pub fn new() -> Self {
        HindiAnalyzer {
            state: LanguageState::new(HINDI_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        HindiAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        HindiAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for HindiAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        let tokens = IndicNormalizationFilter::new().filter(tokens);
        let tokens = HindiNormalizationFilter::new().filter(tokens);
        let tokens = self.state.stop_filter(tokens);
        HindiStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Bengali analyzer, Lucene's `BengaliAnalyzer`.
#[derive(Clone, Debug)]
pub struct BengaliAnalyzer {
    state: LanguageState,
}

impl Default for BengaliAnalyzer {
    fn default() -> Self {
        BengaliAnalyzer::new()
    }
}

impl BengaliAnalyzer {
    /// Creates an analyzer using the default Bengali stop words.
    pub fn new() -> Self {
        BengaliAnalyzer {
            state: LanguageState::new(BENGALI_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        BengaliAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        BengaliAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for BengaliAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.prelude(text);
        let tokens = IndicNormalizationFilter::new().filter(tokens);
        let tokens = BengaliNormalizationFilter::new().filter(tokens);
        let tokens = self.state.stop_filter(tokens);
        BengaliStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Galician analyzer, Lucene's `GalicianAnalyzer`.
///
/// Lucene's `createComponents` chain is a standard tokenizer, lowercasing, the
/// default stop words, an optional stem exclusion marker and the RSLP
/// [`GalicianStemFilter`]; there is no decimal-digit folding.
#[derive(Clone, Debug)]
pub struct GalicianAnalyzer {
    state: LanguageState,
}

impl Default for GalicianAnalyzer {
    fn default() -> Self {
        GalicianAnalyzer::new()
    }
}

impl GalicianAnalyzer {
    /// Creates an analyzer using the default Galician stop words.
    pub fn new() -> Self {
        GalicianAnalyzer {
            state: LanguageState::new(GALICIAN_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        GalicianAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        GalicianAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for GalicianAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.plain_prelude(text);
        let tokens = self.state.stop_filter(tokens);
        GalicianStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Portuguese analyzer, Lucene's `PortugueseAnalyzer`.
///
/// Despite the RSLP [`PortugueseStemmer`](super::rslp::PortugueseStemmer) being
/// available, Lucene's `PortugueseAnalyzer` uses the lighter
/// [`PortugueseLightStemFilter`]; the RSLP stemmer is exposed on its own for
/// callers that want it. There is no decimal-digit folding.
#[derive(Clone, Debug)]
pub struct PortugueseAnalyzer {
    state: LanguageState,
}

impl Default for PortugueseAnalyzer {
    fn default() -> Self {
        PortugueseAnalyzer::new()
    }
}

impl PortugueseAnalyzer {
    /// Creates an analyzer using the default Portuguese stop words.
    pub fn new() -> Self {
        PortugueseAnalyzer {
            state: LanguageState::new(PORTUGUESE_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        PortugueseAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        PortugueseAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for PortugueseAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.plain_prelude(text);
        let tokens = self.state.stop_filter(tokens);
        PortugueseLightStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Czech analyzer, Lucene's `CzechAnalyzer`.
///
/// A standard tokenizer, lowercasing, the default stop words, an optional stem
/// exclusion marker and the rule-based [`CzechStemFilter`]. The stemmer needs
/// its diacritics, so no normalizer is inserted; there is no decimal-digit
/// folding.
#[derive(Clone, Debug)]
pub struct CzechAnalyzer {
    state: LanguageState,
}

impl Default for CzechAnalyzer {
    fn default() -> Self {
        CzechAnalyzer::new()
    }
}

impl CzechAnalyzer {
    /// Creates an analyzer using the default Czech stop words.
    pub fn new() -> Self {
        CzechAnalyzer {
            state: LanguageState::new(CZECH_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        CzechAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        CzechAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for CzechAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.plain_prelude(text);
        let tokens = self.state.stop_filter(tokens);
        CzechStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Latvian analyzer, Lucene's `LatvianAnalyzer`.
///
/// A standard tokenizer, lowercasing, the default stop words, an optional stem
/// exclusion marker and the light [`LatvianStemFilter`]; there is no
/// decimal-digit folding.
#[derive(Clone, Debug)]
pub struct LatvianAnalyzer {
    state: LanguageState,
}

impl Default for LatvianAnalyzer {
    fn default() -> Self {
        LatvianAnalyzer::new()
    }
}

impl LatvianAnalyzer {
    /// Creates an analyzer using the default Latvian stop words.
    pub fn new() -> Self {
        LatvianAnalyzer {
            state: LanguageState::new(LATVIAN_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        LatvianAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        LatvianAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for LatvianAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.plain_prelude(text);
        let tokens = self.state.stop_filter(tokens);
        LatvianStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Indonesian analyzer, Lucene's `IndonesianAnalyzer`.
///
/// A standard tokenizer, lowercasing, the default stop words, an optional stem
/// exclusion marker and the full (derivational) [`IndonesianStemFilter`]; there
/// is no decimal-digit folding.
#[derive(Clone, Debug)]
pub struct IndonesianAnalyzer {
    state: LanguageState,
}

impl Default for IndonesianAnalyzer {
    fn default() -> Self {
        IndonesianAnalyzer::new()
    }
}

impl IndonesianAnalyzer {
    /// Creates an analyzer using the default Indonesian stop words.
    pub fn new() -> Self {
        IndonesianAnalyzer {
            state: LanguageState::new(INDONESIAN_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        IndonesianAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        IndonesianAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for IndonesianAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.plain_prelude(text);
        let tokens = self.state.stop_filter(tokens);
        IndonesianStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Bulgarian analyzer, Lucene's `BulgarianAnalyzer`.
///
/// A standard tokenizer, lowercasing, the default stop words, an optional stem
/// exclusion marker and the light [`BulgarianStemFilter`]; there is no
/// decimal-digit folding.
#[derive(Clone, Debug)]
pub struct BulgarianAnalyzer {
    state: LanguageState,
}

impl Default for BulgarianAnalyzer {
    fn default() -> Self {
        BulgarianAnalyzer::new()
    }
}

impl BulgarianAnalyzer {
    /// Creates an analyzer using the default Bulgarian stop words.
    pub fn new() -> Self {
        BulgarianAnalyzer {
            state: LanguageState::new(BULGARIAN_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        BulgarianAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        BulgarianAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for BulgarianAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.plain_prelude(text);
        let tokens = self.state.stop_filter(tokens);
        BulgarianStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Albanian analyzer, Lucene's `AlbanianAnalyzer`.
///
/// A standard tokenizer, lowercasing, the [`AlbanianNormalizationFilter`]
/// (which folds `ë`/`ç` and in-word apostrophes *before* the stop list, so the
/// list matches both `është` and `eshte`), the default stop words, an optional
/// stem exclusion marker and the light [`AlbanianLightStemFilter`]; there is no
/// decimal-digit folding.
#[derive(Clone, Debug)]
pub struct AlbanianAnalyzer {
    state: LanguageState,
}

impl Default for AlbanianAnalyzer {
    fn default() -> Self {
        AlbanianAnalyzer::new()
    }
}

impl AlbanianAnalyzer {
    /// Creates an analyzer using the default Albanian stop words.
    pub fn new() -> Self {
        AlbanianAnalyzer {
            state: LanguageState::with_stopwords(albanian_stopwords()),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    ///
    /// Lucene expects the caller to pass an already folded set here; the default
    /// [`albanian_stopwords`] is folded for you.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        AlbanianAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        AlbanianAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for AlbanianAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self
            .state
            .normalized_prelude(text, &AlbanianNormalizationFilter::new());
        AlbanianLightStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Telugu analyzer, Lucene's `TeluguAnalyzer`.
///
/// There is no lowercasing (Telugu has no case): a standard tokenizer, the
/// decimal-digit folding, the [`IndicNormalizationFilter`] and the
/// [`TeluguNormalizationFilter`], the default stop words, an optional stem
/// exclusion marker (placed before the normalizers, so an excluded word keeps
/// its normalized spelling) and the light [`TeluguStemFilter`].
#[derive(Clone, Debug)]
pub struct TeluguAnalyzer {
    state: LanguageState,
}

impl Default for TeluguAnalyzer {
    fn default() -> Self {
        TeluguAnalyzer::new()
    }
}

impl TeluguAnalyzer {
    /// Creates an analyzer using the default Telugu stop words.
    pub fn new() -> Self {
        TeluguAnalyzer {
            state: LanguageState::new(TELUGU_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        TeluguAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }

    /// Creates an analyzer removing `stopwords` and sparing `exclusions` from
    /// stemming.
    pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        J: IntoIterator<Item = T>,
        T: Into<String>,
    {
        TeluguAnalyzer {
            state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
        }
    }
}

impl Analyzer for TeluguAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.telugu_prelude(text);
        TeluguStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// The Greek analyzer, Lucene's `GreekAnalyzer`.
///
/// A standard tokenizer, the Greek lowercasing and diacritic folding (which
/// also standardises the final sigma), the default stop words and the
/// [`GreekStemFilter`].
#[derive(Clone, Debug)]
pub struct GreekAnalyzer {
    state: LanguageState,
}

impl Default for GreekAnalyzer {
    fn default() -> Self {
        GreekAnalyzer::new()
    }
}

impl GreekAnalyzer {
    /// Creates an analyzer using the default Greek stop words.
    pub fn new() -> Self {
        GreekAnalyzer {
            state: LanguageState::new(GREEK_STOPWORDS),
        }
    }

    /// Creates an analyzer removing `stopwords`.
    pub fn with_stopwords<I, S>(stopwords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        GreekAnalyzer {
            state: LanguageState::with_stopwords(stopwords),
        }
    }
}

impl Analyzer for GreekAnalyzer {
    fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
        let tokens = self.state.greek_prelude(text);
        GreekStemFilter::new().filter(tokens)
    }

    fn clone_box(&self) -> Box<dyn Analyzer> {
        Box::new(self.clone())
    }
}

/// Declares a language analyzer carrying Lucene's three constructors.
///
/// The `$body` is the tail of `analyze`, run over a `tokens` binding the caller
/// is expected to set up from one of the [`LanguageState`] preludes; the state
/// and the input text are bound to the closure's two parameters so the macro
/// stays hygienic.
macro_rules! language_analyzer {
    ($(#[$meta:meta])* $name:ident, $stopwords:expr, |$this:ident, $text:ident| $body:block) => {
        $(#[$meta])*
        #[derive(Clone, Debug)]
        pub struct $name {
            state: LanguageState,
        }

        impl Default for $name {
            fn default() -> Self {
                $name::new()
            }
        }

        impl $name {
            /// Creates an analyzer using the default stop words.
            pub fn new() -> Self {
                $name {
                    state: LanguageState::new($stopwords),
                }
            }

            /// Creates an analyzer removing `stopwords`.
            pub fn with_stopwords<I, S>(stopwords: I) -> Self
            where
                I: IntoIterator<Item = S>,
                S: Into<String>,
            {
                $name {
                    state: LanguageState::with_stopwords(stopwords),
                }
            }

            /// Creates an analyzer removing `stopwords` and sparing
            /// `exclusions` from stemming.
            pub fn with_stopwords_and_exclusions<I, S, J, T>(stopwords: I, exclusions: J) -> Self
            where
                I: IntoIterator<Item = S>,
                S: Into<String>,
                J: IntoIterator<Item = T>,
                T: Into<String>,
            {
                $name {
                    state: LanguageState::with_stopwords_and_exclusions(stopwords, exclusions),
                }
            }
        }

        impl Analyzer for $name {
            fn analyze(&self, _field: &str, text: &str) -> Vec<Token> {
                let $this = self;
                let $text = text;
                $body
            }

            fn clone_box(&self) -> Box<dyn Analyzer> {
                Box::new(self.clone())
            }
        }
    };
}

language_analyzer!(ArmenianAnalyzer, ARMENIAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::armenian::ArmenianStemmer::stem_str).filter(tokens)
});

language_analyzer!(BasqueAnalyzer, BASQUE_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::basque::BasqueStemmer::stem_str).filter(tokens)
});

language_analyzer!(CatalanAnalyzer, CATALAN_STOPWORDS, |this, text| {
    let tokens = this.state.elision_prelude(text, CATALAN_ARTICLES);
    SnowballStemFilter::new(snowball_gen::catalan::CatalanStemmer::stem_str).filter(tokens)
});

language_analyzer!(DanishAnalyzer, DANISH_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::danish::DanishStemmer::stem_str).filter(tokens)
});

language_analyzer!(DutchAnalyzer, DUTCH_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::dutch::DutchStemmer::stem_str).filter(tokens)
});

language_analyzer!(EstonianAnalyzer, ESTONIAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::estonian::EstonianStemmer::stem_str).filter(tokens)
});

language_analyzer!(FinnishAnalyzer, FINNISH_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::finnish::FinnishStemmer::stem_str).filter(tokens)
});

language_analyzer!(FrenchAnalyzer, FRENCH_STOPWORDS, |this, text| {
    let tokens = this.state.elision_prelude(text, FRENCH_ARTICLES);
    FrenchLightStemFilter::new().filter(tokens)
});

language_analyzer!(GermanAnalyzer, GERMAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    let tokens = GermanNormalizationFilter::new().filter(tokens);
    GermanLightStemFilter::new().filter(tokens)
});

language_analyzer!(HungarianAnalyzer, HUNGARIAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::hungarian::HungarianStemmer::stem_str).filter(tokens)
});

language_analyzer!(IrishAnalyzer, IRISH_STOPWORDS, |this, text| {
    let tokens = this.state.irish_prelude(text);
    SnowballStemFilter::new(snowball_gen::irish::IrishStemmer::stem_str).filter(tokens)
});

language_analyzer!(ItalianAnalyzer, ITALIAN_STOPWORDS, |this, text| {
    let tokens = this.state.elision_prelude(text, ITALIAN_ARTICLES);
    ItalianLightStemFilter::new().filter(tokens)
});

language_analyzer!(LithuanianAnalyzer, LITHUANIAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::lithuanian::LithuanianStemmer::stem_str).filter(tokens)
});

language_analyzer!(NepaliAnalyzer, NEPALI_STOPWORDS, |this, text| {
    let tokens = this.state.digit_indic_prelude(text);
    SnowballStemFilter::new(snowball_gen::nepali::NepaliStemmer::stem_str).filter(tokens)
});

language_analyzer!(NorwegianAnalyzer, NORWEGIAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::norwegian::NorwegianStemmer::stem_str).filter(tokens)
});

language_analyzer!(RomanianAnalyzer, ROMANIAN_STOPWORDS, |this, text| {
    let tokens = this.state.romanian_prelude(text);
    SnowballStemFilter::new(snowball_gen::romanian::RomanianStemmer::stem_str).filter(tokens)
});

language_analyzer!(RussianAnalyzer, RUSSIAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::russian::RussianStemmer::stem_str).filter(tokens)
});

language_analyzer!(SerbianAnalyzer, SERBIAN_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    let tokens = SnowballStemFilter::new(snowball_gen::serbian_snowball::SerbianStemmer::stem_str)
        .filter(tokens);
    SerbianNormalizationFilter::new().filter(tokens)
});

language_analyzer!(SpanishAnalyzer, SPANISH_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SpanishLightStemFilter::new().filter(tokens)
});

language_analyzer!(SwedishAnalyzer, SWEDISH_STOPWORDS, |this, text| {
    let tokens = this.state.snowball_prelude(text);
    SnowballStemFilter::new(snowball_gen::swedish::SwedishStemmer::stem_str).filter(tokens)
});

language_analyzer!(TamilAnalyzer, TAMIL_STOPWORDS, |this, text| {
    let tokens = this.state.digit_indic_prelude(text);
    SnowballStemFilter::new(snowball_gen::tamil::TamilStemmer::stem_str).filter(tokens)
});

language_analyzer!(TurkishAnalyzer, TURKISH_STOPWORDS, |this, text| {
    let tokens = this.state.turkish_prelude(text);
    SnowballStemFilter::new(snowball_gen::turkish::TurkishStemmer::stem_str).filter(tokens)
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::light_stemmers::{
        FrenchLightStemmer, GermanLightStemmer, ItalianLightStemmer, SpanishLightStemmer,
    };

    fn terms(analyzer: &dyn Analyzer, text: &str) -> Vec<String> {
        analyzer.terms("f", text)
    }

    /// Wraps a term in a single [`Token`], for feeding a filter directly.
    fn term_token(term: &str) -> Token {
        Token::new(term.to_string(), 0, 0, term.len())
    }

    #[test]
    fn wordlist_skips_comments_and_splits_on_whitespace() {
        let words = parse_wordlist("# a comment\nfoo bar\nbaz\n\n# another\n");
        assert_eq!(words, ["foo", "bar", "baz"]);
        assert!(parse_wordlist("").is_empty());
    }

    #[test]
    fn default_stopwords_are_loaded() {
        assert!(arabic_stopwords().len() > 50);
        assert!(persian_stopwords().len() > 100);
        assert!(sorani_stopwords().len() > 20);
        assert!(hindi_stopwords().len() > 100);
        assert!(bengali_stopwords().len() > 50);
    }

    #[test]
    fn arabic_analyzer_normalizes_and_stems() {
        let analyzer = ArabicAnalyzer::new();
        // "والحسن" loses its article, normalizes and stems to "حسن".
        assert_eq!(
            terms(&analyzer, "\u{648}\u{627}\u{644}\u{62d}\u{633}\u{646}"),
            ["\u{62d}\u{633}\u{646}"]
        );
        // Not a stop word and no affixes.
        assert_eq!(
            terms(&analyzer, "\u{643}\u{62a}\u{627}\u{628}"),
            ["\u{643}\u{62a}\u{627}\u{628}"]
        );
    }

    #[test]
    fn persian_analyzer_normalizes_and_stems() {
        let analyzer = PersianAnalyzer::new();
        // Persian yeh and the yeh plural suffix fold away.
        assert_eq!(
            terms(
                &analyzer,
                "\u{634}\u{627}\u{62f}\u{645}\u{627}\u{646}\u{64a}"
            ),
            ["\u{634}\u{627}\u{62f}\u{645}\u{627}\u{646}"]
        );
    }

    #[test]
    fn sorani_analyzer_normalizes_and_stems() {
        let analyzer = SoraniAnalyzer::new();
        // The indefinite singular enclitic is removed after normalization.
        assert_eq!(
            terms(&analyzer, "\u{67e}\u{6cc}\u{627}\u{648}\u{6ce}\u{6a9}"),
            ["\u{67e}\u{6cc}\u{627}\u{648}"]
        );
    }

    #[test]
    fn hindi_analyzer_normalizes_and_stems() {
        let analyzer = HindiAnalyzer::new();
        assert_eq!(
            terms(&analyzer, "\u{932}\u{921}\u{915}\u{93e}"),
            ["\u{932}\u{921}\u{915}"]
        );
    }

    #[test]
    fn bengali_analyzer_normalizes_and_stems() {
        let analyzer = BengaliAnalyzer::new();
        assert_eq!(
            terms(&analyzer, "\u{995}\u{9b0}\u{9bf}"),
            ["\u{995}\u{9b0}"]
        );
    }

    #[test]
    fn stem_exclusions_are_protected() {
        // Excluding "মেয়েরা" keeps it from stemming (a bare analyzer would
        // reduce it to "মে"); an unlisted word still stems. Normalization runs
        // after the marker, so on its own it would not change this term.
        let excluded = "\u{9ae}\u{9c7}\u{9df}\u{9c7}\u{9b0}\u{9be}";
        let analyzer = BengaliAnalyzer::with_stopwords_and_exclusions(
            std::iter::empty::<String>(),
            [excluded],
        );
        assert_eq!(terms(&analyzer, excluded), [excluded]);
        assert_eq!(
            terms(&analyzer, "\u{995}\u{9b0}\u{9bf}"),
            ["\u{995}\u{9b0}"]
        );
    }

    #[test]
    fn galician_analyzer_stops_and_stems() {
        assert!(galician_stopwords().iter().any(|word| word == "a"));

        let analyzer = GalicianAnalyzer::new();
        assert_eq!(terms(&analyzer, "abafante abandona"), ["abaf", "abandon"]);
        // `a` is a default stop word.
        assert_eq!(terms(&analyzer, "a abafante"), ["abaf"]);
        // Accented endings are folded like the bare stemmer.
        assert_eq!(terms(&analyzer, "admitirá"), ["admit"]);

        // An excluded term is marked before the stop filter and the stemmer, so
        // it survives as written.
        let analyzer = GalicianAnalyzer::with_stopwords_and_exclusions(
            std::iter::empty::<String>(),
            ["abafante"],
        );
        assert_eq!(
            terms(&analyzer, "abafante abandona"),
            ["abafante", "abandon"]
        );
    }

    #[test]
    fn portuguese_analyzer_uses_the_light_stemmer_and_snowball_stopwords() {
        let stopwords = portuguese_stopwords();
        // The Snowball file's inline `|` comments are not read as words.
        assert!(stopwords.iter().any(|word| word == "as"));
        assert!(!stopwords.iter().any(|word| word.starts_with('|')));

        let analyzer = PortugueseAnalyzer::new();
        assert_eq!(
            terms(&analyzer, "abandonadas abalos"),
            ["abandonad", "abal"]
        );
        // `as` is a Snowball stop word.
        assert_eq!(terms(&analyzer, "as abalos"), ["abal"]);
    }

    #[test]
    fn czech_analyzer_stops_and_stems() {
        assert!(czech_stopwords().iter().any(|word| word == "a"));

        let analyzer = CzechAnalyzer::new();
        assert_eq!(terms(&analyzer, "Pánové hrady"), ["pán", "hrad"]);
        // `a` is a default stop word.
        assert_eq!(terms(&analyzer, "a hrady"), ["hrad"]);

        // An excluded term is marked before the stemmer, so it survives whole.
        let analyzer =
            CzechAnalyzer::with_stopwords_and_exclusions(std::iter::empty::<String>(), ["pánové"]);
        assert_eq!(terms(&analyzer, "pánové hrady"), ["pánové", "hrad"]);
    }

    #[test]
    fn latvian_analyzer_stops_and_stems() {
        assert!(latvian_stopwords().iter().any(|word| word == "un"));

        let analyzer = LatvianAnalyzer::new();
        assert_eq!(terms(&analyzer, "tēvi lapa"), ["tēv", "lap"]);
        // `un` is a default stop word.
        assert_eq!(terms(&analyzer, "un lapa"), ["lap"]);

        // An excluded term is marked before the stemmer, so it survives whole.
        let analyzer =
            LatvianAnalyzer::with_stopwords_and_exclusions(std::iter::empty::<String>(), ["tēvi"]);
        assert_eq!(terms(&analyzer, "tēvi lapa"), ["tēvi", "lap"]);
    }

    #[test]
    fn indonesian_analyzer_stops_and_stems() {
        assert!(indonesian_stopwords().iter().any(|word| word == "dan"));

        let analyzer = IndonesianAnalyzer::new();
        assert_eq!(terms(&analyzer, "berlari buku"), ["lari", "buku"]);
        // `dan` is a default stop word.
        assert_eq!(terms(&analyzer, "dan buku"), ["buku"]);

        // An excluded term is marked before the stemmer, so it survives whole.
        let analyzer = IndonesianAnalyzer::with_stopwords_and_exclusions(
            std::iter::empty::<String>(),
            ["berlari"],
        );
        assert_eq!(terms(&analyzer, "berlari buku"), ["berlari", "buku"]);
    }

    #[test]
    fn bulgarian_analyzer_stops_and_stems() {
        assert!(bulgarian_stopwords().iter().any(|word| word == "и"));

        let analyzer = BulgarianAnalyzer::new();
        assert_eq!(terms(&analyzer, "градовете морето"), ["град", "мор"]);
        // `и` is a default stop word.
        assert_eq!(terms(&analyzer, "и градовете"), ["град"]);

        // An excluded term is marked before the stemmer, so it survives whole.
        let analyzer = BulgarianAnalyzer::with_stopwords_and_exclusions(
            std::iter::empty::<String>(),
            ["градовете"],
        );
        assert_eq!(terms(&analyzer, "градовете морето"), ["градовете", "мор"]);
    }

    #[test]
    fn albanian_analyzer_normalizes_stops_and_stems() {
        assert!(albanian_stopwords().iter().any(|word| word == "dhe"));

        let analyzer = AlbanianAnalyzer::new();
        // The normalizer folds before the stop list, so the folded spelling is a
        // stop word.
        assert_eq!(terms(&analyzer, "eshte shkolle"), ["shkoll"]);
        // A raw, unfolded spelling still matches after folding.
        assert_eq!(terms(&analyzer, "\u{eb}sht\u{eb} shkolle"), ["shkoll"]);
        // Words are folded and then stemmed.
        assert_eq!(terms(&analyzer, "sht\u{eb}pin\u{eb}"), ["shtep"]);

        // An excluded term is marked after the stop list, so a non-stop word
        // survives whole.
        let analyzer = AlbanianAnalyzer::with_stopwords_and_exclusions(
            std::iter::empty::<String>(),
            ["shkolle"],
        );
        assert_eq!(terms(&analyzer, "shkolle"), ["shkolle"]);
    }

    /// Reads one of the stride-sampled reference corpora.
    fn corpus(language: &str) -> String {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/snowball/");
        std::fs::read_to_string(format!("{path}{language}/voc.txt")).expect("reference corpus")
    }

    /// The line's single lowercased token, if the tokenizer neither splits the
    /// word nor strips anything from it.
    ///
    /// The reference corpora are raw word lists, one word per line, and the
    /// `output.txt` beside them is the stem of that *whole line*. That is only
    /// the analyzer's own input when the tokenizer leaves the line intact, so
    /// every comparison below is limited to those lines.
    fn intact_token(word: &str) -> Option<String> {
        let tokens = LowerCaseFilter::new().filter(StandardAnalyzer::new().tokenize(word));
        match tokens
            .into_iter()
            .map(|token| token.term)
            .collect::<Vec<_>>()
        {
            single if single.len() == 1 && single[0] == word => Some(single[0].clone()),
            _ => None,
        }
    }

    /// Checks a plain `snowball_prelude` analyzer against the reference corpus:
    /// for every word the tokenizer leaves intact, the analyzer must produce
    /// exactly the stem Lucene's own Java produced for it (`output.txt`).
    fn check_plain_snowball(language: &str, analyzer: &dyn Analyzer) {
        let voc = corpus(language);
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/snowball/");
        let out = std::fs::read_to_string(format!("{path}{language}/output.txt")).unwrap();
        let mut checked = 0usize;
        for (word, expected) in voc.lines().zip(out.lines()) {
            if intact_token(word).is_none() {
                continue;
            }
            let analyzed = analyzer.terms("f", word);
            // A stop word analyzes to nothing and is skipped.
            if analyzed.is_empty() {
                continue;
            }
            assert_eq!(analyzed, [expected], "{language}: {word}");
            checked += 1;
        }
        assert!(checked > 100, "{language}: only {checked} words checked");
    }

    /// Checks an analyzer whose chain transforms the word before (or after)
    /// stemming, using `expected` — the composition of that analyzer's own
    /// filters, fed the intact word — as the oracle for the final term.
    fn check_transformed(
        language: &str,
        analyzer: &dyn Analyzer,
        expected: impl Fn(&str) -> String,
    ) {
        let voc = corpus(language);
        let mut checked = 0usize;
        for word in voc.lines() {
            if intact_token(word).is_none() {
                continue;
            }
            let analyzed = analyzer.terms("f", word);
            if analyzed.is_empty() {
                continue;
            }
            assert_eq!(analyzed, [expected(word)], "{language}: {word}");
            checked += 1;
        }
        assert!(checked > 100, "{language}: only {checked} words checked");
    }

    #[test]
    fn armenian_analyzer_matches_lucene() {
        check_plain_snowball("armenian", &ArmenianAnalyzer::new());
    }

    #[test]
    fn basque_analyzer_matches_lucene() {
        check_plain_snowball("basque", &BasqueAnalyzer::new());
    }

    #[test]
    fn danish_analyzer_matches_lucene() {
        check_plain_snowball("danish", &DanishAnalyzer::new());
    }

    #[test]
    fn dutch_analyzer_matches_lucene() {
        check_plain_snowball("dutch", &DutchAnalyzer::new());
    }

    #[test]
    fn estonian_analyzer_matches_lucene() {
        check_plain_snowball("estonian", &EstonianAnalyzer::new());
    }

    #[test]
    fn finnish_analyzer_matches_lucene() {
        check_plain_snowball("finnish", &FinnishAnalyzer::new());
    }

    #[test]
    fn hungarian_analyzer_matches_lucene() {
        check_plain_snowball("hungarian", &HungarianAnalyzer::new());
    }

    #[test]
    fn lithuanian_analyzer_matches_lucene() {
        check_plain_snowball("lithuanian", &LithuanianAnalyzer::new());
    }

    #[test]
    fn norwegian_analyzer_matches_lucene() {
        check_plain_snowball("norwegian", &NorwegianAnalyzer::new());
    }

    #[test]
    fn russian_analyzer_matches_lucene() {
        check_plain_snowball("russian", &RussianAnalyzer::new());
    }

    #[test]
    fn swedish_analyzer_matches_lucene() {
        check_plain_snowball("swedish", &SwedishAnalyzer::new());
    }

    #[test]
    fn catalan_analyzer_matches_lucene() {
        check_transformed("catalan", &CatalanAnalyzer::new(), |word| {
            let elided = ElisionFilter::new(CATALAN_ARTICLES).filter(vec![term_token(word)]);
            snowball_gen::catalan::CatalanStemmer::stem_str(&elided[0].term)
        });
        // The elision filter strips a leading article before the apostrophe.
        assert_eq!(terms(&CatalanAnalyzer::new(), "l'home"), ["hom"]);
        assert_eq!(terms(&CatalanAnalyzer::new(), "d'ara"), ["ar"]);
    }

    #[test]
    fn irish_analyzer_matches_lucene() {
        check_transformed("irish", &IrishAnalyzer::new(), |word| {
            snowball_gen::irish::IrishStemmer::stem_str(word)
        });
        // The hyphenation stop list drops a standalone h/n/t, so the `t` of a
        // `t-` prefix disappears and only the stem survives.
        assert_eq!(terms(&IrishAnalyzer::new(), "T-athair"), ["athair"]);
        assert_eq!(terms(&IrishAnalyzer::new(), "a n-aois"), ["aois"]);
        // A lenited consonant is stemmed, not folded by the lowercasing.
        assert_eq!(terms(&IrishAnalyzer::new(), "bhean"), ["bean"]);
    }

    #[test]
    fn french_analyzer_matches_lucene() {
        check_transformed("french", &FrenchAnalyzer::new(), |word| {
            let elided = ElisionFilter::new(FRENCH_ARTICLES).filter(vec![term_token(word)]);
            FrenchLightStemmer::stem_str(&elided[0].term)
        });
        assert_eq!(terms(&FrenchAnalyzer::new(), "l'avion"), ["avion"]);
        assert_eq!(terms(&FrenchAnalyzer::new(), "d'autres"), ["autr"]);
        assert_eq!(terms(&FrenchAnalyzer::new(), "chevaux"), ["cheval"]);
    }

    #[test]
    fn italian_analyzer_matches_lucene() {
        check_transformed("italian", &ItalianAnalyzer::new(), |word| {
            let elided = ElisionFilter::new(ITALIAN_ARTICLES).filter(vec![term_token(word)]);
            ItalianLightStemmer::stem_str(&elided[0].term)
        });
        assert_eq!(terms(&ItalianAnalyzer::new(), "l'arte"), ["arte"]);
        assert_eq!(terms(&ItalianAnalyzer::new(), "dall'italia"), ["ital"]);
    }

    #[test]
    fn spanish_analyzer_matches_lucene() {
        check_transformed("spanish", &SpanishAnalyzer::new(), |word| {
            SpanishLightStemmer::stem_str(word)
        });
        // `los` is a stop word and goes; the plural is stemmed.
        assert_eq!(terms(&SpanishAnalyzer::new(), "los perros"), ["perr"]);
    }

    #[test]
    fn german_analyzer_matches_lucene() {
        // The chain normalizes German spelling before the light stemmer, so the
        // expected term is that composition rather than the stemmer alone.
        check_transformed("german", &GermanAnalyzer::new(), |word| {
            let normalized = GermanNormalizationFilter::new().filter(vec![term_token(word)]);
            GermanLightStemmer::stem_str(&normalized[0].term)
        });
        assert_eq!(terms(&GermanAnalyzer::new(), "Stra\u{df}e"), ["strass"]);
        assert_eq!(terms(&GermanAnalyzer::new(), "M\u{fc}tter"), ["mutt"]);
        assert_eq!(terms(&GermanAnalyzer::new(), "H\u{e4}user"), ["haus"]);
    }

    #[test]
    fn romanian_analyzer_matches_lucene() {
        // The Romanian normalizer folds the cedilla forms before stemming.
        check_transformed("romanian", &RomanianAnalyzer::new(), |word| {
            let normalized = RomanianNormalizationFilter::new().filter(vec![term_token(word)]);
            snowball_gen::romanian::RomanianStemmer::stem_str(&normalized[0].term)
        });
        assert_eq!(
            terms(&RomanianAnalyzer::new(), "\u{15f}coal\u{103}"),
            ["\u{219}coal"]
        );
        assert_eq!(terms(&RomanianAnalyzer::new(), "copiii"), ["copii"]);
    }

    #[test]
    fn serbian_analyzer_matches_lucene() {
        // Serbian stems first and normalizes the *stem* afterwards.
        check_transformed("serbian", &SerbianAnalyzer::new(), |word| {
            let stem = snowball_gen::serbian_snowball::SerbianStemmer::stem_str(word);
            let normalized = SerbianNormalizationFilter::new().filter(vec![term_token(&stem)]);
            normalized[0].term.clone()
        });
    }

    #[test]
    fn turkish_analyzer_matches_lucene() {
        check_transformed("turkish", &TurkishAnalyzer::new(), |word| {
            let cut = ApostropheFilter::new().filter(vec![term_token(word)]);
            let lowered = TurkishLowerCaseFilter::new().filter(cut);
            snowball_gen::turkish::TurkishStemmer::stem_str(&lowered[0].term)
        });
        // The Turkish lowercasing turns a dotless `I` into `\u{131}` before the
        // stemmer sees the word.
        assert_eq!(terms(&TurkishAnalyzer::new(), "ISPARTA"), ["ispar"]);
        // The apostrophe filter cuts a proper-noun suffix off at the apostrophe.
        assert_eq!(terms(&TurkishAnalyzer::new(), "Ankara'da"), ["ankar"]);
        assert_eq!(terms(&TurkishAnalyzer::new(), "kitaplar"), ["kitap"]);
    }

    #[test]
    fn nepali_analyzer_matches_lucene() {
        check_transformed("nepali", &NepaliAnalyzer::new(), |word| {
            let folded = DecimalDigitFilter::new().filter(vec![term_token(word)]);
            let normalized = IndicNormalizationFilter::new().filter(folded);
            snowball_gen::nepali::NepaliStemmer::stem_str(&normalized[0].term)
        });
        assert_eq!(
            terms(&NepaliAnalyzer::new(), "\u{92a}\u{93e}\u{928}\u{940}"),
            ["\u{92a}\u{93e}\u{928}\u{940}"]
        );
    }

    #[test]
    fn tamil_analyzer_matches_lucene() {
        check_transformed("tamil", &TamilAnalyzer::new(), |word| {
            let folded = DecimalDigitFilter::new().filter(vec![term_token(word)]);
            let normalized = IndicNormalizationFilter::new().filter(folded);
            snowball_gen::tamil::TamilStemmer::stem_str(&normalized[0].term)
        });
        assert_eq!(
            terms(&TamilAnalyzer::new(), "\u{bae}\u{bb0}\u{bae}\u{bcd}"),
            ["\u{bae}\u{bb0}\u{bae}"]
        );
    }

    #[test]
    fn new_analyzers_drop_their_default_stop_words() {
        assert!(terms(&ArmenianAnalyzer::new(), "որ").is_empty());
        assert!(terms(&BasqueAnalyzer::new(), "eta").is_empty());
        assert!(terms(&DanishAnalyzer::new(), "og").is_empty());
    }
}
