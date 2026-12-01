//! Diffs ruscene's range doc values against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! A `field` line adds one range to the current document; the queries are
//! answered against every document added so far. Each range is `<field> <kind>
//! <min0> <max0> [<min1> <max1> ...]`; an `int` or `long` value is decimal and
//! a `float` or `double` one is the lowercase hex of its IEEE-754 bits, so both
//! sides see the same value:
//!
//! ```text
//! field <field> <kind> <min0> <max0> [<min1> <max1> ...]
//! query <field> <kind> <min0> <max0> [<min1> <max1> ...]
//! ```
//!
//! Every shape gets its own field name: a field's binary doc values must all be
//! the same width, so a one-dimensional int range and a two-dimensional one
//! cannot share a name.
//!
//! A query answers with its matching document ids, ascending.

use std::io::{self, Read, Write};

use ruscene::document::{Document, double_range, float_range, int_range, long_range};
use ruscene::error::{Error, Result};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The field every one-dimensional int range is stored in.
const INT: &str = "span_int";
/// The field every two-dimensional int range is stored in.
const INT2D: &str = "span_int2d";
/// The field every long range is stored in.
const LONG: &str = "span_long";
/// The field every float range is stored in.
const FLOAT: &str = "span_float";
/// The field every double range is stored in.
const DOUBLE: &str = "span_double";

/// A range as its script parts: the field, the kind, then the alternating
/// bounds.
type RangeLine = Vec<String>;

/// Renders a list of int bounds.
fn ints(values: &[i32]) -> Vec<String> {
    values.iter().map(i32::to_string).collect()
}

/// Renders a list of long bounds.
fn longs(values: &[i64]) -> Vec<String> {
    values.iter().map(i64::to_string).collect()
}

/// Renders a list of float bounds as the hex of their bits.
fn floats(values: &[f32]) -> Vec<String> {
    values
        .iter()
        .map(|value| format!("{:08x}", value.to_bits()))
        .collect()
}

/// Renders a list of double bounds as the hex of their bits.
fn doubles(values: &[f64]) -> Vec<String> {
    values
        .iter()
        .map(|value| format!("{:016x}", value.to_bits()))
        .collect()
}

/// Interleaves minima and maxima into the script's alternating form, prefixed
/// by the field and the kind.
fn range(field: &str, kind: &str, min: Vec<String>, max: Vec<String>) -> RangeLine {
    let mut line = vec![field.to_string(), kind.to_string()];
    for (low, high) in min.iter().zip(max.iter()) {
        line.push(low.clone());
        line.push(high.clone());
    }
    line
}

/// The ranges each document carries. Documents 1 and 6 carry none, so the
/// missing-field path is exercised, and every field appears in at least one
/// document.
fn documents() -> Vec<Vec<RangeLine>> {
    vec![
        vec![range(INT, "int", ints(&[-10]), ints(&[10]))],
        vec![],
        vec![range(INT, "int", ints(&[5]), ints(&[20]))],
        vec![range(
            LONG,
            "long",
            longs(&[0]),
            longs(&[1_000_000_000_000]),
        )],
        vec![range(FLOAT, "float", floats(&[-1.5]), floats(&[2.25]))],
        vec![range(DOUBLE, "double", doubles(&[0.0]), doubles(&[100.0]))],
        vec![],
        // A two-dimensional range followed by a one-dimensional point, so a
        // document can hold several ranges.
        vec![
            range(INT2D, "int", ints(&[0, 0]), ints(&[10, 10])),
            range(INT, "int", ints(&[7]), ints(&[7])),
        ],
    ]
}

/// The queries to run.
fn queries() -> Vec<RangeLine> {
    vec![
        // One-dimensional int ranges: overlapping, adjacent, disjoint, wide.
        range(INT, "int", ints(&[-5]), ints(&[5])),
        range(INT, "int", ints(&[15]), ints(&[30])),
        range(INT, "int", ints(&[0]), ints(&[7])),
        range(INT, "int", ints(&[i32::MIN]), ints(&[i32::MAX])),
        range(INT, "int", ints(&[100]), ints(&[200])),
        // A point range.
        range(INT, "int", ints(&[7]), ints(&[7])),
        // The two-dimensional field, which the one-dimensional queries cannot
        // see because it is a different field.
        range(INT2D, "int", ints(&[5, 5]), ints(&[6, 6])),
        // The other kinds.
        range(LONG, "long", longs(&[0]), longs(&[500_000_000_000])),
        range(FLOAT, "float", floats(&[0.0]), floats(&[1.0])),
        range(DOUBLE, "double", doubles(&[50.0]), doubles(&[150.0])),
    ]
}

