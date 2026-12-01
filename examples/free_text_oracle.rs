//! Diffs `FreeTextSuggester` against Lucene's own implementation.
//!
//! `cargo run --example free_text_oracle -- --generate` prints a deterministic
//! script of suggester cases; `cargo run --example free_text_oracle -- <file>`
//! replays a script and prints, for each case, the same result lines Lucene's
//! `Oracle` prints, so the two can be diffed.
//!
//! A case is a tab-separated header:
//!
//! ```text
//! analyzer \t grams \t separatorHex \t num \t key \t sugg1|sugg2|...
//! ```
//!
//! `tools/free_text/java_oracle.sh` runs this and Lucene's `Oracle` over the same
//! script and diffs the two.

use std::env;
use std::fs;
use std::io::{self, Write};

use ruscene::analysis::{Analyzer, SimpleAnalyzer, StopAnalyzer, WhitespaceAnalyzer};
use ruscene::suggest::FreeTextSuggester;

/// The visible stand-in both sides print in place of the separator byte.
const SEP_PLACEHOLDER: char = '\u{241e}';

/// One free-text-suggester case.
#[derive(Clone, Debug)]
struct Case {
    analyzer: String,
    grams: usize,
    separator: u8,
    num: usize,
    key: String,
    suggestions: Vec<String>,
}

/// A header-only case builder.
fn case(analyzer: &str, grams: usize, num: usize, key: &str, suggestions: &[&str]) -> Case {
    Case {
        analyzer: analyzer.to_string(),
        grams,
        separator: 0x1e,
        num,
        key: key.to_string(),
        suggestions: suggestions.iter().map(|s| s.to_string()).collect(),
    }
}

fn analyzer(name: &str) -> Box<dyn Analyzer> {
    match name {
        "simple" => Box::new(SimpleAnalyzer::new()),
        "whitespace" => Box::new(WhitespaceAnalyzer::new()),
        "stop" => Box::new(StopAnalyzer::english()),
        other => panic!("unknown analyzer {other}"),
    }
}

/// Writes one case in script form.
fn write_case(out: &mut dyn Write, case: &Case) -> io::Result<()> {
    writeln!(
        out,
        "{}\t{}\t{:02x}\t{}\t{}\t{}",
        case.analyzer,
        case.grams,
        case.separator,
        case.num,
        case.key,
        case.suggestions.join("|")
    )
}

