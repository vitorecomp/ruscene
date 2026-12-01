//! Verification of the light/minimal stemmers added on top of
//! `light_stemmers`: French (light and minimal), Italian, Finnish, Hungarian
//! and the Portuguese minimal stemmer.
//!
//! The pairs are the reference vocabularies Lucene ships for each filter
//! (`frlight.txt`, `frminimal.txt`, `itlight.txt`, `filight.txt`,
//! `hulight.txt`, `ptminimal.txt`), each a `word<TAB>stem` line.

use ruscene::analysis::{
    FinnishLightStemmer, FrenchLightStemmer, FrenchMinimalStemmer, HungarianLightStemmer,
    ItalianLightStemmer, PortugueseMinimalStemmer,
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

fn check(file: &str, stem: fn(&str) -> String) {
    let all = pairs(file);
    assert!(!all.is_empty());
    for (input, expected) in &all {
        assert_eq!(&stem(input), expected, "stemming {input:?}");
    }
}

#[test]
fn french_light_matches_the_reference_vocabulary() {
    check("fr_light.txt", FrenchLightStemmer::stem_str);
}

#[test]
fn french_minimal_matches_the_reference_vocabulary() {
    check("fr_minimal.txt", FrenchMinimalStemmer::stem_str);
}

#[test]
fn italian_light_matches_the_reference_vocabulary() {
    check("it_light.txt", ItalianLightStemmer::stem_str);
}

#[test]
fn finnish_light_matches_the_reference_vocabulary() {
    check("fi_light.txt", FinnishLightStemmer::stem_str);
}

#[test]
fn hungarian_light_matches_the_reference_vocabulary() {
    check("hu_light.txt", HungarianLightStemmer::stem_str);
}

#[test]
fn portuguese_minimal_matches_the_reference_vocabulary() {
    check("pt_minimal.txt", PortugueseMinimalStemmer::stem_str);
}
