//! Diffs `AnalyzingSuggester` against Lucene's own implementation.
//!
//! `cargo run --example analyzing_oracle -- --generate` prints a deterministic
//! script of suggester cases; `cargo run --example analyzing_oracle -- <file>`
//! replays a script and prints, for each case, the suggestion count and the
//! suggestions as `weight:key` pairs.
//!
//! A case is a tab-separated header, an entry count, that many entries, and one
//! query:
//!
//! ```text
//! options \t maxSurfaceForms \t maxGraphExpansions \t preservePosInc \t analyzer \t num
//! entryCount
//! term \t weight            (entryCount times)
//! query
//! ```
//!
//! `analyzer` is `simple` or `stop`, and an empty query is written `@EMPTY@`.
//! The output is one line per case, `count \t weight:key|weight:key|...`, or
//! `count \t ERR` when the build or lookup failed.
//! `tools/analyzing/java_oracle.sh` runs this and Lucene's `Oracle` over the
//! same script and diffs the two.

use std::env;
use std::fs;
use std::io::{self, Write};

use ruscene::analysis::{Analyzer, SimpleAnalyzer, StopAnalyzer, TokenStreamToAutomaton};
use ruscene::suggest::{
    AnalyzingSuggester, EXACT_FIRST, InputEntry, Lookup, PRESERVE_SEP, replace_sep,
};
use ruscene::util::automaton::get_finite_strings_limited;

/// One case: the suggester's options and its dictionary, then a query.
struct Case {
    options: u32,
    max_surface_forms: usize,
    max_graph_expansions: i32,
    preserve_position_increments: bool,
    stop_analyzer: bool,
    entries: Vec<(String, i64)>,
    query: String,
    num: usize,
}

/// A tiny linear congruential generator, so a sweep is reproducible without a
/// dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn pick<'a>(&mut self, options: &[&'a str]) -> &'a str {
        options[self.below(options.len() as u64) as usize]
    }
}

/// The words a generated surface form is built from.
const WORDS: [&str; 12] = [
    "ghost",
    "apple",
    "wifi",
    "the",
    "of",
    "town",
    "Christmas",
    "router",
    "pie",
    "and",
    "Wi-Fi",
    "Zebra",
];

/// The hand-picked cases, which pin down the shapes the random sweep would only
/// hit by chance.
fn fixed_cases() -> Vec<Case> {
    let simple = |num, options, entries: Vec<(&str, i64)>, query: &str| Case {
        options,
        max_surface_forms: 256,
        max_graph_expansions: -1,
        preserve_position_increments: false,
        stop_analyzer: false,
        entries: entries
            .into_iter()
            .map(|(term, weight)| (term.to_string(), weight))
            .collect(),
        query: query.to_string(),
        num,
    };

    vec![
        // A plain prefix query.
        simple(
            10,
            EXACT_FIRST | PRESERVE_SEP,
            vec![("Hello World", 10), ("Hello There", 8), ("Help", 5)],
            "hel",
        ),
        // Punctuation folds away on both sides.
        simple(10, EXACT_FIRST, vec![("Wi-Fi Router", 10)], "wifi route"),
        // Only the leading token can match.
        simple(10, EXACT_FIRST, vec![("hello world", 10)], "world"),
        // An exact match promoted ahead of a heavier completion.
        simple(
            10,
            EXACT_FIRST,
            vec![("apple", 1), ("apple pie", 100)],
            "apple",
        ),
        // The same dictionary without the flag: weight decides.
        simple(10, 0, vec![("apple", 1), ("apple pie", 100)], "apple"),
        // A trailing separator, preserved.
        simple(
            10,
            EXACT_FIRST | PRESERVE_SEP,
            vec![("ghost", 5), ("ghost town", 3)],
            "ghost ",
        ),
        // The same with the separator dropped.
        simple(
            10,
            EXACT_FIRST,
            vec![("ghost", 5), ("ghost town", 3)],
            "ghost ",
        ),
        // Two surface forms of one analyzed form.
        simple(10, EXACT_FIRST, vec![("WiFi", 9), ("Wifi", 7)], "wi"),
        // A repeated surface form collapses to the heaviest.
        simple(10, EXACT_FIRST, vec![("wifi", 1), ("wifi", 9)], "wifi"),
        // An empty dictionary.
        simple(10, EXACT_FIRST, Vec::new(), "a"),
        // A query that matches nothing.
        simple(10, EXACT_FIRST, vec![("alpha", 1)], "zeta"),
        // Equal weights: the key breaks the tie.
        simple(
            10,
            EXACT_FIRST,
            vec![("alpha", 7), ("alto", 7), ("always", 7)],
            "al",
        ),
    ]
}

