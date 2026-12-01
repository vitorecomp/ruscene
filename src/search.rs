//! Search: evaluating queries against an index.
//!
//! Mirrors Lucene's `org.apache.lucene.search` package. [`IndexSearcher`] runs a
//! [`Query`] and returns a ranked [`TopDocs`], scored with [`BM25Similarity`].

pub mod collector;
pub mod doc_id_set;
pub mod explanation;
pub mod facet;
pub mod function_score;
pub mod grouping;
pub mod highlighter;
pub mod index_searcher;
pub mod intervals;
pub mod join;
pub mod more_like_this;
pub mod payloads;
pub mod query;
pub mod query_parser;
pub mod range_facet;
pub mod rescorer;
pub mod similarity;
pub mod sort;
pub mod spans;
pub mod spell;
pub mod top_docs;

pub use collector::{
    CachingCollector, Collector, MaxScoreCollector, TimeLimitingCollector, TopScoreCollector,
    TotalHitCountCollector,
};
pub use doc_id_set::{BitDocIdSet, BitSetIterator, DocIdSet, DocIdSetIterator, NO_MORE_DOCS};
pub use explanation::Explanation;
pub use facet::FacetCounts;
pub use function_score::{FunctionScoreQuery, ScoreMode};
pub use grouping::{GroupedTopDocs, GroupingSearch, TopGroups};
pub use highlighter::{
    DEFAULT_MAX_CHARS_TO_ANALYZE, DefaultEncoder, Encoder, Formatter, Fragmenter, Highlighter,
    NullFragmenter, SimpleFragmenter, SimpleHTMLEncoder, SimpleHTMLFormatter, TextFragment,
    html_encode,
};
pub use index_searcher::IndexSearcher;
pub use intervals::{Interval, IntervalQuery, Intervals, IntervalsSource};
pub use join::{ScoreMode as JoinScoreMode, ToChildBlockJoinQuery, ToParentBlockJoinQuery};
pub use more_like_this::MoreLikeThis;
pub use payloads::{
    AveragePayloadFunction, EqualityPayloadMatcher, InequalityPayloadMatcher, MatchOperation,
    MaxPayloadFunction, MinPayloadFunction, PayloadDecoder, PayloadFunction, PayloadMatcher,
    PayloadMatcherFactory, PayloadScoreQuery, PayloadType, SpanPayloadCheckQuery,
    SumPayloadFunction,
};
pub use query::{
    AutomatonQuery, BlendedRewrite, BlendedTerm, BlendedTermQuery, BlendedTermQueryBuilder,
    BooleanQuery, BoostQuery, BoostingQuery, ByteVectorSimilarityQuery, CombinedFieldQuery,
    CombinedFieldQueryBuilder, ConstantScoreQuery, DEFAULT_EF_SEARCH, DisjunctionMaxQuery,
    DoublePointRangeQuery, FieldExistsQuery, Float16VectorSimilarityQuery, FloatPointRangeQuery,
    FloatVectorSimilarityQuery, FuzzyQuery, KnnByteVectorQuery, KnnFloat16VectorQuery,
    KnnFloatVectorQuery, MatchAllDocsQuery, MatchNoDocsQuery, MultiPhraseQuery, MultiTermQuery,
    NumericRangeQuery, Occur, PhraseQuery, PointInSetQuery, PointRangeQuery, PrefixQuery, Query,
    RegexpQuery, SynonymQuery, TermInSetQuery, TermQuery, TermRangeQuery, WildcardQuery,
};
pub use query_parser::QueryParser;
pub use range_facet::{LongRange, RangeFacetCounts};
pub use rescorer::{QueryRescorer, Rescorer};
pub use similarity::{
    AfterEffect, AfterEffectB, AfterEffectL, AxiomaticConfig, AxiomaticF1EXP, AxiomaticF1LOG,
    AxiomaticF2EXP, AxiomaticF2LOG, AxiomaticF3EXP, AxiomaticF3LOG, AxiomaticModel, BM25Similarity,
    BasicModel, BasicModelG, BasicModelIF, BasicModelIn, BasicModelIne, BooleanSimilarity,
    ClassicSimilarity, DEFAULT_MU, DFISimilarity, DFRSimilarity, Distribution, DistributionLL,
    DistributionSPL, IBSimilarity, Independence, IndependenceChiSquared, IndependenceSaturated,
    IndependenceStandardized, IndriDirichletSimilarity, LMDirichletSimilarity,
    LMJelinekMercerSimilarity, Lambda, LambdaDF, LambdaTTF, MultiSimilarity,
    NON_UTF_8_DEFAULT_TERM_LENGTH, NoNormalization, Normalization, NormalizationH1,
    NormalizationH2, NormalizationH3, NormalizationZ, PerFieldSimilarity, RawTFSimilarity,
    Similarity, StableTflSimilarity, TermStats, log2,
};
pub use sort::{DistanceOrigin, Sort, SortField};
pub use spans::{
    FieldMaskingSpanQuery, Span, SpanContainingQuery, SpanFirstQuery, SpanMultiTermQueryWrapper,
    SpanNearQuery, SpanNotQuery, SpanOrQuery, SpanPositionRangeQuery, SpanQuery, SpanTermQuery,
    SpanWithinQuery,
};
pub use spell::{
    BreakSuggestionSortMethod, CombineSuggestion, Dictionary, DirectSpellChecker, F_WORD,
    HighFrequencyDictionary, JaroWinklerDistance, LevenshteinDistance, LuceneDictionary,
    LuceneLevenshteinDistance, NGramDistance, PlainTextDictionary, SEPARATOR_TERM, SpellChecker,
    StringDistance, SuggestMode, SuggestWord, SuggestWordComparator, SuggestWordQueue,
    WordBreakSpellChecker, compare_by_frequency, compare_by_score, is_separator,
};
pub use top_docs::{ScoreDoc, TopDocs};
