//! Verification of the Greek lowercase filter, stemmer and analyzer.
//!
//! The vocabulary pairs come from Lucene's `TestGreekStemmer` (343 pairs, run
//! through the analyzer), and the sentence cases from `TestGreekAnalyzer`.

use ruscene::analysis::{
    Analyzer, GreekAnalyzer, GreekLowerCaseFilter, GreekStemFilter, GreekStemmer, TokenFilter,
    Tokenizer, WhitespaceTokenizer, greek_stopwords,
};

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
fn greek_analyzer_matches_lucenes_vocabulary() {
    let analyzer = GreekAnalyzer::new();
    let pairs = pairs("greek.txt");
    assert_eq!(pairs.len(), 342);
    for (input, expected) in &pairs {
        assert_eq!(
            analyzer.terms("f", input),
            [expected.as_str()],
            "analyzing {input:?}"
        );
    }
}

#[test]
fn greek_stemmer_matches_the_analyzer_over_folded_input() {
    // Folded (lowercased, unaccented) input reaches the stemmer directly, so
    // the same vocabulary holds when the filter chain is run by hand.
    let analyzer = GreekAnalyzer::new();
    for (input, expected) in pairs("greek.txt").iter().take(40) {
        let mut tokens = WhitespaceTokenizer::new().tokenize(input);
        tokens = GreekLowerCaseFilter::new().filter(tokens);
        tokens = GreekStemFilter::new().filter(tokens);
        assert_eq!(terms(&tokens), [expected.as_str()], "stemming {input:?}");
        // The analyzer's own output agrees with the hand-run chain.
        assert_eq!(analyzer.terms("f", input), [expected.as_str()]);
    }
}

#[test]
fn greek_stemmer_leaves_short_words_alone() {
    // Lucene's `stem` returns early for words shorter than four characters.
    assert_eq!(GreekStemmer::stem_str("αβγ"), "αβγ");
    assert_eq!(GreekStemmer::stem_str(""), "");
}

#[test]
fn greek_analyzer_matches_lucenes_sentences() {
    let analyzer = GreekAnalyzer::new();
    assert_eq!(
        analyzer.terms(
            "f",
            "Μία εξαιρετικά καλή και πλούσια σειρά χαρακτήρων της Ελληνικής γλώσσας"
        ),
        [
            "μια",
            "εξαιρετ",
            "καλ",
            "πλουσ",
            "σειρ",
            "χαρακτηρ",
            "ελληνικ",
            "γλωσσ"
        ]
    );
    assert_eq!(
        analyzer.terms("f", "Προϊόντα (και)     [πολλαπλές] - ΑΝΑΓΚΕΣ"),
        ["προιοντ", "πολλαπλ", "αναγκ"]
    );
    assert_eq!(
        analyzer.terms("f", "ΠΡΟΫΠΟΘΕΣΕΙΣ  Άψογος, ο μεστός και οι άλλοι"),
        ["προυποθεσ", "αψογ", "μεστ", "αλλ"]
    );
    assert!(!greek_stopwords().is_empty());
}
