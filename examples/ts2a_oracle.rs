//! Diffs `TokenStreamToAutomaton` against Lucene's own implementation.
//!
//! `cargo run --example ts2a_oracle -- --generate` prints a deterministic script
//! of token-stream cases; `cargo run --example ts2a_oracle -- <file>` replays a
//! script and prints the strings each resulting automaton accepts.
//!
//! A script line is a tab-separated flag header followed by its tokens:
//!
//! ```text
//! preserveIncrements \t finalOffsetGapAsHole \t unicodeArcs \t finalOffset \t count
//! term \t positionIncrement \t positionLength \t endOffset      (count times)
//! ```
//!
//! The output is one line per case, `count \t accepted-strings`: the accepted
//! strings sorted lexicographically and joined with `;`, each string's labels
//! joined with a space. `tools/ts2a/java_oracle.sh` runs this and Lucene's
//! `Oracle` over the same script and diffs the two.

use std::env;
use std::fs;
use std::io::{self, Write};

use ruscene::analysis::TokenStreamToAutomaton;
use ruscene::analysis::tokenizer::Token;
use ruscene::util::automaton::get_finite_strings;

/// One token of a case, in Lucene's attribute terms.
struct ScriptToken {
    term: String,
    increment: i32,
    position_length: i32,
    end_offset: usize,
}

/// One case: the three options, the stream's final offset, and its tokens.
struct Case {
    preserve_increments: bool,
    final_offset_gap_as_hole: bool,
    unicode_arcs: bool,
    final_offset: usize,
    tokens: Vec<ScriptToken>,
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
}

/// The terms a generated token can carry: the empty term, single and multi byte
/// ASCII, and a term whose UTF-8 is more than one byte per character.
const TERMS: [&str; 7] = ["", "a", "b", "ab", "abc", "ba", "é"];

/// The hand-picked cases, which pin down the shapes the random sweep would only
/// hit by chance.
fn fixed_cases() -> Vec<Case> {
    let t = |term: &str, increment: i32, position_length: i32, end_offset: usize| ScriptToken {
        term: term.to_string(),
        increment,
        position_length,
        end_offset,
    };

    vec![
        // A lone token.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 3,
            tokens: vec![t("abc", 1, 1, 3)],
        },
        // Two adjacent tokens.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 6,
            tokens: vec![t("a", 1, 1, 1), t("b", 1, 1, 3)],
        },
        // A skipped position: posInc 2 leaves a hole.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 6,
            tokens: vec![t("a", 1, 1, 1), t("b", 2, 1, 5)],
        },
        // The same with position increments closed up.
        Case {
            preserve_increments: false,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 6,
            tokens: vec![t("a", 1, 1, 1), t("b", 2, 1, 5)],
        },
        // A token spanning two positions (a shingle).
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 2,
            tokens: vec![t("hi", 1, 2, 2)],
        },
        // Synonyms at one position.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 1,
            tokens: vec![t("a", 1, 1, 1), t("b", 0, 1, 1)],
        },
        // A stream starting at position 1 (position 0 is a hole).
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 1,
            tokens: vec![t("a", 2, 1, 1)],
        },
        // Text continuing past the last token, with the gap turned into holes.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: true,
            unicode_arcs: false,
            final_offset: 5,
            tokens: vec![t("a", 1, 1, 3)],
        },
        // The same, with the text ending at the token.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: true,
            unicode_arcs: false,
            final_offset: 3,
            tokens: vec![t("a", 1, 1, 3)],
        },
        // Unicode code-point labels.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: true,
            final_offset: 2,
            tokens: vec![t("é", 1, 1, 2)],
        },
        // An empty term.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 0,
            tokens: vec![t("", 1, 1, 0)],
        },
        // No tokens at all.
        Case {
            preserve_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
            final_offset: 0,
            tokens: Vec::new(),
        },
    ]
}

