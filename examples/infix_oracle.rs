//! Diffs `AnalyzingInfixSuggester` against Lucene's own implementation.
//!
//! `cargo run --example infix_oracle -- --generate` prints a deterministic
//! script of suggester cases; `cargo run --example infix_oracle -- <file>`
//! replays a script and prints, for each case, the same result lines Lucene's
//! `Oracle` prints, so the two can be diffed.
//!
//! A case is a tab-separated header, an operation count, and that many
//! operations:
//!
//! ```text
//! analyzer \t minPrefixChars \t allTermsRequired \t highlight
//!   \t commitOnBuild \t closeIndexWriterOnBuild
//! opCount
//! op...
//! ```
//!
//! `tools/infix/java_oracle.sh` runs this and Lucene's `Oracle` over the same
//! script and diffs the two.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Write};

use ruscene::analysis::{Analyzer, SimpleAnalyzer, StandardAnalyzer, WhitespaceAnalyzer};
use ruscene::search::Occur;
use ruscene::store::RamDirectory;
use ruscene::suggest::InputEntry;
use ruscene::suggest::analyzing::{
    AnalyzingInfixSuggester, BlendedInfixSuggester, BlenderType, InfixLookupResult,
};

/// One dictionary entry, as an operation or a build input carries it.
#[derive(Clone, Debug)]
struct Entry {
    text: String,
    weight: i64,
    payload: Option<Vec<u8>>,
    contexts: Option<BTreeSet<String>>,
}

/// One operation in a case's script.
#[derive(Clone, Debug)]
enum Op {
    /// `B`: build the dictionary from these entries.
    Build(Vec<Entry>),
    /// `A`: add one suggestion.
    Add(Entry),
    /// `U`: update one suggestion's exact text.
    Update(Entry),
    /// `R`: refresh.
    Refresh,
    /// `C`: commit.
    Commit,
    /// `G`: print the indexed count.
    Count,
    /// `L`: look up a key.
    Lookup {
        key: String,
        num: usize,
        all_terms_required: bool,
        do_highlight: bool,
        contexts: Option<Vec<(String, Occur)>>,
    },
}

/// Which suggester a case builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `AnalyzingInfixSuggester`.
    Infix,
    /// `BlendedInfixSuggester`.
    Blended,
}

/// One case: the suggester's options and its script.
#[derive(Clone, Debug)]
struct Case {
    kind: Kind,
    analyzer: String,
    min_prefix_chars: usize,
    all_terms_required: bool,
    highlight: bool,
    commit_on_build: bool,
    close_on_build: bool,
    blender_type: BlenderType,
    num_factor: usize,
    exponent: f64,
    ops: Vec<Op>,
}

