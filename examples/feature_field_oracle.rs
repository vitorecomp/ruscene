//! Diffs ruscene's feature fields against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! Float arguments travel as the lowercase hex of their IEEE-754 bits so both
//! sides see the same value. A `feature` line adds one feature to the current
//! document (`feature <field> <name> <valuebits>`); a `query` line is answered
//! against every document added so far:
//!
//! ```text
//! query linear          <field> <name> <weight>
//! query log             <field> <name> <weight> <scaling>
//! query saturation      <field> <name> <weight> <pivot>
//! query saturationauto  <field> <name>
//! query sigmoid         <field> <name> <weight> <pivot> <exponent>
//! ```
//!
//! Answers are `doc:scorebits` pairs, comma-joined and ascending by document.
//! Because the logarithmic and sigmoid functions go through a libm, whose last
//! place can differ from the JVM's, the comparison allows a small number of
//! units in the last place and reports how many answers were exact.

use std::io::{self, Read, Write};

use ruscene::document::Document;
use ruscene::document::feature_field;
use ruscene::error::{Error, Result};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;
use ruscene::util::numeric::float_to_sortable_int;

/// The field every feature is stored in.
const FIELD: &str = "features";

/// The features each document carries: a pagerank and/or a quality. One
/// document carries none at all, so the field is absent from it.
fn documents() -> Vec<Vec<(&'static str, f32)>> {
    vec![
        vec![("pagerank", 1.0), ("quality", 10.0)],
        vec![("pagerank", 2.0)],
        vec![("pagerank", 3.0), ("quality", 1.0)],
        vec![],
        vec![("pagerank", 100.0)],
        vec![("quality", 0.5)],
    ]
}

/// The queries to run, as `query` lines without the leading `query `.
fn queries() -> Vec<String> {
    let bits = |value: f32| format!("{:08x}", value.to_bits());
    vec![
        format!("linear\t{FIELD}\tpagerank\t{}", bits(1.0)),
        format!("linear\t{FIELD}\tpagerank\t{}", bits(2.5)),
        format!("linear\t{FIELD}\tquality\t{}", bits(1.0)),
        format!("log\t{FIELD}\tpagerank\t{}\t{}", bits(1.0), bits(1.0)),
        format!("log\t{FIELD}\tpagerank\t{}\t{}", bits(3.0), bits(10.0)),
        format!(
            "saturation\t{FIELD}\tpagerank\t{}\t{}",
            bits(1.0),
            bits(2.0)
        ),
        format!(
            "saturation\t{FIELD}\tpagerank\t{}\t{}",
            bits(4.0),
            bits(10.0)
        ),
        format!("saturationauto\t{FIELD}\tpagerank"),
        format!("saturationauto\t{FIELD}\tquality"),
        format!(
            "sigmoid\t{FIELD}\tpagerank\t{}\t{}\t{}",
            bits(1.0),
            bits(2.0),
            bits(2.0)
        ),
        format!(
            "sigmoid\t{FIELD}\tpagerank\t{}\t{}\t{}",
            bits(2.0),
            bits(10.0),
            bits(0.5)
        ),
    ]
}

/// The script both implementations are run over.
fn script() -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for document in documents() {
        lines.push("doc".to_string());
        for (name, value) in document {
            lines.push(format!("feature\t{FIELD}\t{name}\t{:08x}", value.to_bits()));
        }
    }
    for query in queries() {
        lines.push(format!("query\t{query}"));
    }
    lines
}