/// Cases pinning down the trailing-hole interaction between a
/// token-dropping filter and a query that ends on a separator.
fn trailing_hole_cases() -> Vec<Case> {
    let case = |analyzer_stop: bool,
                options: u32,
                preserve: bool,
                entries: Vec<(&str, i64)>,
                query: &str| Case {
        options,
        max_surface_forms: 256,
        max_graph_expansions: -1,
        preserve_position_increments: preserve,
        stop_analyzer: analyzer_stop,
        entries: entries
            .into_iter()
            .map(|(term, weight)| (term.to_string(), weight))
            .collect(),
        query: query.to_string(),
        num: 10,
    };

    let mut cases = Vec::new();
    for preserve in [false, true] {
        for (entry, queries) in [
            ("router-and", ["router", "router-"]),
            ("apple of", ["apple", "apple "]),
            ("apple of pie", ["apple", "apple "]),
            ("router ", ["router", "router "]),
        ] {
            for query in queries {
                cases.push(case(true, PRESERVE_SEP, preserve, vec![(entry, 13)], query));
                cases.push(case(
                    false,
                    PRESERVE_SEP,
                    preserve,
                    vec![(entry, 13)],
                    query,
                ));
            }
        }
    }
    cases.push(case(true, 0, false, vec![("router-and", 9)], "router-"));
    cases.push(case(true, 0, false, vec![("router-and", 9)], "router"));
    cases
}

/// The option combinations a generated case can use.
const OPTION_SETS: [u32; 4] = [0, EXACT_FIRST, PRESERVE_SEP, EXACT_FIRST | PRESERVE_SEP];

/// A reproducible sweep over the options, dictionaries and query shapes.
fn generated_cases() -> Vec<Case> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut cases = Vec::new();
    for _ in 0..2400 {
        let entry_count = rng.below(5);
        let mut entries = Vec::new();
        for _ in 0..entry_count {
            let words = 1 + rng.below(3);
            let mut term = String::new();
            for word in 0..words {
                if word > 0 {
                    term.push(if rng.below(4) == 0 { '-' } else { ' ' });
                }
                term.push_str(rng.pick(&WORDS));
            }
            let weight = 1 + rng.below(20) as i64;
            entries.push((term, weight));
        }

        // The query is a random prefix of a dictionary term, the whole term, or
        // an unknown word, so it exercises exact, prefix and no-match lookups.
        let query = if entries.is_empty() || rng.below(4) == 0 {
            rng.pick(&WORDS).to_string()
        } else {
            let term = &entries[rng.below(entries.len() as u64) as usize].0;
            let cut = rng.below(term.len() as u64 + 1) as usize;
            // Cut at a character boundary so the query stays valid UTF-8.
            let cut = (0..=cut)
                .rev()
                .find(|&index| term.is_char_boundary(index))
                .unwrap_or(0);
            let mut query = term[..cut].to_string();
            if rng.below(6) == 0 {
                query.push(' ');
            }
            query
        };

        let max_surface_forms = *[1usize, 2, 4, 256].get(rng.below(4) as usize).unwrap();
        let max_graph_expansions = *[-1i32, 1, 3, 10].get(rng.below(4) as usize).unwrap();
        cases.push(Case {
            options: OPTION_SETS[rng.below(4) as usize],
            max_surface_forms,
            max_graph_expansions,
            preserve_position_increments: rng.below(2) == 1,
            stop_analyzer: rng.below(3) == 0,
            entries,
            query,
            num: 1 + rng.below(8) as usize,
        });
    }
    cases
}

fn print_script(cases: &[Case]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for case in cases {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}",
            case.options,
            case.max_surface_forms,
            case.max_graph_expansions,
            u8::from(case.preserve_position_increments),
            if case.stop_analyzer { "stop" } else { "simple" },
            case.num
        )?;
        writeln!(out, "{}", case.entries.len())?;
        for (term, weight) in &case.entries {
            writeln!(out, "{term}\t{weight}")?;
        }
        writeln!(
            out,
            "{}",
            if case.query.is_empty() {
                "@EMPTY@"
            } else {
                &case.query
            }
        )?;
    }
    out.flush()
}

/// Parses a script into cases, skipping blank lines the way the Java oracle
/// does.
fn parse_script(text: &str) -> Result<Vec<Case>, String> {
    let mut lines = text.lines().filter(|line| !line.is_empty());
    let mut cases = Vec::new();
    while let Some(header) = lines.next() {
        let fields: Vec<&str> = header.split('\t').collect();
        if fields.len() != 6 {
            return Err(format!("malformed case header: {header:?}"));
        }
        let num = |index: usize| {
            fields[index]
                .parse::<usize>()
                .map_err(|_| header.to_string())
        };
        let entry_count: usize = lines
            .next()
            .ok_or("script ended inside a case")?
            .parse()
            .map_err(|_| header.to_string())?;
        let mut entries = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let line = lines.next().ok_or("script ended inside a case")?;
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 2 {
                return Err(format!("malformed entry line: {line:?}"));
            }
            entries.push((
                parts[0].to_string(),
                parts[1].parse().map_err(|_| line.to_string())?,
            ));
        }
        let query = lines
            .next()
            .ok_or("script ended inside a case")?
            .to_string();
        cases.push(Case {
            options: num(0)? as u32,
            max_surface_forms: num(1)?,
            max_graph_expansions: fields[2].parse().map_err(|_| header.to_string())?,
            preserve_position_increments: fields[3] == "1",
            stop_analyzer: fields[4] == "stop",
            entries,
            query: if query == "@EMPTY@" {
                String::new()
            } else {
                query
            },
            num: num(5)?,
        });
    }
    Ok(cases)
}