/// Parses a script into cases.
///
/// # Errors
///
/// Returns any I/O or parse error.
fn parse_script(text: &str) -> Result<Vec<Case>, Box<dyn std::error::Error>> {
    let mut lines = text.lines();
    let mut cases = Vec::new();
    while let Some(header) = lines.next() {
        if header.is_empty() {
            continue;
        }
        let head: Vec<&str> = header.split('\t').collect();
        if head.len() < 10 {
            return Err(format!("malformed header: {header}").into());
        }
        let kind = match head[0] {
            "infix" => Kind::Infix,
            "blended" => Kind::Blended,
            other => return Err(format!("unknown kind {other}").into()),
        };
        let analyzer = head[1].to_string();
        let min_prefix_chars = head[2].parse()?;
        let all_terms_required = head[3].parse()?;
        let highlight = head[4].parse()?;
        let commit_on_build = head[5].parse()?;
        let close_on_build = head[6].parse()?;
        let blender_type = match head[7] {
            "linear" => BlenderType::PositionLinear,
            "reciprocal" => BlenderType::PositionReciprocal,
            "exponential" => BlenderType::PositionExponentialReciprocal,
            "custom" => BlenderType::Custom,
            other => return Err(format!("unknown blender {other}").into()),
        };
        let num_factor = head[8].parse()?;
        let exponent = head[9].parse()?;

        let op_count: usize = lines.next().ok_or("missing operation count")?.parse()?;
        let mut ops = Vec::new();
        for _ in 0..op_count {
            let line = lines.next().ok_or("missing operation")?;
            let fields: Vec<&str> = line.split('\t').collect();
            match fields[0] {
                "B" => {
                    let count: usize = fields[1].parse()?;
                    let mut entries = Vec::with_capacity(count);
                    for _ in 0..count {
                        let entry = lines.next().ok_or("missing entry")?;
                        let entry: Vec<&str> = entry.split('\t').collect();
                        entries.push(Entry {
                            text: entry[0].to_string(),
                            weight: entry[1].parse()?,
                            payload: parse_payload(entry[2]),
                            contexts: parse_contexts(entry[3]),
                        });
                    }
                    ops.push(Op::Build(entries));
                }
                "A" | "U" => {
                    let entry = Entry {
                        text: fields[1].to_string(),
                        weight: fields[2].parse()?,
                        payload: parse_payload(fields[4]),
                        contexts: parse_contexts(fields[3]),
                    };
                    if fields[0] == "A" {
                        ops.push(Op::Add(entry));
                    } else {
                        ops.push(Op::Update(entry));
                    }
                }
                "R" => ops.push(Op::Refresh),
                "C" => ops.push(Op::Commit),
                "G" => ops.push(Op::Count),
                "L" => ops.push(Op::Lookup {
                    key: fields[1].to_string(),
                    num: fields[2].parse()?,
                    all_terms_required: fields[3].parse()?,
                    do_highlight: fields[4].parse()?,
                    contexts: parse_context_spec(fields[5]),
                }),
                other => return Err(format!("unknown operation {other}").into()),
            }
        }
        cases.push(Case {
            kind,
            analyzer,
            min_prefix_chars,
            all_terms_required,
            highlight,
            commit_on_build,
            close_on_build,
            blender_type,
            num_factor,
            exponent,
            ops,
        });
    }
    Ok(cases)
}

/// Parses a payload field: `-` for none, otherwise lowercase hex.
fn parse_payload(field: &str) -> Option<Vec<u8>> {
    if field == "-" {
        return None;
    }
    let mut bytes = Vec::with_capacity(field.len() / 2);
    for chunk in field.as_bytes().chunks(2) {
        let pair = std::str::from_utf8(chunk).expect("hex pair is ASCII");
        bytes.push(u8::from_str_radix(pair, 16).expect("hex pair"));
    }
    Some(bytes)
}

/// Parses a context list: `-` for none, otherwise `;`-joined names.
fn parse_contexts(field: &str) -> Option<BTreeSet<String>> {
    if field == "-" {
        return None;
    }
    if field.is_empty() {
        return Some(BTreeSet::new());
    }
    Some(field.split(';').map(str::to_string).collect())
}

/// Parses a context spec: `-` for none, otherwise `;`-joined `name=occur`.
fn parse_context_spec(field: &str) -> Option<Vec<(String, Occur)>> {
    if field == "-" {
        return None;
    }
    let mut clauses = Vec::new();
    for pair in field.split(';') {
        let (name, occur) = pair.split_once('=').expect("name=occur");
        let occur = match occur {
            "must" => Occur::Must,
            "should" => Occur::Should,
            "mustnot" => Occur::MustNot,
            "filter" => Occur::Filter,
            other => panic!("unknown occur {other}"),
        };
        clauses.push((name.to_string(), occur));
    }
    Some(clauses)
}

/// Renders a payload for comparison: `null`, `empty`, or lowercase hex.
fn render_payload(payload: &Option<Vec<u8>>) -> String {
    match payload {
        None => "null".to_string(),
        Some(bytes) if bytes.is_empty() => "empty".to_string(),
        Some(bytes) => hex(bytes),
    }
}

/// Renders a context set for comparison: `null`, `empty`, or a comma-joined
/// sorted list.
fn render_contexts(contexts: &Option<BTreeSet<String>>) -> String {
    match contexts {
        None => "null".to_string(),
        Some(contexts) if contexts.is_empty() => "empty".to_string(),
        Some(contexts) => contexts.iter().cloned().collect::<Vec<_>>().join(","),
    }
}