/// The script both implementations are run over.
fn script() -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for document in documents() {
        lines.push("doc".to_string());
        for range in document {
            lines.push(format!("field\t{}", range.join("\t")));
        }
    }
    lines.extend(
        queries()
            .into_iter()
            .map(|range| format!("query\t{}", range.join("\t"))),
    );
    lines
}

/// Parses decimal int bounds.
fn parse_ints(values: &[&str]) -> Result<Vec<i32>> {
    values
        .iter()
        .map(|value| {
            value
                .parse::<i32>()
                .map_err(|error| Error::illegal_argument(format!("bad int \"{value}\": {error}")))
        })
        .collect()
}

/// Parses decimal long bounds.
fn parse_longs(values: &[&str]) -> Result<Vec<i64>> {
    values
        .iter()
        .map(|value| {
            value
                .parse::<i64>()
                .map_err(|error| Error::illegal_argument(format!("bad long \"{value}\": {error}")))
        })
        .collect()
}

/// Parses float bounds from the hex of their bits.
fn parse_floats(values: &[&str]) -> Result<Vec<f32>> {
    values
        .iter()
        .map(|value| {
            u32::from_str_radix(value, 16)
                .map(f32::from_bits)
                .map_err(|error| Error::illegal_argument(format!("bad float \"{value}\": {error}")))
        })
        .collect()
}

/// Parses double bounds from the hex of their bits.
fn parse_doubles(values: &[&str]) -> Result<Vec<f64>> {
    values
        .iter()
        .map(|value| {
            u64::from_str_radix(value, 16)
                .map(f64::from_bits)
                .map_err(|error| {
                    Error::illegal_argument(format!("bad double \"{value}\": {error}"))
                })
        })
        .collect()
}

/// Splits a line's bounds into the minima and maxima it alternates.
fn split_bounds<'a>(parts: &'a [&'a str]) -> Result<(Vec<&'a str>, Vec<&'a str>)> {
    let bounds = &parts[3..];
    if bounds.is_empty() || !bounds.len().is_multiple_of(2) {
        return Err(Error::illegal_argument(
            "a range needs a min and a max per dimension",
        ));
    }
    let min: Vec<&str> = bounds.iter().step_by(2).copied().collect();
    let max: Vec<&str> = bounds.iter().skip(1).step_by(2).copied().collect();
    Ok((min, max))
}

/// Writes the script's documents, then returns the directory.
fn build(script: &[String]) -> Result<RamDirectory> {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let mut document: Option<Document> = None;
    for line in script {
        let parts: Vec<&str> = line.split('\t').collect();
        match parts[0] {
            "doc" => {
                if let Some(document) = document.take() {
                    writer.add_document(document)?;
                }
                document = Some(Document::new());
            }
            "field" => {
                let (min, max) = split_bounds(&parts)?;
                let field = match parts[2] {
                    "int" => int_range::doc_values_field(
                        parts[1],
                        &parse_ints(&min)?,
                        &parse_ints(&max)?,
                    )?,
                    "long" => long_range::doc_values_field(
                        parts[1],
                        &parse_longs(&min)?,
                        &parse_longs(&max)?,
                    )?,
                    "float" => float_range::doc_values_field(
                        parts[1],
                        &parse_floats(&min)?,
                        &parse_floats(&max)?,
                    )?,
                    "double" => double_range::doc_values_field(
                        parts[1],
                        &parse_doubles(&min)?,
                        &parse_doubles(&max)?,
                    )?,
                    other => return Err(Error::illegal_argument(format!("unknown kind {other}"))),
                };
                document
                    .as_mut()
                    .ok_or_else(|| Error::illegal_argument("field before doc"))?
                    .add(field);
            }
            _ => {}
        }
    }
    if let Some(document) = document {
        writer.add_document(document)?;
    }
    writer.commit()?;
    writer.close()?;
    Ok(directory)
}

