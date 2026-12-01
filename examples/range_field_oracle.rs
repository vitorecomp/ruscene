//! Diffs ruscene's range fields against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! A `doc` line starts a document, a `field` line adds one range field to it
//! (`field <name> <type> <min csv> <max csv>`), and a `query` line is answered
//! against every document added so far
//! (`query <relation> <name> <type> <min csv> <max csv>`). Answers are
//! comma-joined document ids.

use std::io::{self, Read, Write};

use ruscene::document::{Document, Field};
use ruscene::document::{double_range, float_range, int_range, long_range};
use ruscene::error::{Error, Result};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The four relations, in the order the script exercises them.
const RELATIONS: [&str; 4] = ["intersects", "within", "contains", "crosses"];

/// One field group: a field name, its type token, and the ranges to index.
struct Group {
    name: &'static str,
    kind: &'static str,
    ranges: Vec<(Vec<&'static str>, Vec<&'static str>)>,
    queries: Vec<(Vec<&'static str>, Vec<&'static str>)>,
}

/// One-dimensional ranges reused across every numeric type.
fn one_dimensional(name: &'static str, kind: &'static str) -> Group {
    let values = [
        ("1", "3"),
        ("1", "5"),
        ("7", "8"),
        ("5", "10"),
        ("1", "20"),
        ("10", "20"),
        ("11", "20"),
    ];
    let ranges = values.iter().map(|(a, b)| (vec![*a], vec![*b])).collect();
    let asked = [
        ("5", "10"),
        ("1", "3"),
        ("7", "8"),
        ("1", "20"),
        ("10", "20"),
        ("5", "5"),
        ("0", "100"),
    ];
    let queries = asked.iter().map(|(a, b)| (vec![*a], vec![*b])).collect();
    Group {
        name,
        kind,
        ranges,
        queries,
    }
}

/// Two-dimensional boxes for the int and float types.
fn two_dimensional(name: &'static str, kind: &'static str) -> Group {
    let values = [
        (vec!["1", "1"], vec!["3", "3"]),
        (vec!["0", "0"], vec!["10", "10"]),
        (vec!["1", "2"], vec!["2", "3"]),
        (vec!["5", "5"], vec!["5", "5"]),
    ];
    let asked = [
        (vec!["1", "1"], vec!["3", "3"]),
        (vec!["0", "0"], vec!["5", "5"]),
        (vec!["2", "2"], vec!["4", "4"]),
        (vec!["-2", "-2"], vec!["2", "2"]),
    ];
    Group {
        name,
        kind,
        ranges: values.into_iter().collect(),
        queries: asked.into_iter().collect(),
    }
}

/// Four-dimensional ranges, the most a range field supports.
fn four_dimensional(name: &'static str, kind: &'static str) -> Group {
    let values = [
        (vec!["1", "1", "1", "1"], vec!["2", "2", "2", "2"]),
        (vec!["0", "0", "0", "0"], vec!["3", "3", "3", "3"]),
    ];
    let asked = [
        (vec!["1", "1", "1", "1"], vec!["2", "2", "2", "2"]),
        (vec!["0", "0", "0", "0"], vec!["1", "1", "1", "1"]),
        (vec!["1", "1", "1", "1"], vec!["3", "3", "3", "3"]),
    ];
    Group {
        name,
        kind,
        ranges: values.into_iter().collect(),
        queries: asked.into_iter().collect(),
    }
}

/// The script both implementations are run over.
fn script() -> Vec<String> {
    let groups = [
        one_dimensional("ri1", "i"),
        one_dimensional("rl1", "l"),
        one_dimensional("rf1", "f"),
        one_dimensional("rd1", "d"),
        two_dimensional("ri2", "i"),
        two_dimensional("rf2", "f"),
        four_dimensional("ri4", "i"),
        four_dimensional("rd4", "d"),
    ];

    let mut lines: Vec<String> = Vec::new();
    for group in &groups {
        for (min, max) in &group.ranges {
            lines.push("doc".to_string());
            lines.push(format!(
                "field\t{}\t{}\t{}\t{}",
                group.name,
                group.kind,
                min.join(","),
                max.join(",")
            ));
        }
        for relation in RELATIONS {
            for (min, max) in &group.queries {
                lines.push(format!(
                    "query\t{relation}\t{}\t{}\t{}\t{}",
                    group.name,
                    group.kind,
                    min.join(","),
                    max.join(",")
                ));
            }
        }
    }
    lines
}

/// Replays the script, keeping an index of the documents added so far.
#[derive(Default)]
struct Session {
    docs: Vec<Document>,
    current: Option<usize>,
}

impl Session {
    fn run(&mut self, parts: &[&str]) -> Result<String> {
        match parts[0] {
            "doc" => {
                self.docs.push(Document::new());
                self.current = Some(self.docs.len() - 1);
                Ok(String::new())
            }
            "field" => self.add_field(parts),
            "query" => self.query(parts),
            other => Err(Error::illegal_argument(format!("unknown command {other}"))),
        }
    }