/// Lowercase hex of `bytes`.
fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Selects an analyzer by name.
fn analyzer(name: &str) -> Box<dyn Analyzer> {
    match name {
        "simple" => Box::new(SimpleAnalyzer::new()),
        "whitespace" => Box::new(WhitespaceAnalyzer::new()),
        "standard" => Box::new(StandardAnalyzer::new()),
        other => panic!("unknown analyzer {other}"),
    }
}

/// Renders one result line.
fn render_result(result: &InfixLookupResult) -> String {
    let highlight = result.highlight_key.as_deref().unwrap_or("-");
    format!(
        "{}\t{}\t{}\t{}\t{}",
        result.weight,
        result.key,
        highlight,
        render_payload(&result.payload),
        render_contexts(&result.contexts),
    )
}

/// A suggester of either kind, so one case runner drives both.
enum Suggester {
    Infix(AnalyzingInfixSuggester),
    Blended(BlendedInfixSuggester),
}

impl Suggester {
    fn build(&mut self, entries: Vec<InputEntry>) -> ruscene::error::Result<()> {
        match self {
            Suggester::Infix(suggester) => suggester.build(entries),
            Suggester::Blended(suggester) => suggester.build(entries),
        }
    }

    fn add(
        &mut self,
        text: &str,
        contexts: Option<&BTreeSet<String>>,
        weight: i64,
        payload: Option<&[u8]>,
    ) -> ruscene::error::Result<()> {
        match self {
            Suggester::Infix(suggester) => suggester.add(text, contexts, weight, payload),
            Suggester::Blended(suggester) => suggester.add(text, contexts, weight, payload),
        }
    }

    fn update(
        &mut self,
        text: &str,
        contexts: Option<&BTreeSet<String>>,
        weight: i64,
        payload: Option<&[u8]>,
    ) -> ruscene::error::Result<()> {
        match self {
            Suggester::Infix(suggester) => suggester.update(text, contexts, weight, payload),
            Suggester::Blended(suggester) => suggester.update(text, contexts, weight, payload),
        }
    }

    fn refresh(&mut self) -> ruscene::error::Result<()> {
        match self {
            Suggester::Infix(suggester) => suggester.refresh(),
            Suggester::Blended(suggester) => suggester.refresh(),
        }
    }

    fn commit(&mut self) -> ruscene::error::Result<()> {
        match self {
            Suggester::Infix(suggester) => suggester.commit(),
            Suggester::Blended(suggester) => suggester.commit(),
        }
    }

    fn get_count(&self) -> usize {
        match self {
            Suggester::Infix(suggester) => suggester.get_count(),
            Suggester::Blended(suggester) => suggester.get_count(),
        }
    }

    fn lookup_advanced(
        &self,
        key: &str,
        context_info: Option<&std::collections::BTreeMap<String, Occur>>,
        num: usize,
        all_terms_required: bool,
        do_highlight: bool,
    ) -> ruscene::error::Result<Vec<InfixLookupResult>> {
        match self {
            Suggester::Infix(suggester) => {
                suggester.lookup_advanced(key, context_info, num, all_terms_required, do_highlight)
            }
            Suggester::Blended(suggester) => {
                suggester.lookup_advanced(key, context_info, num, all_terms_required, do_highlight)
            }
        }
    }

    fn close(&mut self) {
        let _ = match self {
            Suggester::Infix(suggester) => suggester.close(),
            Suggester::Blended(suggester) => suggester.close(),
        };
    }
}