/// Parses the hex of a float's bits.
fn parse_bits(text: &str) -> Result<f32> {
    let bits = u32::from_str_radix(text, 16)
        .map_err(|error| Error::illegal_argument(format!("bad float bits \"{text}\": {error}")))?;
    Ok(f32::from_bits(bits))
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
            "feature" => {
                let field =
                    feature_field::feature_field(parts[1], parts[2], parse_bits(parts[3])?)?;
                document
                    .as_mut()
                    .ok_or_else(|| Error::illegal_argument("feature before doc"))?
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

/// Answers one query against an already built index.
fn answer(directory: &RamDirectory, parts: &[&str]) -> Result<String> {
    let bits = parse_bits;
    let query: Box<dyn Query> = match parts[1] {
        "linear" => feature_field::new_linear_query(parts[2], parts[3], bits(parts[4])?)?,
        "log" => {
            feature_field::new_log_query(parts[2], parts[3], bits(parts[4])?, bits(parts[5])?)?
        }
        "saturation" => feature_field::new_saturation_query(
            parts[2],
            parts[3],
            bits(parts[4])?,
            bits(parts[5])?,
        )?,
        "saturationauto" => feature_field::new_saturation_query_default(parts[2], parts[3]),
        "sigmoid" => feature_field::new_sigmoid_query(
            parts[2],
            parts[3],
            bits(parts[4])?,
            bits(parts[5])?,
            bits(parts[6])?,
        )?,
        other => return Err(Error::illegal_argument(format!("unknown query {other}"))),
    };
    let reader = IndexReader::open(Box::new(directory.clone()))?;
    let mut hits = query.matches(&IndexSearcher::new(reader))?;
    hits.sort_unstable_by_key(|&(doc, _)| doc);
    Ok(hits
        .into_iter()
        .map(|(doc, score)| format!("{doc}:{:08x}", score.to_bits()))
        .collect::<Vec<_>>()
        .join(","))
}

/// The distance in units in the last place between two floats.
fn ulps(a: f32, b: f32) -> i64 {
    (i64::from(float_to_sortable_int(a)) - i64::from(float_to_sortable_int(b))).abs()
}

fn other(error: io::Error) -> Error {
    Error::Other(error.to_string())
}

/// Compares ruscene's answers against the Java oracle's.
///
/// The document sets must agree exactly; a score may differ by a few units in
/// the last place where a libm is involved.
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
    let mut exact = 0_usize;
    let mut ulp_only = 0_usize;
    let mut worst = 0_i64;
    let mut mismatches: Vec<String> = Vec::new();
    for (line, java_line) in cases.lines().zip(java.lines()) {
        if !line.starts_with("query") {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let ours = answer(&directory, &parts).unwrap_or_else(|_| "<error>".to_string());
        let theirs = java_line
            .rsplit_once(" => ")
            .map(|(_, result)| result.to_string())
            .unwrap_or_default();
        total += 1;
        match compare_scores(&ours, &theirs) {
            Ok(0) => exact += 1,
            Ok(distance) => {
                ulp_only += 1;
                worst = worst.max(distance);
            }
            Err(detail) => mismatches.push(format!(
                "{line}\n  ours:   {ours}\n  theirs: {theirs}\n  {detail}"
            )),
        }
    }

    if mismatches.is_empty() {
        println!("identical ({total} queries, {exact} exact, {ulp_only} within {worst} ulp)");
        Ok(())
    } else {
        println!("DIFFERS on {} queries", mismatches.len());
        for mismatch in mismatches.iter().take(40) {
            println!("{mismatch}");
        }
        Err(Error::Other("oracle mismatch".to_string()))
    }
}

/// Compares two `doc:bits` answers, returning the worst ULP distance.
fn compare_scores(ours: &str, theirs: &str) -> Result<i64> {
    if ours == theirs {
        return Ok(0);
    }
    let parse = |text: &str| -> Result<Vec<(u32, u32)>> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        text.split(',')
            .map(|pair| {
                let (doc, bits) = pair
                    .split_once(':')
                    .ok_or_else(|| Error::illegal_argument(format!("bad answer {pair}")))?;
                Ok((
                    doc.parse::<u32>()
                        .map_err(|error| Error::illegal_argument(error.to_string()))?,
                    u32::from_str_radix(bits, 16)
                        .map_err(|error| Error::illegal_argument(error.to_string()))?,
                ))
            })
            .collect()
    };
    let ours = parse(ours)?;
    let theirs = parse(theirs)?;
    if ours.len() != theirs.len() {
        return Err(Error::illegal_argument(format!(
            "different document counts: {} vs {}",
            ours.len(),
            theirs.len()
        )));
    }
    let mut worst = 0_i64;
    for ((our_doc, our_bits), (their_doc, their_bits)) in ours.iter().zip(&theirs) {
        if our_doc != their_doc {
            return Err(Error::illegal_argument(format!(
                "different documents: {our_doc} vs {their_doc}"
            )));
        }
        let distance = ulps(f32::from_bits(*our_bits), f32::from_bits(*their_bits));
        // A libm divides the logarithmic and sigmoid answers from the JVM's by
        // a few units in the last place; anything larger is a real difference.
        if distance > 64 {
            return Err(Error::illegal_argument(format!(
                "score {our_bits:08x} vs {their_bits:08x} differ by {distance} ulp"
            )));
        }
        worst = worst.max(distance);
    }
    Ok(worst)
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
            "usage: feature_field_oracle --generate | --compare <cases> <java>",
        )),
    }
}
