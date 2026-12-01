//! Verification of the Snowball-generated stemmers in
//! [`ruscene::analysis::snowball_gen`], against the reference vocabularies
//! published in the `snowballstem/snowball-data` repository — the inputs and
//! expected stems the Snowball project itself uses to test each algorithm.
//!
//! Each language lives in `tests/data/snowball/<language>/` as `voc.txt` (one
//! input per line) and `output.txt` (the expected stem per line).

use ruscene::analysis::snowball_gen::hungarian::HungarianStemmer;

fn check(language: &str, stem: fn(&str) -> String) {
    let dir = format!(
        "{}/tests/data/snowball/{language}",
        env!("CARGO_MANIFEST_DIR")
    );
    let voc =
        std::fs::read_to_string(format!("{dir}/voc.txt")).unwrap_or_else(|e| panic!("voc: {e}"));
    let out =
        std::fs::read_to_string(format!("{dir}/output.txt")).unwrap_or_else(|e| panic!("out: {e}"));
    let words: Vec<&str> = voc.lines().collect();
    let expected: Vec<&str> = out.lines().collect();
    assert_eq!(
        words.len(),
        expected.len(),
        "{language}: voc and output line counts differ"
    );
    assert!(!words.is_empty(), "{language}: empty vocabulary");
    for (word, expected) in words.iter().zip(&expected) {
        assert_eq!(&stem(word), expected, "{language}: stemming {word:?}");
    }
}

#[test]
fn hungarian_matches_the_reference_vocabulary() {
    check("hungarian", HungarianStemmer::stem_str);
}
