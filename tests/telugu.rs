//! Verification of the Telugu normalizer, stemmer and analyzer.
//!
//! The vocabulary pairs come from Lucene's `TestTeluguNormalizer`,
//! `TestTeluguStemmer` and `TestTeluguAnalyzer`; the filter-chain cases come
//! from `TestTeluguFilters`, which (like the other filter tests) runs the
//! filters over a whitespace tokenizer so the tokenizer does not interfere.

use ruscene::analysis::{
    Analyzer, IndicNormalizationFilter, SetKeywordMarkerFilter, TeluguAnalyzer,
    TeluguNormalizationFilter, TeluguNormalizer, TeluguStemFilter, TeluguStemmer, TokenFilter,
    Tokenizer, WhitespaceTokenizer, telugu_stopwords,
};

// `వస్తువులు`, `వస్తుమలు` and `వస్తుమ`: the `TestTeluguFilters` word normalised
// (Indic `వు` -> `ము`) and stemmed.
const WORD: &str = "\u{0c35}\u{0c38}\u{0c4d}\u{0c24}\u{0c41}\u{0c35}\u{0c41}\u{0c32}\u{0c41}";
const FOLDED: &str = "\u{0c35}\u{0c38}\u{0c4d}\u{0c24}\u{0c41}\u{0c2e}\u{0c32}\u{0c41}";
const STEMMED: &str = "\u{0c35}\u{0c38}\u{0c4d}\u{0c24}\u{0c41}\u{0c2e}";
// `పదాలూ` and `పదా`: the normalizer shortens the final long vowel sign, the
// stemmer then strips the `లు` plural ending.
const LONG: &str = "\u{0c2a}\u{0c26}\u{0c3e}\u{0c32}\u{0c42}";
const STEM: &str = "\u{0c2a}\u{0c26}\u{0c3e}";

fn pairs(file: &str) -> Vec<(String, String)> {
    let path = format!("{}/tests/data/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));
    text.lines()
        .map(|line| {
            let (input, expected) = line.split_once('\t').expect("a `word<TAB>stem` pair");
            (input.to_string(), expected.to_string())
        })
        .collect()
}

fn terms(tokens: &[ruscene::analysis::Token]) -> Vec<String> {
    tokens.iter().map(|token| token.term.clone()).collect()
}

#[test]
fn telugu_normalizer_matches_lucenes_vocabulary() {
    let normalizer = TeluguNormalizer::new();
    let pairs = pairs("telugu_normalizer.txt");
    assert_eq!(pairs.len(), 4);
    for (input, expected) in &pairs {
        assert_eq!(
            &normalizer.normalize_str(input),
            expected,
            "normalizing {input:?}"
        );
    }
}

#[test]
fn telugu_stemmer_matches_lucenes_vocabulary() {
    let pairs = pairs("telugu_stemmer.txt");
    assert_eq!(pairs.len(), 4);
    for (input, expected) in &pairs {
        assert_eq!(
            &TeluguStemmer::stem_str(input),
            expected,
            "stemming {input:?}"
        );
    }
}

#[test]
fn telugu_analyzer_matches_lucenes_vocabulary() {
    let analyzer = TeluguAnalyzer::new();
    let pairs = pairs("telugu_analyzer.txt");
    assert_eq!(pairs.len(), 2);
    for (input, expected) in &pairs {
        assert_eq!(analyzer.terms("f", input), [expected.as_str()]);
    }
}

/// The analyzer runs the Indic *and* Telugu normalizers, so `వు` folds to `ము`
/// before the stemmer strips the plural ending; a keyword-marked token skips the
/// stemmer and keeps the folded spelling. Lucene's `TestTeluguFilters` pins both
/// steps.
#[test]
fn telugu_filter_chain_folds_indic_then_stems() {
    let mut tokens = WhitespaceTokenizer::new().tokenize(WORD);
    tokens = IndicNormalizationFilter::new().filter(tokens);
    tokens = TeluguNormalizationFilter::new().filter(tokens);
    assert_eq!(terms(&tokens), [FOLDED]);

    let tokens = TeluguStemFilter::new().filter(tokens);
    assert_eq!(terms(&tokens), [STEMMED]);

    let tokens =
        SetKeywordMarkerFilter::new([WORD]).filter(WhitespaceTokenizer::new().tokenize(WORD));
    let tokens = IndicNormalizationFilter::new().filter(tokens);
    let tokens = TeluguNormalizationFilter::new().filter(tokens);
    let tokens = TeluguStemFilter::new().filter(tokens);
    assert_eq!(terms(&tokens), [FOLDED]);
}

#[test]
fn telugu_analyzer_marks_exclusions_before_normalizing() {
    let analyzer = TeluguAnalyzer::new();
    assert_eq!(analyzer.terms("f", LONG), [STEM]);

    // The marker fires before the normalizers, and both the Telugu normalizer
    // and the stemmer skip keyword tokens (the Indic normalizer does not, but
    // this word needs no Indic change), so the raw spelling survives.
    let analyzer =
        TeluguAnalyzer::with_stopwords_and_exclusions(std::iter::empty::<String>(), [LONG]);
    assert_eq!(analyzer.terms("f", LONG), [LONG]);
    assert_ne!(STEM, LONG);
}

#[test]
fn telugu_analyzer_folds_digits_and_has_default_stopwords() {
    let analyzer = TeluguAnalyzer::new();
    // Telugu digits fold to their Latin equivalents.
    assert_eq!(
        analyzer.terms("f", "\u{0c67}\u{0c68}\u{0c69}\u{0c6a}"),
        ["1234"]
    );
    assert!(!telugu_stopwords().is_empty());
}
