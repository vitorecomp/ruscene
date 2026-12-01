//! Diffs `ShingleFilter` against Lucene's own implementation.
//!
//! `cargo run --example shingle_oracle -- --generate` prints a deterministic
//! script of filter cases; `cargo run --example shingle_oracle -- <file>`
//! replays a script and prints, for each case, the same result lines Lucene's
//! `Oracle` prints, so the two can be diffed.
//!
//! A case is a tab-separated header:
//!
//! ```text
//! analyzer \t stops \t min \t max \t outputUnigrams
//!   \t outputUnigramsIfNoShingles \t separator \t filler \t text
//! ```
//!
//! `tools/shingle/java_oracle.sh` runs this and Lucene's `Oracle` over the same
//! script and diffs the two.

use std::env;
use std::fs;
use std::io::{self, Write};

use ruscene::analysis::{Analyzer, ShingleFilter, SimpleAnalyzer, StopFilter, WhitespaceAnalyzer};

/// One shingle-filter case.
#[derive(Clone, Debug)]
struct Case {
    analyzer: String,
    stops: bool,
    min: usize,
    max: usize,
    output_unigrams: bool,
    output_unigrams_if_no_shingles: bool,
    separator: String,
    filler: String,
    text: String,
}

/// A header-only case builder.
fn case(analyzer: &str, min: usize, max: usize, text: &str) -> Case {
    Case {
        analyzer: analyzer.to_string(),
        stops: false,
        min,
        max,
        output_unigrams: true,
        output_unigrams_if_no_shingles: false,
        separator: " ".to_string(),
        filler: "_".to_string(),
        text: text.to_string(),
    }
}

fn analyzer(name: &str) -> Box<dyn Analyzer> {
    match name {
        "simple" => Box::new(SimpleAnalyzer::new()),
        "whitespace" => Box::new(WhitespaceAnalyzer::new()),
        other => panic!("unknown analyzer {other}"),
    }
}

/// Writes one case in script form.
fn write_case(out: &mut dyn Write, case: &Case) -> io::Result<()> {
    writeln!(
        out,
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        case.analyzer,
        case.stops,
        case.min,
        case.max,
        case.output_unigrams,
        case.output_unigrams_if_no_shingles,
        case.separator,
        case.filler,
        case.text
    )
}

