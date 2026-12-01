//! Full-vocabulary verification of the Latvian stemmer.
//!
//! The pairs come from Lucene's `TestLatvianStemmer`: one `word<TAB>stem` line
//! per `checkOneTerm(a, "word", "stem")` assertion, run through the bare
//! `LatvianStemmer`.

use ruscene::analysis::LatvianStemmer;

#[test]
fn latvian_stemmer_matches_lucenes_vocabulary() {
    let path = format!("{}/tests/data/latvian.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));

    let mut total = 0;
    let mut failures = Vec::new();
    for line in text.lines() {
        let (word, expected) = line.split_once('\t').expect("a `word<TAB>stem` pair");
        total += 1;
        let got = LatvianStemmer::stem_str(word);
        if got != expected {
            failures.push(format!("{word}: got {got:?}, expected {expected:?}"));
        }
    }

    assert_eq!(total, 173);
    assert!(
        failures.is_empty(),
        "{} of {total} Latvian stems diverged:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
