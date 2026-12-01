//! Diffs ruscene's doc-values queries against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! A `field` line adds one value to the current document; the queries are
//! answered against every document added so far. An `i64` value is decimal, a
//! term is written as-is, and `*` in a sorted range is an unbounded end:
//!
//! ```text
//! field <field> numeric <value>
//! field <field> sorted_numeric <value>
//! field <field> sorted <term>
//! field <field> sorted_set <term>
//! query <field> numeric_range <lower> <upper>
//! query <field> numeric_exact <value>
//! query <field> numeric_set <v1> [<v2> ...]
//! query <field> sorted_range <lowerIncl> <lower> <upperIncl> <upper>
//! query <field> sorted_exact <term>
//! query <field> sorted_set <t1> [<t2> ...]
//! ```
//!
//! A query answers with its matching document ids, ascending.

use std::io::{self, Read, Write};

use ruscene::document::doc_values_query;
use ruscene::document::{Document, Field};
use ruscene::error::{Error, Result};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The script both implementations are run over.
///
/// Every document that holds nothing at all is there to exercise the missing
/// value: a doc-values query must not match it, and the `0` the first document
/// stores for `n` is exactly the value an untracked presence bit would confuse
/// it with.
fn script() -> Vec<String> {
    let lines = [
        // n: a single numeric doc value, including a real zero.
        "doc",
        "field\tn\tnumeric\t0",
        "doc",
        "field\tn\tnumeric\t5",
        // A document with no field at all.
        "doc",
        "doc",
        "field\tn\tnumeric\t-3",
        // sn: a multi-valued numeric column.
        "doc",
        "field\tsn\tsorted_numeric\t1",
        "field\tsn\tsorted_numeric\t10",
        "field\tsn\tsorted_numeric\t100",
        "doc",
        "field\tsn\tsorted_numeric\t50",
        "doc",
        "doc",
        "field\tsn\tsorted_numeric\t-1",
        // s: a single sorted term.
        "doc",
        "field\ts\tsorted\tapple",
        "doc",
        "field\ts\tsorted\tmango",
        "doc",
        "doc",
        "field\ts\tsorted\tzebra",
        // ss: a multi-valued sorted set.
        "doc",
        "field\tss\tsorted_set\tgreen",
        "field\tss\tsorted_set\tred",
        "doc",
        "field\tss\tsorted_set\tblue",
        "doc",
        "doc",
        "field\tss\tsorted_set\tyellow",
        // The queries.
        "query\tn\tnumeric_range\t0\t0",
        "query\tn\tnumeric_range\t-10\t10",
        "query\tn\tnumeric_range\t6\t4",
        "query\tn\tnumeric_range\t-9223372036854775808\t9223372036854775807",
        "query\tn\tnumeric_exact\t5",
        "query\tn\tnumeric_set\t0\t5",
        "query\tsn\tnumeric_range\t1\t50",
        "query\tsn\tnumeric_range\t2\t20",
        "query\tsn\tnumeric_range\t101\t200",
        "query\tsn\tnumeric_set\t100\t-1",
        "query\ts\tsorted_range\ttrue\tapple\ttrue\tmango",
        "query\ts\tsorted_range\ttrue\tapple\tfalse\tmango",
        "query\ts\tsorted_range\tfalse\tapple\ttrue\tzebra",
        "query\ts\tsorted_range\ttrue\t*\ttrue\t*",
        "query\ts\tsorted_exact\tmango",
        "query\ts\tsorted_set\tapple\tzebra",
        "query\tss\tsorted_range\ttrue\tblue\ttrue\tred",
        "query\tss\tsorted_set\tblue\tyellow",
        "query\tss\tsorted_exact\tred",
    ];
    lines.iter().map(|line| (*line).to_string()).collect()
}

/// Adds one script `field` line's value to a document.
fn add_field(document: &mut Document, parts: &[&str]) -> Result<()> {
    let field = parts[1];
    match parts[2] {
        "numeric" => document.add(Field::numeric(field, parse_i64(parts[3])?)),
        "sorted_numeric" => document.add(Field::sorted_numeric(field, parse_i64(parts[3])?)),
        "sorted" => document.add(Field::sorted(field, parts[3])),
        "sorted_set" => document.add(Field::sorted_set(field, parts[3])),
        other => {
            return Err(Error::illegal_argument(format!(
                "unknown field kind {other}"
            )));
        }
    }
    Ok(())
}

/// Reads an `i64`.
fn parse_i64(text: &str) -> Result<i64> {
    text.parse()
        .map_err(|error| Error::illegal_argument(format!("bad long {text}: {error}")))
}

/// Reads a boolean.
fn parse_bool(text: &str) -> Result<bool> {
    text.parse()
        .map_err(|error| Error::illegal_argument(format!("bad boolean {text}: {error}")))
}

/// Reads an optional term bound, where `*` is unbounded.
fn bound(text: &str) -> Option<String> {
    if text == "*" {
        None
    } else {
        Some(text.to_string())
    }
}

/// Builds one query from its script line.
fn query(parts: &[&str]) -> Result<Box<dyn Query>> {
    let field = parts[1];
    match parts[2] {
        "numeric_range" => Ok(doc_values_query::numeric_slow_range_query(
            field,
            parse_i64(parts[3])?,
            parse_i64(parts[4])?,
        )),
        "numeric_exact" => Ok(doc_values_query::numeric_slow_exact_query(
            field,
            parse_i64(parts[3])?,
        )),
        "numeric_set" => Ok(doc_values_query::numeric_slow_set_query(
            field,
            parts[3..]
                .iter()
                .map(|text| parse_i64(text))
                .collect::<Result<Vec<i64>>>()?,
        )),
        "sorted_range" => Ok(doc_values_query::sorted_set_slow_range_query(
            field,
            bound(parts[4]),
            bound(parts[6]),
            parse_bool(parts[3])?,
            parse_bool(parts[5])?,
        )),
        "sorted_exact" => Ok(doc_values_query::sorted_set_slow_exact_query(
            field, parts[3],
        )),
        "sorted_set" => Ok(doc_values_query::sorted_set_slow_set_query(
            field,
            parts[3..].to_vec(),
        )),
        other => Err(Error::illegal_argument(format!(
            "unknown query kind {other}"
        ))),
    }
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
                add_field(
                    document
                        .as_mut()
                        .ok_or_else(|| Error::illegal_argument("field before doc"))?,
                    &parts,
                )?;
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
            "usage: doc_values_query_oracle --generate | --compare <cases> <java>",
        )),
    }
}
