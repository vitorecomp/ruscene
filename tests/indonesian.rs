//! Full-vocabulary verification of the Indonesian stemmer.
//!
//! The pairs come from Lucene's `TestIndonesianStemmer`: a `word<TAB>stem` line
//! per `checkOneTerm(a, "word", "stem")` assertion for the full algorithm, and
//! `indonesian_inflectional.txt` for the inflectional-only variant.

use ruscene::analysis::IndonesianStemmer;

fn check(file: &str, stem_derivational: bool, expected_total: usize) {
    let path = format!("{}/tests/data/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));

    let mut total = 0;
    let mut failures = Vec::new();
    for line in text.lines() {
        let (word, expected) = line.split_once('\t').expect("a `word<TAB>stem` pair");
        total += 1;
        let got = IndonesianStemmer::stem_str(word, stem_derivational);
        if got != expected {
            failures.push(format!("{word}: got {got:?}, expected {expected:?}"));
        }
    }

    assert_eq!(total, expected_total);
    assert!(
        failures.is_empty(),
        "{} of {total} stems diverged (derivational={stem_derivational}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn indonesian_stemmer_matches_lucenes_vocabulary() {
    check("indonesian.txt", true, 63);
}

#[test]
fn indonesian_inflectional_stemmer_matches_lucenes_vocabulary() {
    check("indonesian_inflectional.txt", false, 4);
}