/// Builds one query from its script line.
fn query(parts: &[&str]) -> Result<Box<dyn Query>> {
    let (min, max) = split_bounds(parts)?;
    match parts[2] {
        "int" => {
            int_range::new_slow_intersects_query(parts[1], &parse_ints(&min)?, &parse_ints(&max)?)
        }
        "long" => long_range::new_slow_intersects_query(
            parts[1],
            &parse_longs(&min)?,
            &parse_longs(&max)?,
        ),
        "float" => float_range::new_slow_intersects_query(
            parts[1],
            &parse_floats(&min)?,
            &parse_floats(&max)?,
        ),
        "double" => double_range::new_slow_intersects_query(
            parts[1],
            &parse_doubles(&min)?,
            &parse_doubles(&max)?,
        ),
        other => Err(Error::illegal_argument(format!("unknown kind {other}"))),
    }
}

/// Answers one script line against an already built index.
fn answer(directory: &RamDirectory, parts: &[&str]) -> Result<String> {
    let reader = IndexReader::open(Box::new(directory.clone()))?;
    let searcher = IndexSearcher::new(reader);
    let query = query(parts)?;
    let mut hits = query.matches(&searcher)?;
    hits.sort_unstable_by_key(|&(doc, _)| doc);
    Ok(hits
        .into_iter()
        .map(|(doc, _)| doc.to_string())
        .collect::<Vec<_>>()
        .join(","))
}

fn other(error: io::Error) -> Error {
    Error::Other(error.to_string())
}

/// Compares ruscene's answers against the Java oracle's, exactly.
fn compare(cases_path: &str, java_path: &str) -> Result<()> {
    let read = |path: &str| -> Result<String> {
        let file = std::fs::File::open(path)
            .map_err(|error| Error::Other(format!("open {path}: {error}")))?;
        let mut text = String::new();
        io::BufReader::new(file)
            .read_to_string(&mut text)
            .map_err(other)?;
        Ok(text)
    };
    let cases = read(cases_path)?;
    let java = read(java_path)?;
    let lines: Vec<String> = cases.lines().map(str::to_string).collect();
    let directory = build(&lines)?;

    let mut total = 0_usize;
    let mut matches = 0_usize;
    let mut errors: Vec<String> = Vec::new();
    let mut mismatches: Vec<String> = Vec::new();
    for (line, java_line) in cases.lines().zip(java.lines()) {
        if !line.starts_with("query") {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let ours = answer(&directory, &parts).unwrap_or_else(|_| "<error>".to_string());
        if !ours.is_empty() && ours != "<error>" {
            matches += 1;
        }
        let theirs = java_line
            .rsplit_once(" => ")
            .map(|(_, result)| result.to_string())
            .unwrap_or_default();
        total += 1;
        if ours == "<error>" || theirs == "<error>" {
            errors.push(format!("{line}\n  ours:   {ours}\n  theirs: {theirs}"));
        }
        if ours != theirs {
            mismatches.push(format!("{line}\n  ours:   {ours}\n  theirs: {theirs}"));
        }
    }

    if !errors.is_empty() {
        println!("ERRORED on {} queries", errors.len());
        for error in errors.iter().take(40) {
            println!("{error}");
        }
        return Err(Error::Other("oracle query errored".to_string()));
    }
    if mismatches.is_empty() {
        // A query set that never matched anything would also be "identical".
        if matches == 0 {
            return Err(Error::Other("no query matched any document".to_string()));
        }
        println!("identical ({total} queries, {matches} non-empty)");
        Ok(())
    } else {
        println!("DIFFERS on {} queries", mismatches.len());
        for mismatch in mismatches.iter().take(40) {
            println!("{mismatch}");
        }
        Err(Error::Other("oracle mismatch".to_string()))
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--generate") => {
            let stdout = io::stdout();
            let mut out = stdout.lock();
            for line in script() {
                writeln!(out, "{line}").map_err(other)?;
            }
            Ok(())
        }
        Some("--compare") => {
            let cases = args
                .get(1)
                .ok_or_else(|| Error::illegal_argument("--compare needs a cases path"))?;
            let java = args
                .get(2)
                .ok_or_else(|| Error::illegal_argument("--compare needs a java path"))?;
            compare(cases, java)
        }
        _ => Err(Error::illegal_argument(
            "usage: range_doc_values_oracle --generate | --compare <cases> <java>",
        )),
    }
}