/// Runs one case, returning the output lines Lucene's `Oracle` would print.
fn run_case(case: &Case) -> Result<Vec<String>, ruscene::error::Error> {
    let directory = Box::new(RamDirectory::new());
    let mut suggester = match case.kind {
        Kind::Infix => Suggester::Infix(AnalyzingInfixSuggester::full(
            directory,
            analyzer(&case.analyzer),
            analyzer(&case.analyzer),
            case.min_prefix_chars,
            case.commit_on_build,
            case.all_terms_required,
            case.highlight,
            case.close_on_build,
        )),
        Kind::Blended => Suggester::Blended(BlendedInfixSuggester::full(
            directory,
            analyzer(&case.analyzer),
            analyzer(&case.analyzer),
            case.min_prefix_chars,
            case.blender_type,
            case.num_factor,
            Some(case.exponent),
            case.commit_on_build,
            case.all_terms_required,
            case.highlight,
        )),
    };

    let mut lines = Vec::new();
    let mut lookup_index = 0usize;
    for op in &case.ops {
        match op {
            Op::Build(entries) => {
                let inputs = entries
                    .iter()
                    .map(|entry| InputEntry {
                        term: entry.text.clone(),
                        weight: entry.weight,
                        payload: entry.payload.clone(),
                        contexts: entry.contexts.clone(),
                    })
                    .collect::<Vec<_>>();
                if let Err(error) = suggester.build(inputs) {
                    lines.push(format!("ERR {}", error));
                }
            }
            Op::Add(entry) => {
                if let Err(error) = suggester.add(
                    &entry.text,
                    entry.contexts.as_ref(),
                    entry.weight,
                    entry.payload.as_deref(),
                ) {
                    lines.push(format!("ERR {}", error));
                }
            }
            Op::Update(entry) => {
                if let Err(error) = suggester.update(
                    &entry.text,
                    entry.contexts.as_ref(),
                    entry.weight,
                    entry.payload.as_deref(),
                ) {
                    lines.push(format!("ERR {}", error));
                }
            }
            Op::Refresh => {
                if let Err(error) = suggester.refresh() {
                    lines.push(format!("ERR {}", error));
                }
            }
            Op::Commit => {
                if let Err(error) = suggester.commit() {
                    lines.push(format!("ERR {}", error));
                }
            }
            Op::Count => lines.push(format!("count {}", suggester.get_count())),
            Op::Lookup {
                key,
                num,
                all_terms_required,
                do_highlight,
                contexts,
            } => {
                let context_info = contexts.as_ref().map(|clauses| {
                    clauses
                        .iter()
                        .cloned()
                        .collect::<std::collections::BTreeMap<_, _>>()
                });
                match suggester.lookup_advanced(
                    key,
                    context_info.as_ref(),
                    *num,
                    *all_terms_required,
                    *do_highlight,
                ) {
                    Ok(results) => {
                        lines.push(format!("L {key} {} #{lookup_index}", results.len()));
                        for result in &results {
                            lines.push(render_result(result));
                        }
                    }
                    Err(error) => lines.push(format!("ERR {}", error)),
                }
                lookup_index += 1;
            }
        }
    }
    suggester.close();
    Ok(lines)
}

/// Writes a signal's source of one entry: `text \t weight \t payload \t contexts`.
fn write_entry(out: &mut dyn Write, entry: &Entry) -> io::Result<()> {
    writeln!(
        out,
        "{}\t{}\t{}\t{}",
        entry.text,
        entry.weight,
        entry
            .payload
            .as_ref()
            .map_or("-".to_string(), |bytes| hex(bytes)),
        match &entry.contexts {
            None => "-".to_string(),
            Some(contexts) => contexts.iter().cloned().collect::<Vec<_>>().join(";"),
        }
    )
}

/// Writes a context spec field.
fn write_context_spec(clauses: &Option<Vec<(String, Occur)>>) -> String {
    match clauses {
        None => "-".to_string(),
        Some(clauses) => clauses
            .iter()
            .map(|(name, occur)| {
                let occur = match occur {
                    Occur::Must => "must",
                    Occur::Should => "should",
                    Occur::MustNot => "mustnot",
                    Occur::Filter => "filter",
                };
                format!("{name}={occur}")
            })
            .collect::<Vec<_>>()
            .join(";"),
    }
}

