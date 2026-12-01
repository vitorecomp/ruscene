//! Text analysis: turning field text into indexed terms.
//!
//! Mirrors Lucene's `org.apache.lucene.analysis` package.

pub mod analyzer;
pub mod char_filter;
pub mod pattern;
pub mod porter_stemmer;
pub mod snowball;
pub mod standard_analyzer;
pub mod token_filter;
pub mod tokenizer;

pub use analyzer::{
    Analyzer, EnglishAnalyzer, FilteringAnalyzer, KeywordAnalyzer, PerFieldAnalyzerWrapper,
    SimpleAnalyzer, StopAnalyzer, TokenizerAnalyzer, WhitespaceAnalyzer,
};
pub use char_filter::{
    CharFilter, CharFilteringAnalyzer, HTMLStripCharFilter, MappingCharFilter,
    PatternReplaceCharFilter,
};
pub use pattern::{SimplePatternSplitTokenizer, SimplePatternTokenizer};
pub use porter_stemmer::stem;
pub use standard_analyzer::StandardAnalyzer;
pub use token_filter::{
    ASCIIFoldingFilter, ApostropheFilter, CJKWidthFilter, CapitalizationFilter, ClassicFilter,
    CommonGramsFilter, DecimalDigitFilter, DelimitedPayloadTokenFilter, EdgeNGramTokenFilter,
    ElisionFilter, EnglishPossessiveFilter, FingerprintFilter, GermanNormalizationFilter,
    GreekLowerCaseFilter, HyphenatedWordsFilter, IrishLowerCaseFilter, KeepWordFilter,
    KeywordRepeatFilter, LengthFilter, LimitTokenCountFilter, LimitTokenPositionFilter,
    LowerCaseFilter, NGramTokenFilter, PatternKeywordMarkerFilter, PatternReplaceFilter,
    PayloadEncoder, PorterStemFilter, ReverseStringFilter, ScandinavianFoldingFilter,
    ScandinavianNormalizationFilter, SetKeywordMarkerFilter, ShingleFilter, SnowballFilter,
    StemmerOverrideFilter, StemmerOverrideFilterBuilder, StemmerOverrideMap, StopFilter,
    SynonymFilter, TokenFilter, TrimFilter, TruncateTokenFilter, TypeTokenFilter,
    UniqueTokenFilter, UpperCaseFilter,
};
pub use tokenizer::{
    CharGroupTokenizer, EdgeNGramTokenizer, KeywordTokenizer, LetterTokenizer, LowerCaseTokenizer,
    NGramTokenizer, PathHierarchyTokenizer, Token, Tokenizer, WhitespaceTokenizer,
};