/// Builds the suggester a case describes and renders its suggestions, as the
/// Java oracle does. A build or lookup failure renders as `ERR`.
fn run_case(case: &Case) -> String {
    let analyzer = || -> Box<dyn Analyzer> {
        if case.stop_analyzer {
            Box::new(StopAnalyzer::english())
        } else {
            Box::new(SimpleAnalyzer::new())
        }
    };
    let mut suggester = match AnalyzingSuggester::with_options(
        analyzer(),
        analyzer(),
        case.options,
        case.max_surface_forms,
        case.max_graph_expansions,
        case.preserve_position_increments,
    ) {
        Ok(suggester) => suggester,
        Err(_) => return "ERR".to_string(),
    };
    if suggester
        .build(
            case.entries
                .iter()
                .map(|(term, weight)| InputEntry::new(term.clone(), *weight)),
        )
        .is_err()
    {
        return "ERR".to_string();
    }

    let count = suggester.count();
    match suggester.lookup(&case.query, case.num) {
        Ok(results) => {
            let rendered = results
                .iter()
                .map(|result| format!("{}:{}", result.weight, result.key))
                .collect::<Vec<_>>()
                .join("|");
            format!("{count}\t{rendered}")
        }
        Err(_) => format!("{count}\tERR"),
    }
}

/// Builds the automaton a case's analyzer makes of `text`, after the separator
/// rewrite the suggester applies — the internals the lookup compares.
fn analyzed_forms(case: &Case, text: &str) -> Vec<String> {
    let analyzer: Box<dyn Analyzer> = if case.stop_analyzer {
        Box::new(StopAnalyzer::english())
    } else {
        Box::new(SimpleAnalyzer::new())
    };
    let (tokens, end_increment) = analyzer.analyze_with_end("", text);
    let mut builder = TokenStreamToAutomaton::new();
    builder.set_preserve_position_increments(case.preserve_position_increments);
    builder.set_final_offset_gap_as_hole(true);
    let automaton = builder.to_automaton_with_end(&tokens, text.len(), end_increment);
    let automaton = replace_sep(&automaton, case.options & PRESERVE_SEP != 0);
    let Ok(strings) = get_finite_strings_limited(&automaton, 1000) else {
        return vec!["ERR".to_string()];
    };
    let mut rendered: Vec<String> = strings
        .iter()
        .map(|labels| {
            labels
                .iter()
                .map(|label| label.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    rendered.sort();
    rendered
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--generate") => {
            print_script(&fixed_cases())?;
            print_script(&trailing_hole_cases())?;
            print_script(&generated_cases())?;
        }
        Some("--case") => {
            // Prints the case at the given one-based index, in script form.
            let index: usize = args[1].parse()?;
            let mut cases = fixed_cases();
            cases.extend(trailing_hole_cases());
            cases.extend(generated_cases());
            print_script(&cases[index - 1..index])?;
        }
        Some("--dump") => {
            // Prints the analyzed forms of each entry and of the query: the
            // internals the lookup compares, for diffing against Lucene.
            let text = fs::read_to_string(&args[1])?;
            let cases = parse_script(&text)?;
            let stdout = io::stdout();
            let mut out = io::BufWriter::new(stdout.lock());
            for case in &cases {
                writeln!(out, "{}", run_case(case))?;
                for (term, _) in &case.entries {
                    writeln!(out, "E:{term}={}", analyzed_forms(case, term).join(";"))?;
                }
                writeln!(out, "Q={}", analyzed_forms(case, &case.query).join(";"))?;
            }
            out.flush()?;
        }
        Some(path) => {
            let text = fs::read_to_string(path)?;
            let cases = parse_script(&text)?;
            let stdout = io::stdout();
            let mut out = io::BufWriter::new(stdout.lock());
            for case in &cases {
                writeln!(out, "{}", run_case(case))?;
            }
            out.flush()?;
        }
        None => {
            eprintln!("usage: analyzing_oracle --generate | analyzing_oracle <script>");
            std::process::exit(2);
        }
    }
    Ok(())
}