/// Writes one case in script form.
fn write_case(out: &mut dyn Write, case: &Case) -> io::Result<()> {
    let kind = match case.kind {
        Kind::Infix => "infix",
        Kind::Blended => "blended",
    };
    let blender = match case.blender_type {
        BlenderType::PositionLinear => "linear",
        BlenderType::PositionReciprocal => "reciprocal",
        BlenderType::PositionExponentialReciprocal => "exponential",
        BlenderType::Custom => "custom",
    };
    writeln!(
        out,
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        kind,
        case.analyzer,
        case.min_prefix_chars,
        case.all_terms_required,
        case.highlight,
        case.commit_on_build,
        case.close_on_build,
        blender,
        case.num_factor,
        case.exponent
    )?;
    writeln!(out, "{}", case.ops.len())?;
    for op in &case.ops {
        match op {
            Op::Build(entries) => {
                writeln!(out, "B\t{}", entries.len())?;
                for entry in entries {
                    write_entry(out, entry)?;
                }
            }
            Op::Add(entry) => {
                let contexts = match &entry.contexts {
                    None => "-".to_string(),
                    Some(contexts) => contexts.iter().cloned().collect::<Vec<_>>().join(";"),
                };
                let payload = entry
                    .payload
                    .as_ref()
                    .map_or("-".to_string(), |bytes| hex(bytes));
                writeln!(
                    out,
                    "A\t{}\t{}\t{contexts}\t{payload}",
                    entry.text, entry.weight
                )?;
            }
            Op::Update(entry) => {
                let contexts = match &entry.contexts {
                    None => "-".to_string(),
                    Some(contexts) => contexts.iter().cloned().collect::<Vec<_>>().join(";"),
                };
                let payload = entry
                    .payload
                    .as_ref()
                    .map_or("-".to_string(), |bytes| hex(bytes));
                writeln!(
                    out,
                    "U\t{}\t{}\t{contexts}\t{payload}",
                    entry.text, entry.weight
                )?;
            }
            Op::Refresh => writeln!(out, "R")?,
            Op::Commit => writeln!(out, "C")?,
            Op::Count => writeln!(out, "G")?,
            Op::Lookup {
                key,
                num,
                all_terms_required,
                do_highlight,
                contexts,
            } => {
                writeln!(
                    out,
                    "L\t{key}\t{num}\t{all_terms_required}\t{do_highlight}\t{}",
                    write_context_spec(contexts)
                )?;
            }
        }
    }
    Ok(())
}

/// Emits a whole script.
fn print_script(cases: &[Case]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for case in cases {
        write_case(&mut out, case)?;
    }
    out.flush()
}

/// A `B` operation from `(text, weight)` pairs, with no payload or contexts.
fn build(entries: &[(&str, i64)]) -> Op {
    Op::Build(
        entries
            .iter()
            .map(|(text, weight)| Entry {
                text: (*text).to_string(),
                weight: *weight,
                payload: None,
                contexts: None,
            })
            .collect(),
    )
}

/// An `L` operation with no contexts.
fn lookup(key: &str, num: usize, all_terms_required: bool, do_highlight: bool) -> Op {
    Op::Lookup {
        key: key.to_string(),
        num,
        all_terms_required,
        do_highlight,
        contexts: None,
    }
}

/// A `L` operation with a context spec.
fn lookup_ctx(
    key: &str,
    num: usize,
    all_terms_required: bool,
    do_highlight: bool,
    contexts: Vec<(&str, Occur)>,
) -> Op {
    Op::Lookup {
        key: key.to_string(),
        num,
        all_terms_required,
        do_highlight,
        contexts: Some(
            contexts
                .into_iter()
                .map(|(name, occur)| (name.to_string(), occur))
                .collect(),
        ),
    }
}

/// A header-only case builder.
fn case(analyzer: &str, min_prefix_chars: usize, ops: Vec<Op>) -> Case {
    Case {
        kind: Kind::Infix,
        analyzer: analyzer.to_string(),
        min_prefix_chars,
        all_terms_required: true,
        highlight: true,
        commit_on_build: true,
        close_on_build: true,
        blender_type: BlenderType::PositionLinear,
        num_factor: 10,
        exponent: 2.0,
        ops,
    }
}

/// A blended case builder.
fn blended_case(
    blender_type: BlenderType,
    num_factor: usize,
    exponent: Option<f64>,
    ops: Vec<Op>,
) -> Case {
    Case {
        kind: Kind::Blended,
        blender_type,
        num_factor,
        exponent: exponent.unwrap_or(2.0),
        ..case("simple", 4, ops)
    }
}

