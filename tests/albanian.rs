//! Full-vocabulary verification of the Albanian light stemmer.
//!
//! The pairs come from Lucene's `TestAlbanianLightStemFilter`: it runs
//! `sqlighttestdata.zip`'s `sqlight.txt` — every inflected form of the Albanian
//! lemmas with a Wiktionary declension or conjugation table, plus the vocabulary
//! of Albanian Wikipedia articles and a Qur'an translation — through the bare
//! `AlbanianLightStemmer`. The inputs are already lowercased and folded, the way
//! `AlbanianNormalizer` leaves them.

use ruscene::analysis::AlbanianLightStemmer;

#[test]
fn albanian_light_stemmer_matches_lucenes_vocabulary() {
    let path = format!(
        "{}/tests/data/albanian_light.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));

    let mut total = 0;
    let mut failures = Vec::new();
    for line in text.lines() {
        let (word, expected) = line.split_once('\t').expect("a `word<TAB>stem` pair");
        total += 1;
        let got = AlbanianLightStemmer::stem_str(word);
        if got != expected {
            failures.push(format!("{word}: got {got:?}, expected {expected:?}"));
        }
    }

    assert_eq!(total, 45687);
    assert!(
        failures.is_empty(),
        "{} of {total} Albanian stems diverged:\n{}",
        failures.len(),
        failures
            .iter()
            .take(50)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