/// Runs one case, returning the output lines Lucene's `Oracle` would print.
fn run_case(case: &Case) -> String {
    let (tokens, end) = analyzer(&case.analyzer).analyze_with_end("f", &case.text);
    let (tokens, end) = if case.stops {
        StopFilter::english().filter_with_end(tokens)
    } else {
        (tokens, end)
    };
    let filter = ShingleFilter::new(case.min, case.max)
        .with_separator(case.separator.clone())
        .with_filler(case.filler.clone())
        .with_output_unigrams(case.output_unigrams)
        .with_output_unigrams_if_no_shingles(case.output_unigrams_if_no_shingles);
    let (tokens, _end) = filter.filter_with_end(tokens, end, case.text.len());
    tokens
        .iter()
        .map(|token| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                token.term,
                token.position,
                token.start_offset,
                token.end_offset,
                token.position_length,
                token.token_type
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The generated cases.
fn all_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    // The basic shape: unigrams plus bigrams.
    cases.push(case("simple", 2, 2, "please divide this"));
    cases.push(case("whitespace", 2, 2, "Please divide this"));
    let mut no_unigrams = case("simple", 2, 2, "please divide this");
    no_unigrams.output_unigrams = false;
    cases.push(no_unigrams);

    // A leading, a trailing and an interior stop word.
    let mut stops = case("simple", 2, 4, "the cat sat");
    stops.stops = true;
    cases.push(stops);
    let mut trailing = case("simple", 2, 4, "cat sat the");
    trailing.stops = true;
    cases.push(trailing);
    let mut interior = case("simple", 2, 4, "cat in the hat sat");
    interior.stops = true;
    cases.push(interior);

    // Position gaps, both within and beyond the maximum shingle size.
    let mut capped = case("simple", 2, 4, "a in on at b");
    capped.stops = true;
    cases.push(capped);
    let mut capped2 = case("simple", 2, 2, "a in on at b");
    capped2.stops = true;
    cases.push(capped2);
    let mut all_stops = case("simple", 2, 4, "the of a");
    all_stops.stops = true;
    cases.push(all_stops);
    let mut gap_no_unigrams = case("simple", 2, 3, "a in on b");
    gap_no_unigrams.stops = true;
    gap_no_unigrams.output_unigrams = false;
    cases.push(gap_no_unigrams);

    // Custom separators and fillers.
    let mut dash = case("simple", 2, 3, "a b c d");
    dash.separator = "-".to_string();
    cases.push(dash);
    let mut star = case("simple", 2, 3, "a in b");
    star.stops = true;
    star.filler = "*".to_string();
    cases.push(star);
    let mut empty = case("simple", 2, 3, "a in b");
    empty.stops = true;
    empty.filler = String::new();
    cases.push(empty);

    // Sizes above two, with and without unigrams.
    cases.push(case("simple", 3, 4, "a b c d e"));
    let mut min3_no_unigrams = case("simple", 3, 4, "a b c d e");
    min3_no_unigrams.output_unigrams = false;
    cases.push(min3_no_unigrams);
    cases.push(case("simple", 4, 4, "a b c d e f"));
    cases.push(case("simple", 2, 5, "a b c d"));

    // Too-short inputs, with `outputUnigramsIfNoShingles` on and off.
    let mut lone = case("simple", 2, 2, "one");
    lone.output_unigrams = false;
    cases.push(lone);
    let mut lone_if_none = case("simple", 2, 3, "a");
    lone_if_none.output_unigrams = false;
    lone_if_none.output_unigrams_if_no_shingles = true;
    cases.push(lone_if_none);
    let mut pair_if_none = case("simple", 2, 3, "a b");
    pair_if_none.output_unigrams = false;
    pair_if_none.output_unigrams_if_no_shingles = true;
    cases.push(pair_if_none);

    // The trailing offset comes from the analyzer's end state, so the analyzed
    // text's whole length shows up on the filling shingles.
    let mut trailing_ws = case("simple", 2, 4, "cat sat the  ");
    trailing_ws.stops = true;
    cases.push(trailing_ws);
    let mut trailing_punct = case("simple", 2, 4, "cat sat the!");
    trailing_punct.stops = true;
    cases.push(trailing_punct);
    let mut trailing_two = case("simple", 2, 4, "cat sat the, the");
    trailing_two.stops = true;
    cases.push(trailing_two);
    let mut wrapped = case("simple", 2, 4, "the cat sat the");
    wrapped.stops = true;
    cases.push(wrapped);
    let mut ws_stops = case("whitespace", 2, 3, "a the b");
    ws_stops.stops = true;
    cases.push(ws_stops);

    // One or two words dropped between two surviving ones.
    let mut middle_one = case("simple", 2, 3, "cat in dog");
    middle_one.stops = true;
    cases.push(middle_one);
    let mut middle_two = case("simple", 2, 4, "cat in on dog");
    middle_two.stops = true;
    cases.push(middle_two);
    let mut middle_min3 = case("simple", 3, 4, "cat in dog");
    middle_min3.stops = true;
    cases.push(middle_min3);
    let mut middle_no_unigrams = case("simple", 2, 3, "cat in dog");
    middle_no_unigrams.stops = true;
    middle_no_unigrams.output_unigrams = false;
    cases.push(middle_no_unigrams);

    // Degenerate inputs.
    cases.push(case("simple", 2, 2, ""));
    cases.push(case("simple", 5, 5, "a b c d e f g"));
    cases
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--generate") {
        let mut out = io::stdout();
        for case in all_cases() {
            write_case(&mut out, &case)?;
        }
        return Ok(());
    }
    let script = fs::read_to_string(&args[0])?;
    let mut out = io::stdout();
    let mut index = 0usize;
    for line in script.lines() {
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let case = Case {
            analyzer: fields[0].to_string(),
            stops: fields[1].parse()?,
            min: fields[2].parse()?,
            max: fields[3].parse()?,
            output_unigrams: fields[4].parse()?,
            output_unigrams_if_no_shingles: fields[5].parse()?,
            separator: fields[6].to_string(),
            filler: fields[7].to_string(),
            text: fields[8].to_string(),
        };
        writeln!(out, "case {index}")?;
        let rendered = run_case(&case);
        if !rendered.is_empty() {
            writeln!(out, "{rendered}")?;
        }
        index += 1;
    }
    Ok(())
}