/// The hand-written cases: infix matching, prefixes, trailing whitespace,
/// contexts, payloads, add/update/refresh and non-ASCII text.
fn fixed_cases() -> Vec<Case> {
    let dictionary: Vec<(&str, i64)> = vec![
        ("the cat in the hat", 1),
        ("the cat", 2),
        ("cat", 3),
        ("catalog", 4),
        ("cathode", 5),
        ("a dog and a cat", 6),
    ];
    let mut cases = Vec::new();

    // Whole-word, prefix and trailing-whitespace behaviour.
    cases.push(case(
        "simple",
        4,
        vec![
            build(&dictionary),
            Op::Count,
            lookup("cat", 10, true, true),
            lookup("the cat", 10, true, true),
            lookup("cat ", 10, true, true),
            lookup("ca", 10, true, true),
            lookup("cata", 10, true, true),
            lookup("catalog", 10, true, true),
            lookup("cat in", 10, true, true),
            lookup("dog", 10, true, true),
            lookup("bird", 10, true, true),
            lookup("", 10, true, true),
        ],
    ));

    // minPrefixChars = 0 turns off the textgrams field entirely.
    cases.push(case(
        "simple",
        0,
        vec![
            build(&dictionary),
            Op::Count,
            lookup("cat", 10, true, true),
            lookup("ca", 10, true, true),
            lookup("cata", 10, true, true),
        ],
    ));

    // A minimal prefix length makes even one character a prefix query.
    cases.push(case(
        "simple",
        1,
        vec![
            build(&dictionary),
            lookup("c", 10, true, true),
            lookup("ca", 10, true, true),
            lookup("cat", 10, true, true),
        ],
    ));

    // allTermsRequired = false: any term may match.
    let mut any = case(
        "simple",
        4,
        vec![build(&dictionary), lookup("cat dog", 10, false, true)],
    );
    any.all_terms_required = false;
    cases.push(any);

    // Highlighting off.
    let mut plain = case(
        "simple",
        4,
        vec![build(&dictionary), lookup("cat", 10, true, false)],
    );
    plain.highlight = false;
    cases.push(plain);

    cases
}

/// Cases with contexts and payloads.
fn context_cases() -> Vec<Case> {
    let entry = |text: &str, weight: i64, payload: &str, contexts: &[&str]| Entry {
        text: text.to_string(),
        weight,
        payload: if payload == "-" {
            None
        } else {
            Some(payload.as_bytes().to_vec())
        },
        contexts: if contexts == ["-"] {
            None
        } else {
            Some(contexts.iter().map(|c| (*c).to_string()).collect())
        },
    };
    let mut cases = Vec::new();

    let entries = vec![
        entry("apple", 5, "61", &["fruit", "red"]),
        entry("apricot", 3, "62", &["fruit", "orange"]),
        entry("banana", 7, "-", &["fruit", "yellow"]),
        entry("cherry", 2, "63", &["fruit", "red"]),
        entry("carrot", 4, "-", &["vegetable", "orange"]),
    ];
    cases.push(case(
        "simple",
        4,
        vec![
            Op::Build(entries.clone()),
            Op::Count,
            lookup("a", 10, true, true),
            lookup_ctx("a", 10, true, true, vec![("fruit", Occur::Should)]),
            lookup_ctx("a", 10, true, true, vec![("red", Occur::Should)]),
            lookup_ctx(
                "a",
                10,
                true,
                true,
                vec![("fruit", Occur::Should), ("red", Occur::Should)],
            ),
            lookup_ctx("a", 10, true, true, vec![("red", Occur::Must)]),
            lookup_ctx("a", 10, true, true, vec![("red", Occur::MustNot)]),
            lookup_ctx("a", 10, true, true, vec![("fruit", Occur::Filter)]),
            lookup_ctx(
                "a",
                10,
                true,
                true,
                vec![("fruit", Occur::Must), ("red", Occur::MustNot)],
            ),
            lookup_ctx("", 10, true, true, vec![("red", Occur::MustNot)]),
            lookup_ctx("c", 10, false, true, vec![("fruit", Occur::Should)]),
            lookup_ctx("a", 10, false, true, vec![("red", Occur::MustNot)]),
        ],
    ));

    // No payloads anywhere: payloads render as null; a lookup still works.
    let no_payloads: Vec<Entry> = entries
        .iter()
        .map(|entry| Entry {
            payload: None,
            ..entry.clone()
        })
        .collect();
    cases.push(case(
        "simple",
        4,
        vec![
            Op::Build(no_payloads),
            lookup("a", 10, true, true),
            lookup_ctx("a", 10, true, true, vec![("fruit", Occur::Should)]),
        ],
    ));

    cases
}