/// Runs one case, returning the output lines Lucene's `Oracle` would print.
fn run_case(case: &Case) -> String {
    let index = analyzer(&case.analyzer);
    let query = analyzer(&case.analyzer);
    let Ok(mut suggester) =
        FreeTextSuggester::with_separator(index, query, case.grams, case.separator)
    else {
        return "error".to_string();
    };
    if suggester.build(case.suggestions.iter()).is_err() {
        return "error".to_string();
    }
    let Ok(results) = suggester.lookup(&case.key, case.num) else {
        return "error".to_string();
    };
    results
        .iter()
        .map(|result| {
            format!(
                "{}\t{}",
                result.weight,
                result
                    .key
                    .replace(char::from(case.separator), &SEP_PLACEHOLDER.to_string())
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The generated cases.
fn all_cases() -> Vec<Case> {
    // The canonical shape: a bigram model over a handful of phrases.
    let mut cases = vec![case(
        "simple",
        2,
        5,
        "foo",
        &["foo bar", "foo baz", "foo qux", "baz foo", "qux bar"],
    )];
    cases.push(case(
        "simple",
        2,
        5,
        "baz",
        &["foo bar", "foo baz", "foo qux", "baz foo", "qux bar"],
    ));

    // A trigram model: the same corpus, one order higher.
    cases.push(case(
        "simple",
        3,
        5,
        "foo",
        &["foo bar baz", "foo bar qux", "foo qux bar", "bar foo baz"],
    ));
    cases.push(case(
        "simple",
        3,
        5,
        "foo bar",
        &["foo bar baz", "foo bar qux", "foo qux bar", "bar foo baz"],
    ));

    // A trailing space asks for the words that follow.
    cases.push(case(
        "simple",
        2,
        5,
        "foo ",
        &["foo bar", "foo baz", "foo qux", "baz foo", "qux bar"],
    ));

    // Case folding: the query is lowercased like the index.
    cases.push(case(
        "simple",
        2,
        5,
        "Foo",
        &["foo bar", "foo baz", "baz foo"],
    ));

    // A model built from one suggestion only.
    cases.push(case("simple", 2, 5, "a", &["a b c"]));

    // Continued text in the middle of a phrase.
    cases.push(case(
        "simple",
        2,
        3,
        "bar",
        &["foo bar baz", "foo bar qux", "qux bar foo"],
    ));

    // A stop-word analyzer leaves gaps, which become fillers. Note the queries
    // avoid a dropped word *inside* the text: Lucene dereferences a null
    // context output there and crashes, which the port documents separately.
    cases.push(case(
        "stop",
        2,
        5,
        "cat",
        &["cat the dog", "cat dog", "the cat dog", "dog the cat"],
    ));
    cases.push(case(
        "stop",
        3,
        5,
        "cat dog",
        &["cat dog the bird", "cat the dog bird", "the cat dog bird"],
    ));
    // A leading stop word is a hole Lucene cannot look up: it dereferences the
    // missing empty-string context and crashes, so this case is not oracled —
    // ruscene skips that model and documents the divergence instead.
    // A trailing stop word ends the stream on a hole.
    cases.push(case(
        "stop",
        2,
        5,
        "cat the",
        &["cat the dog", "cat dog", "dog cat the"],
    ));
    // A trailing space makes the last token predict what follows.
    cases.push(case(
        "stop",
        2,
        5,
        "cat ",
        &["cat the dog", "cat dog", "dog cat"],
    ));

    // Whitespace analysis keeps case, so it is its own dictionary.
    cases.push(case(
        "whitespace",
        2,
        4,
        "Foo",
        &["Foo Bar", "Foo Baz", "foo bar"],
    ));

    // No results: the query's grams were never seen.
    cases.push(case("simple", 2, 5, "zzz", &["foo bar", "foo baz"]));

    // A unigram-only model: the shingle filter is not installed at all.
    cases.push(case(
        "simple",
        1,
        5,
        "fo",
        &["foo", "foo", "bar", "foobar", "food"],
    ));

    // A custom separator: a space here, so n-grams read like phrases.
    let mut spaced = case("simple", 2, 5, "foo", &["foo bar baz", "foo baz qux"]);
    spaced.separator = b' ';
    cases.push(spaced);

    // More completions than requested: the list is truncated to `num`.
    cases.push(case(
        "simple",
        2,
        2,
        "foo",
        &["foo aa", "foo bb", "foo cc", "foo dd", "foo aa"],
    ));

    // A trigram query that backs off to the bigram model.
    cases.push(case(
        "simple",
        3,
        5,
        "foo bar",
        &["foo bar baz", "foo bar qux", "foo bar baz"],
    ));

    // Weights are counts, so a repeated phrase outranks a one-off.
    cases.push(case(
        "simple",
        2,
        5,
        "the",
        &["the cat", "the cat", "the cat", "the dog", "the bird sat"],
    ));

    cases
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--generate") {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        for case in all_cases() {
            write_case(&mut out, &case).expect("write case");
        }
        return;
    }
    let Some(path) = args.first() else {
        eprintln!("usage: free_text_oracle --generate | free_text_oracle <file>");
        std::process::exit(2);
    };
    let script = fs::read_to_string(path).expect("read script");
    let mut out = io::stdout();
    for (index, line) in script.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let case = Case {
            analyzer: fields[0].to_string(),
            grams: fields[1].parse().expect("grams"),
            separator: u8::from_str_radix(fields[2], 16).expect("separator"),
            num: fields[3].parse().expect("num"),
            key: fields[4].to_string(),
            suggestions: if fields[5].is_empty() {
                Vec::new()
            } else {
                fields[5].split('|').map(|s| s.to_string()).collect()
            },
        };
        writeln!(out, "case {index}").expect("write case header");
        let body = run_case(&case);
        if !body.is_empty() {
            writeln!(out, "{body}").expect("write case body");
        }
    }
}
