//! Diffs ruscene's binary points against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! A `doc` line starts a document; a `field` line adds one binary point field
//! (`field <name> <dimhex>...`); a `query` line is answered against every
//! document added so far:
//!
//! ```text
//! query exact  <name> <hex>
//! query range  <name> <lohex> <hihex>
//! query ranged <name> <lohex,lohex,...> <hihex,hihex,...>
//! query set    <name> <hex> <hex>...
//! ```
//!
//! Answers are comma-joined document ids.

use std::io::{self, Read, Write};

use ruscene::document::binary_point;
use ruscene::document::{Document, Field};
use ruscene::error::{Error, Result};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::IndexSearcher;
use ruscene::store::RamDirectory;

/// A field group: a name, its dimensions' widths, and the points to index.
struct Group {
    name: &'static str,
    /// One indexed point per document, each a list of hex dimensions.
    points: Vec<Vec<&'static str>>,
    /// The queries to run, each already a full `query ...` line without the
    /// leading `query `.
    queries: Vec<String>,
}

/// The script both implementations are run over.
fn script() -> Vec<String> {
    let groups = [
        one_dimension("b1", ["00", "01", "7f", "80", "ff", "f0"]),
        one_dimension("b2", ["0000", "00ff", "7fff", "8000", "ffff", "f0f0"]),
        two_dimensions(),
        three_dimensions(),
    ];

    let mut lines: Vec<String> = Vec::new();
    for group in &groups {
        for point in &group.points {
            lines.push("doc".to_string());
            lines.push(format!("field\t{}\t{}", group.name, point.join("\t")));
        }
        for query in &group.queries {
            lines.push(format!("query\t{query}"));
        }
    }
    lines
}

/// A one-dimensional group over the given values, each a whole packed value.
/// The sixth value is absent from the index, for queries that match nothing.
fn one_dimension(name: &'static str, values: [&'static str; 6]) -> Group {
    let points = values[..5].iter().map(|value| vec![*value]).collect();
    let [v0, v1, v2, v3, v4, absent] = values;
    let queries = vec![
        format!("exact\t{name}\t{v1}"),
        format!("exact\t{name}\t{v0}"),
        format!("exact\t{name}\t{absent}"),
        format!("range\t{name}\t{v1}\t{v3}"),
        format!("range\t{name}\t{v0}\t{v4}"),
        format!("range\t{name}\t{v2}\t{v2}"),
        // 0x7f and 0x80 are adjacent in unsigned byte order but not in signed.
        format!("range\t{name}\t{v2}\t{v3}"),
        // A reversed range matches nothing.
        format!("range\t{name}\t{v4}\t{v0}"),
        format!("set\t{name}\t{v1}\t{v3}\t{v4}"),
        format!("set\t{name}\t{v0}\t{v1}"),
        format!("set\t{name}\t{absent}"),
    ];
    Group {
        name,
        points,
        queries,
    }
}

/// A two-dimensional group, one byte per dimension.
fn two_dimensions() -> Group {
    let points = vec![
        vec!["00", "00"],
        vec!["00", "ff"],
        vec!["ff", "00"],
        vec!["ff", "ff"],
        vec!["80", "80"],
    ];
    let queries = vec![
        "ranged\tb2d\t00,00\tff,ff".to_string(),
        "ranged\tb2d\t00,80\tff,ff".to_string(),
        "ranged\tb2d\t00,ff\t00,ff".to_string(),
        "ranged\tb2d\t80,00\t80,ff".to_string(),
    ];
    Group {
        name: "b2d",
        points,
        queries,
    }
}

/// A three-dimensional group, two bytes per dimension.
fn three_dimensions() -> Group {
    let points = vec![
        vec!["0000", "0000", "0000"],
        vec!["0001", "0002", "0003"],
        vec!["ffff", "ffff", "ffff"],
        vec!["00ff", "00ff", "00ff"],
    ];
    let queries = vec![
        "ranged\tb3\t0000,0000,0000\tffff,ffff,ffff".to_string(),
        "ranged\tb3\t0000,0000,0000\t00ff,00ff,00ff".to_string(),
        "ranged\tb3\t0001,0002,0003\t0001,0002,0003".to_string(),
    ];
    Group {
        name: "b3",
        points,
        queries,
    }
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
        let bytes: Vec<Vec<u8>> = parts[2..]
            .iter()
            .map(|hex| binary_point::decode_hex(hex))
            .collect::<Result<_>>()?;
        let dims: Vec<&[u8]> = bytes.iter().map(Vec::as_slice).collect();
        let field = Field::binary_point(parts[1], &dims)?;
        self.docs[index].add(field);
        Ok(String::new())
    }

    fn query(&mut self, parts: &[&str]) -> Result<String> {
        let query = match parts[1] {
            "exact" => {
                let value = binary_point::decode_hex(parts[3])?;
                binary_point::new_exact_query(parts[2], &value)?
            }
            "range" => {
                let lower = binary_point::decode_hex(parts[3])?;
                let upper = binary_point::decode_hex(parts[4])?;
                binary_point::new_range_query(parts[2], &lower, &upper)?
            }
            "ranged" => {
                let lower = decode_csv(parts[3])?;
                let upper = decode_csv(parts[4])?;
                let lower_refs: Vec<&[u8]> = lower.iter().map(Vec::as_slice).collect();
                let upper_refs: Vec<&[u8]> = upper.iter().map(Vec::as_slice).collect();
                binary_point::new_range_query_dims(parts[2], &lower_refs, &upper_refs)?
            }
            "set" => {
                let values: Vec<Vec<u8>> = parts[3..]
                    .iter()
                    .map(|hex| binary_point::decode_hex(hex))
                    .collect::<Result<_>>()?;
                let refs: Vec<&[u8]> = values.iter().map(Vec::as_slice).collect();
                binary_point::new_set_query(parts[2], &refs)?
            }
            other => return Err(Error::illegal_argument(format!("unknown query {other}"))),
        };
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

/// Decodes a comma-separated list of hex dimensions.
fn decode_csv(text: &str) -> Result<Vec<Vec<u8>>> {
    text.split(',')
        .map(binary_point::decode_hex)
        .collect::<Result<_>>()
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
            "usage: binary_point_oracle --generate | --compare <cases> <java>",
        )),
    }
}
