//! Verification of the KStem port in [`ruscene::analysis::en_kstem`] against
//! Lucene's own `org.apache.lucene.analysis.en.KStemmer`.
//!
//! `tests/data/kstem/voc.txt` holds the inputs (stride-sampled to at most
//! 10 000 words) and `output.txt` the expected stems for exactly those inputs.
//! The expected stems were produced by running **Lucene's Java** `KStemmer` on
//! a JVM over the same words — the port agrees with it over the *full*
//! 62 654-word corpus (the dictionary head words plus the system word list);
//! see `tools/kstem/java_oracle.sh`, which reproduces the Java side and diffs
//! it against `examples/kstem_stem.rs`.

use ruscene::analysis::KStemmer;

#[test]
fn kstem_matches_lucene() {
    let dir = format!("{}/tests/data/kstem", env!("CARGO_MANIFEST_DIR"));
    let voc = std::fs::read_to_string(format!("{dir}/voc.txt")).expect("voc");
    let out = std::fs::read_to_string(format!("{dir}/output.txt")).expect("output");
    let words: Vec<&str> = voc.lines().collect();
    let expected: Vec<&str> = out.lines().collect();
    assert_eq!(words.len(), expected.len(), "fixture length mismatch");

    let mut stemmer = KStemmer::new();
    let mut mismatches = Vec::new();
    for (word, want) in words.iter().zip(&expected) {
        let got = stemmer.stem(word);
        if &got != want {
            mismatches.push(format!("{word:?}: got {got:?}, want {want:?}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} of {} stems differ from Lucene:\n{}",
        mismatches.len(),
        words.len(),
        mismatches
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
    );
}
