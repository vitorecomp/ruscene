//! Full-vocabulary verification of the Bulgarian analyzer.
//!
//! The pairs come from Lucene's `TestBulgarianStemmer`: one `word<TAB>stem`
//! line per `assertAnalyzesTo(a, "word", {"stem"})` assertion, run through the
//! same `BulgarianAnalyzer` chain.

use ruscene::analysis::{Analyzer, BulgarianAnalyzer};

#[test]
fn bulgarian_analyzer_matches_lucenes_vocabulary() {
    let path = format!("{}/tests/data/bulgarian.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));
    let analyzer = BulgarianAnalyzer::new();

    let mut total = 0;
    let mut failures = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        let (word, expected) = line.split_once('\t').expect("a `word<TAB>stem` pair");
        total += 1;
        let terms = analyzer.terms("f", word);
        if terms.as_slice() != [expected] {
            failures.push(format!("{word}: got {terms:?}, expected [{expected:?}]"));
        }
    }

    assert_eq!(total, 101);
    assert!(
        failures.is_empty(),
        "{} of {total} Bulgarian stems diverged:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