    fn add_field(&mut self, parts: &[&str]) -> Result<String> {
        let Some(index) = self.current else {
            return Err(Error::illegal_argument("field before doc"));
        };
        let field = range_field(parts[1], parts[2], parts[3], parts[4])?;
        self.docs[index].add(field);
        Ok(String::new())
    }

    fn query(&mut self, parts: &[&str]) -> Result<String> {
        let query = relation_query(parts[1], parts[2], parts[3], parts[4], parts[5])?;
        let mut hits: Vec<i32> = query
            .matches(&IndexSearcher::new(self.reader()?))?
            .into_iter()
            .map(|(doc, _)| doc)
            .collect();
        hits.sort_unstable();
        Ok(hits
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(","))
    }

    fn reader(&self) -> Result<IndexReader> {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        for document in &self.docs {
            writer.add_document(document.clone())?;
        }
        writer.commit()?;
        writer.close()?;
        IndexReader::open(Box::new(directory))
    }
}

/// A range field for one line of the script, dispatching on the type token.
fn range_field(name: &str, kind: &str, min: &str, max: &str) -> Result<Field> {
    let field = match kind {
        "i" => int_range::point_indexable_fields(name, &integers(min)?, &integers(max)?)?,
        "l" => long_range::point_indexable_fields(name, &longs(min)?, &longs(max)?)?,
        "f" => float_range::point_indexable_fields(name, &floats(min)?, &floats(max)?)?,
        "d" => double_range::point_indexable_fields(name, &doubles(min)?, &doubles(max)?)?,
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    };
    field
        .into_iter()
        .next()
        .ok_or_else(|| Error::Other("range field produced no field".to_string()))
}

/// The relational query for one line of the script.
fn relation_query(
    relation: &str,
    name: &str,
    kind: &str,
    min: &str,
    max: &str,
) -> Result<Box<dyn Query>> {
    Ok(match kind {
        "i" => {
            let (min, max) = (integers(min)?, integers(max)?);
            match relation {
                "intersects" => int_range::new_intersects_query(name, &min, &max)?,
                "within" => int_range::new_within_query(name, &min, &max)?,
                "contains" => int_range::new_contains_query(name, &min, &max)?,
                "crosses" => int_range::new_crosses_query(name, &min, &max)?,
                other => return Err(Error::illegal_argument(format!("unknown relation {other}"))),
            }
        }
        "l" => {
            let (min, max) = (longs(min)?, longs(max)?);
            match relation {
                "intersects" => long_range::new_intersects_query(name, &min, &max)?,
                "within" => long_range::new_within_query(name, &min, &max)?,
                "contains" => long_range::new_contains_query(name, &min, &max)?,
                "crosses" => long_range::new_crosses_query(name, &min, &max)?,
                other => return Err(Error::illegal_argument(format!("unknown relation {other}"))),
            }
        }
        "f" => {
            let (min, max) = (floats(min)?, floats(max)?);
            match relation {
                "intersects" => float_range::new_intersects_query(name, &min, &max)?,
                "within" => float_range::new_within_query(name, &min, &max)?,
                "contains" => float_range::new_contains_query(name, &min, &max)?,
                "crosses" => float_range::new_crosses_query(name, &min, &max)?,
                other => return Err(Error::illegal_argument(format!("unknown relation {other}"))),
            }
        }
        "d" => {
            let (min, max) = (doubles(min)?, doubles(max)?);
            match relation {
                "intersects" => double_range::new_intersects_query(name, &min, &max)?,
                "within" => double_range::new_within_query(name, &min, &max)?,
                "contains" => double_range::new_contains_query(name, &min, &max)?,
                "crosses" => double_range::new_crosses_query(name, &min, &max)?,
                other => return Err(Error::illegal_argument(format!("unknown relation {other}"))),
            }
        }
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    })
}

fn integers(text: &str) -> Result<Vec<i32>> {
    text.split(',').map(parse).collect()
}

fn longs(text: &str) -> Result<Vec<i64>> {
    text.split(',').map(parse).collect()
}

fn floats(text: &str) -> Result<Vec<f32>> {
    text.split(',').map(parse).collect()
}

fn doubles(text: &str) -> Result<Vec<f64>> {
    text.split(',').map(parse).collect()
}

fn parse<T: std::str::FromStr>(text: &str) -> Result<T>
where
    T::Err: std::fmt::Display,
{
    text.parse()
        .map_err(|error| Error::illegal_argument(format!("cannot parse \"{text}\": {error}")))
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

    let mut session = Session::default();
    let mut total = 0_usize;
    let mut mismatches: Vec<String> = Vec::new();
    for (line, java_line) in cases.lines().zip(java.lines()) {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let ours = session
            .run(&parts)
            .unwrap_or_else(|_| "<error>".to_string());
        if parts[0] != "query" {
            continue;
        }
        total += 1;
        let theirs = java_line
            .rsplit_once(" => ")
            .map(|(_, result)| result.to_string())
            .unwrap_or_default();
        if ours != theirs {
            mismatches.push(format!("{line}\n  ours:   {ours}\n  theirs: {theirs}"));
        }
    }

    if mismatches.is_empty() {
        println!("identical ({total} queries)");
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
            "usage: range_field_oracle --generate | --compare <cases> <java>",
        )),
    }
}