/// A reproducible sweep over the option combinations and token shapes.
fn generated_cases() -> Vec<Case> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut cases = Vec::new();
    for flags in 0..8u64 {
        for _ in 0..400 {
            let count = 1 + rng.below(4);
            let mut tokens = Vec::new();
            let mut end_offset = 0usize;
            for index in 0..count {
                let increment = if index == 0 {
                    1 + rng.below(3) as i32
                } else {
                    rng.below(4) as i32
                };
                let position_length = 1 + rng.below(2) as i32;
                end_offset += rng.below(4) as usize;
                tokens.push(ScriptToken {
                    term: TERMS[rng.below(TERMS.len() as u64) as usize].to_string(),
                    increment,
                    position_length,
                    end_offset,
                });
            }
            let final_offset = end_offset + rng.below(3) as usize;
            cases.push(Case {
                preserve_increments: flags & 1 != 0,
                final_offset_gap_as_hole: flags & 2 != 0,
                unicode_arcs: flags & 4 != 0,
                final_offset,
                tokens,
            });
        }
    }
    cases
}

fn print_script(cases: &[Case]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for case in cases {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}",
            u8::from(case.preserve_increments),
            u8::from(case.final_offset_gap_as_hole),
            u8::from(case.unicode_arcs),
            case.final_offset,
            case.tokens.len()
        )?;
        for token in &case.tokens {
            let term = if token.term.is_empty() {
                "@EMPTY@"
            } else {
                token.term.as_str()
            };
            writeln!(
                out,
                "{}\t{}\t{}\t{}",
                term, token.increment, token.position_length, token.end_offset
            )?;
        }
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
        if fields.len() != 5 {
            return Err(format!("malformed case header: {header:?}"));
        }
        let flag = |index: usize| fields[index] == "1";
        let final_offset: usize = fields[3].parse().map_err(|_| header.to_string())?;
        let count: usize = fields[4].parse().map_err(|_| header.to_string())?;
        let mut tokens = Vec::with_capacity(count);
        for _ in 0..count {
            let line = lines.next().ok_or("script ended inside a case")?;
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 4 {
                return Err(format!("malformed token line: {line:?}"));
            }
            let term = if fields[0] == "@EMPTY@" {
                String::new()
            } else {
                fields[0].to_string()
            };
            tokens.push(ScriptToken {
                term,
                increment: fields[1].parse().map_err(|_| line.to_string())?,
                position_length: fields[2].parse().map_err(|_| line.to_string())?,
                end_offset: fields[3].parse().map_err(|_| line.to_string())?,
            });
        }
        cases.push(Case {
            preserve_increments: flag(0),
            final_offset_gap_as_hole: flag(1),
            unicode_arcs: flag(2),
            final_offset,
            tokens,
        });
    }
    Ok(cases)
}

/// Turns a case into ruscene tokens, whose positions are absolute rather than
/// incremental.
fn to_tokens(case: &Case) -> Vec<Token> {
    let mut position = -1i32;
    case.tokens
        .iter()
        .map(|script| {
            position += script.increment;
            Token {
                term: script.term.clone(),
                position,
                position_length: script.position_length,
                end_offset: script.end_offset,
                ..Token::default()
            }
        })
        .collect()
}

/// The strings a case's automaton accepts, rendered the way the Java oracle
/// does.
fn run_case(case: &Case) -> Vec<String> {
    let mut builder = TokenStreamToAutomaton::new();
    builder.set_preserve_position_increments(case.preserve_increments);
    builder.set_final_offset_gap_as_hole(case.final_offset_gap_as_hole);
    builder.set_unicode_arcs(case.unicode_arcs);

    let automaton = builder.to_automaton_with_final_offset(&to_tokens(case), case.final_offset);
    let strings = get_finite_strings(&automaton, 100_000).expect("automaton must be finite");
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
            print_script(&generated_cases())?;
        }
        Some(path) => {
            let text = fs::read_to_string(path)?;
            let cases = parse_script(&text)?;
            let stdout = io::stdout();
            let mut out = io::BufWriter::new(stdout.lock());
            for case in &cases {
                let strings = run_case(case);
                writeln!(out, "{}\t{}", strings.len(), strings.join(";"))?;
            }
            out.flush()?;
        }
        None => {
            eprintln!("usage: ts2a_oracle --generate | ts2a_oracle <script>");
            std::process::exit(2);
        }
    }
    Ok(())
}
