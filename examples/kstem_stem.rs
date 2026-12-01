//! Stems every line of a file with the KStem English stemmer, writing the stems
//! to stdout.
//!
//! `cargo run --example kstem_stem -- <input-file>`
//!
//! This exists to diff the port against an oracle: Lucene's own
//! `org.apache.lucene.analysis.en.KStemmer` run on a JVM over the same input
//! produces the reference stream, and any difference is a porting bug.

use ruscene::analysis::KStemmer;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: kstem_stem <input-file>");
        std::process::exit(2);
    }
    let input = std::fs::read_to_string(&args[1]).expect("read input");
    let mut stemmer = KStemmer::new();
    let mut out = String::new();
    for line in input.lines() {
        out.push_str(&stemmer.stem(line));
        out.push('\n');
    }
    print!("{out}");
}