/// Cases exercising add/update/refresh on a live writer.
fn live_cases() -> Vec<Case> {
    let entry = |text: &str, weight: i64, payload: &str| Entry {
        text: text.to_string(),
        weight,
        payload: if payload == "-" {
            None
        } else {
            Some(payload.as_bytes().to_vec())
        },
        contexts: None,
    };
    let mut cases = Vec::new();

    let mut add = case(
        "simple",
        4,
        vec![
            Op::Build(vec![entry("alpha", 1, "-"), entry("alphabet", 2, "-")]),
            Op::Add(entry("alphanumeric", 9, "-")),
            Op::Count,
            lookup("al", 10, true, true),
            Op::Refresh,
            lookup("al", 10, true, true),
            Op::Add(entry("alto", 3, "-")),
            Op::Refresh,
            Op::Count,
            lookup("al", 10, true, true),
        ],
    );
    add.close_on_build = false;
    cases.push(add);

    let mut update = case(
        "simple",
        4,
        vec![
            Op::Build(vec![entry("alpha", 1, "-"), entry("alphabet", 2, "-")]),
            Op::Update(entry("alpha", 20, "-")),
            Op::Refresh,
            lookup("al", 10, true, true),
            Op::Update(entry("alphabet", 30, "-")),
            Op::Refresh,
            lookup("al", 10, true, true),
        ],
    );
    update.close_on_build = false;
    cases.push(update);

    cases
}

/// Cases mixing analyzers, including one whose analyzer drops stop words.
fn analyzer_cases() -> Vec<Case> {
    let dictionary: Vec<(&str, i64)> = vec![
        ("the cat sat", 1),
        ("a cat nap", 2),
        ("cats and dogs", 3),
        ("the dog", 4),
    ];
    // StandardAnalyzer's default stop word set is empty, so "the" is kept and
    // "the cat" requires both tokens.
    vec![
        case(
            "whitespace",
            4,
            vec![
                build(&dictionary),
                lookup("cat", 10, true, true),
                lookup("the cat", 10, true, true),
                lookup("the", 10, true, true),
                lookup("cat ", 10, true, true),
            ],
        ),
        case(
            "standard",
            4,
            vec![
                build(&dictionary),
                lookup("the cat", 10, true, true),
                lookup("cat", 10, true, true),
                lookup("cats", 10, true, true),
                lookup("cat ", 10, true, true),
            ],
        ),
    ]
}

/// A case with non-ASCII text, to check highlighting offsets.
fn unicode_cases() -> Vec<Case> {
    let dictionary: Vec<(&str, i64)> = vec![
        ("café au lait", 1),
        ("café noir", 2),
        ("thé vert", 3),
        ("naïve cat", 4),
    ];
    vec![case(
        "simple",
        4,
        vec![
            build(&dictionary),
            lookup("café", 10, true, true),
            lookup("caf", 10, true, true),
            lookup("thé", 10, true, true),
            lookup("naïve", 10, true, true),
            lookup("na", 10, true, true),
        ],
    )]
}

/// The dictionary the blended cases blend by position.
const BLENDED_DICTIONARY: &[(&str, i64)] = &[
    ("a jar of instant coffee", 1),
    ("instant coffee", 2),
    ("instant noodles", 3),
    ("coffee instant", 4),
    ("instant", 5),
];

