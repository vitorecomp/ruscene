//! Diffs ruscene's `InetAddressPoint` queries against Lucene's.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//! A hit-set answer is a set of document ids; an encoding answer is lowercase
//! hex of the 16-byte value, so the two implementations never have to agree on
//! how an address prints.
//!
//! The script is line-oriented: a `doc` line starts a document, each `field`
//! line adds one indexed address to the current document, and each `query` line
//! is answered against every document added so far.

use std::io::{self, Read, Write};
use std::net::IpAddr;

use ruscene::document::inet_address_point;
use ruscene::document::{Document, Field};
use ruscene::error::{Error, Result};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The script both implementations are run over.
///
/// The documents cover an IPv4 address, two IPv6 addresses, and one document
/// with several addresses, so a range or set query has to consider every value
/// of a document.
fn script() -> Vec<String> {
    // Documents: 0 an IPv4 address; 1 another IPv4 in the same /24; 2 an IPv6
    // address; 3 two addresses, one of each family.
    let mut lines: Vec<String> = vec![
        "doc".to_string(),
        "field\t1.2.3.4".to_string(),
        "doc".to_string(),
        "field\t1.2.3.200".to_string(),
        "doc".to_string(),
        "field\t2001:db8::1".to_string(),
        "doc".to_string(),
        "field\t10.0.0.1".to_string(),
        "field\t2001:db8::ffff".to_string(),
    ];

    let queries = [
        "query\texact\t1.2.3.4",
        "query\texact\t1.2.3.5",
        "query\texact\t2001:db8::1",
        "query\tprefix\t1.2.3.4\t24",
        "query\tprefix\t1.2.3.4\t32",
        "query\tprefix\t1.2.3.4\t16",
        "query\tprefix\t1.2.3.4\t0",
        "query\tprefix\t2001:db8::1\t32",
        "query\tprefix\t2001:db8::1\t128",
        "query\tprefix\t1.2.3.4\t33",
        "query\tprefix\t2001:db8::1\t129",
        "query\trange\t1.2.3.4\t1.2.3.200",
        "query\trange\t1.2.3.5\t1.2.3.199",
        "query\trange\t10.0.0.0\t10.0.0.255",
        "query\trange\t2001:db8::1\t2001:db8::ffff",
        "query\trange\t::\t::ffff:ffff:ffff",
        "query\tset\t1.2.3.4\t2001:db8::1",
        "query\tset\t1.2.3.4\t1.2.3.4\t10.0.0.1",
        "query\tset\t2001:db8::ffff",
        "query\tencode\t1.2.3.4",
        "query\tencode\t2001:db8::1",
        "query\tencode\t::",
        "query\tnextUp\t1.2.3.4",
        "query\tnextDown\t1.2.3.4",
        "query\tnextUp\t2001:db8::ffff:ffff:ffff:ffff",
        "query\tnextDown\t::1",
        "query\tnextUp\tffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
        "query\tnextDown\t::",
    ];
    for query in queries {
        lines.push(query.to_string());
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
        let address = address(parts, 1)?;
        self.docs[index].add(Field::inet_address_point("address", address));
        Ok(String::new())
    }

    fn query(&mut self, parts: &[&str]) -> Result<String> {
        let query: Box<dyn Query> = match parts[1] {
            "exact" => inet_address_point::new_exact_query("address", address(parts, 2)?),
            "prefix" => inet_address_point::new_prefix_query(
                "address",
                address(parts, 2)?,
                integer(parts, 3)?,
            )?,
            "range" => inet_address_point::new_range_query(
                "address",
                address(parts, 2)?,
                address(parts, 3)?,
            ),
            "set" => {
                let values: Result<Vec<IpAddr>> = parts[2..]
                    .iter()
                    .map(|value| parse_address(value))
                    .collect();
                inet_address_point::new_set_query("address", &values?)
            }
            "encode" => return Ok(hex(&inet_address_point::encode(address(parts, 2)?))),
            "nextUp" => {
                return Ok(hex(&inet_address_point::encode(
                    inet_address_point::next_up(address(parts, 2)?)?,
                )));
            }
            "nextDown" => {
                return Ok(hex(&inet_address_point::encode(
                    inet_address_point::next_down(address(parts, 2)?)?,
                )));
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

fn parse_address(text: &str) -> Result<IpAddr> {
    text.parse()
        .map_err(|_| Error::illegal_argument(format!("not an address: {text}")))
}

fn address(parts: &[&str], index: usize) -> Result<IpAddr> {
    let text = parts
        .get(index)
        .ok_or_else(|| Error::illegal_argument(format!("missing argument {index}")))?;
    parse_address(text)
}

fn integer(parts: &[&str], index: usize) -> Result<usize> {
    parts
        .get(index)
        .ok_or_else(|| Error::illegal_argument(format!("missing argument {index}")))?
        .parse()
        .map_err(|_| Error::illegal_argument(format!("argument {index} is not an integer")))
}

/// Lowercase hex of a packed value.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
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
            "usage: inet_point_oracle --generate | --compare <cases> <java>",
        )),
    }
}
