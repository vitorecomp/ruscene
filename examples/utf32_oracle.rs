//! Oracle harness for [`Utf32ToUtf8`].
//!
//! Given a code point range and a list of hex byte sequences, prints which of
//! them the converted automaton accepts — the exact output Lucene's own
//! `UTF32ToUTF8` produces, so `tools/utf32/java_oracle.sh` can diff the two.
//!
//! Usage: `cargo run --example utf32_oracle -- <start> <end> <hex>...` where
//! each `<hex>` is space-separated two-digit bytes, e.g. `"E0 A0 80"`.

use ruscene::util::automaton::operations::determinize;
use ruscene::util::automaton::{Automaton, MAX_DETERMINIZED_STATES, RunAutomaton, Utf32ToUtf8};

/// An automaton accepting every single code point in `[start, end]`.
fn range(start: i32, end: i32) -> Automaton {
    let mut automaton = Automaton::new();
    let accept = automaton.create_state();
    automaton.set_accept(accept, true);
    automaton.add_transition(0, accept, start, end);
    automaton.finish_state(0);
    automaton.finish_state(accept);
    automaton
}

/// Parses a space-separated list of hex byte values.
fn parse_hex(text: &str) -> Vec<i32> {
    text.split_whitespace()
        .map(|part| i32::from_str_radix(part, 16).expect("hex byte"))
        .collect()
}

/// Renders byte labels as uppercase two-digit hex.
fn render(labels: &[i32]) -> String {
    labels
        .iter()
        .map(|label| format!("{label:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: utf32_oracle <start> <end> <hex>...");
        std::process::exit(2);
    }
    let start: i32 = args[0].parse().expect("start code point");
    let end: i32 = args[1].parse().expect("end code point");

    let mut converter = Utf32ToUtf8::new();
    let converted = converter.convert(&range(start, end));
    let converted = determinize(&converted, MAX_DETERMINIZED_STATES).expect("determinize");
    let runner = RunAutomaton::new(converted);

    let mut out = String::new();
    for probe in &args[2..] {
        let labels = parse_hex(probe);
        let verdict = if runner.run(&labels) {
            "ACCEPT"
        } else {
            "reject"
        };
        out.push_str(&format!("{}\t{}\n", render(&labels), verdict));
    }
    print!("{out}");
}