/// Cases for the blended suggester: each blender type, the over-fetch factor,
/// the weight quirks and the payload/context handling.
fn blended_cases() -> Vec<Case> {
    let entry = |text: &str, weight: i64, payload: &str, contexts: &[&str]| Entry {
        text: text.to_string(),
        weight,
        payload: if payload == "-" {
            None
        } else {
            Some(payload.as_bytes().to_vec())
        },
        contexts: if contexts == ["-"] {
            None
        } else {
            Some(contexts.iter().map(|c| (*c).to_string()).collect())
        },
    };
    let mut cases = Vec::new();

    // A weight below ten is multiplied by ten, so the ranking is by weight for
    // suggestions that start with the key and by weight times the position
    // coefficient for the rest.
    for blender_type in [
        BlenderType::PositionLinear,
        BlenderType::PositionReciprocal,
        BlenderType::PositionExponentialReciprocal,
        BlenderType::Custom,
    ] {
        cases.push(blended_case(
            blender_type,
            10,
            None,
            vec![
                build(BLENDED_DICTIONARY),
                Op::Count,
                lookup("instant", 10, true, true),
                lookup("instant", 3, true, true),
                lookup("coffee", 10, true, true),
            ],
        ));
    }

    // The exponent only matters for the exponential blender.
    cases.push(blended_case(
        BlenderType::PositionExponentialReciprocal,
        10,
        Some(1.5),
        vec![build(BLENDED_DICTIONARY), lookup("instant", 10, true, true)],
    ));

    // The over-fetch factor: fewer candidates come back than were searched.
    cases.push(blended_case(
        BlenderType::PositionLinear,
        1,
        None,
        vec![build(BLENDED_DICTIONARY), lookup("instant", 3, true, true)],
    ));
    cases.push(blended_case(
        BlenderType::PositionLinear,
        3,
        None,
        vec![build(BLENDED_DICTIONARY), lookup("instant", 3, true, true)],
    ));

    // A zero weight is lifted to one before the blend.
    cases.push(blended_case(
        BlenderType::PositionLinear,
        10,
        None,
        vec![
            build(&[
                ("instant", 0),
                ("instant coffee", 2),
                ("a jar of instant coffee", 1),
            ]),
            lookup("instant", 10, true, true),
        ],
    ));

    // Payloads survive the blend; contexts do not.
    let with_meta = vec![
        entry("instant", 5, "aa", &["drink"]),
        entry("instant coffee", 2, "bb", &["drink"]),
        entry("coffee instant", 4, "cc", &["food"]),
    ];
    cases.push(blended_case(
        BlenderType::PositionLinear,
        10,
        None,
        vec![
            Op::Build(with_meta),
            lookup("instant", 10, true, true),
            lookup_ctx("instant", 10, true, true, vec![("drink", Occur::Should)]),
        ],
    ));

    // Highlighting off, and a prefix that matches several positions.
    cases.push(blended_case(
        BlenderType::PositionLinear,
        10,
        None,
        vec![
            build(BLENDED_DICTIONARY),
            lookup("inst", 10, true, false),
            lookup("inst", 10, true, true),
            lookup("of", 10, true, true),
        ],
    ));

    cases
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let all_cases = || {
        let mut cases = fixed_cases();
        cases.extend(context_cases());
        cases.extend(live_cases());
        cases.extend(analyzer_cases());
        cases.extend(unicode_cases());
        cases.extend(blended_cases());
        cases
    };
    match args.first().map(String::as_str) {
        Some("--generate") => print_script(&all_cases())?,
        Some("--case") => {
            let index: usize = args[1].parse()?;
            let cases = all_cases();
            print_script(&cases[index - 1..index])?;
        }
        Some(path) => {
            let text = fs::read_to_string(path)?;
            let cases = parse_script(&text)?;
            let stdout = io::stdout();
            let mut out = io::BufWriter::new(stdout.lock());
            for (index, case) in cases.iter().enumerate() {
                writeln!(out, "case {index}")?;
                match run_case(case) {
                    Ok(lines) => {
                        for line in lines {
                            writeln!(out, "{line}")?;
                        }
                    }
                    Err(error) => writeln!(out, "ERR {error}")?,
                }
            }
            out.flush()?;
        }
        _ => {
            eprintln!("usage: infix_oracle --generate | --case <n> | <script>");
        }
    }
    Ok(())
}
