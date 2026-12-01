//! Diffs ruscene's numeric point fields against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! The script is line-oriented: a `doc` line starts a document, a `field` line
//! adds one points field to the current document, and a `query` line is
//! answered against every document added so far. Hit answers are comma-joined
//! document ids; `pack`/`nextup`/`nextdown` answers are lowercase hex of the
//! packed dimension, and `decode` answers are the decoded value's raw bits in
//! hex, so no two implementations ever have to agree on how a float prints.

use std::io::{self, Read, Write};

use ruscene::document::{Document, Field};
use ruscene::document::{double_point, float_point, int_point, long_point};
use ruscene::error::{Error, Result};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The script both implementations are run over.
///
/// `pi1`/`pl1`/`pf1`/`pd1` are one-dimensional, `pi2`/`pf2` are two, so the
/// range and set queries have to handle both widths.
fn script() -> Vec<String> {
    let mut lines: Vec<String> = vec![
        "doc".to_string(),
        "field\tpi1\ti\t3".to_string(),
        "doc".to_string(),
        "field\tpi1\ti\t7".to_string(),
        "doc".to_string(),
        "field\tpi1\ti\t3".to_string(),
        "field\tpi1\ti\t9".to_string(),
        "doc".to_string(),
        "field\tpi2\ti\t1\t2".to_string(),
        "doc".to_string(),
        "field\tpi2\ti\t3\t4".to_string(),
        "doc".to_string(),
        "field\tpl1\tl\t100".to_string(),
        "doc".to_string(),
        "field\tpl1\tl\t-100".to_string(),
        "doc".to_string(),
        "field\tpf1\tf\t1.5".to_string(),
        "doc".to_string(),
        "field\tpf1\tf\t-1.5".to_string(),
        "doc".to_string(),
        "field\tpf2\tf\t1.5\t2.5".to_string(),
        "doc".to_string(),
        "field\tpd1\td\t2.5".to_string(),
        "doc".to_string(),
        "field\tpd1\td\t-2.5".to_string(),
    ];

    let queries = [
        // Exact and range over a one-dimensional int field.
        "query\texact\tpi1\ti\t3",
        "query\texact\tpi1\ti\t4",
        "query\trange\tpi1\ti\t3\t7",
        "query\trange\tpi1\ti\t4\t6",
        "query\trange\tpi1\ti\t-2147483648\t2147483647",
        "query\tset\tpi1\ti\t3\t9",
        "query\tset\tpi1\ti\t4\t5",
        // Ranges and sets over a two-dimensional int field.
        "query\trangedims\tpi2\ti\t1,2\t1,2",
        "query\trangedims\tpi2\ti\t1,2\t3,4",
        "query\trangedims\tpi2\ti\t2,3\t2,3",
        "query\trangedims\tpi2\ti\t1\t2",
        "query\trangedims\tpi2\ti\t1,2\t3",
        // Longs.
        "query\texact\tpl1\tl\t100",
        "query\trange\tpl1\tl\t-100\t-100",
        "query\tset\tpl1\tl\t-100\t100",
        // Floats, including an exclusive range written with nextUp/nextDown.
        "query\texact\tpf1\tf\t1.5",
        "query\trange\tpf1\tf\t-1.5\t1.5",
        "query\tset\tpf1\tf\t-1.5\t1.5",
        "query\trangedims\tpf2\tf\t1.5,2.5\t1.5,2.5",
        // Doubles.
        "query\texact\tpd1\td\t2.5",
        "query\trange\tpd1\td\t-2.5\t2.5",
        "query\tset\tpd1\td\t2.5",
        // Encoding and stepping.
        "query\tpack\ti\t1",
        "query\tpack\ti\t1\t-1",
        "query\tpack\tl\t100",
        "query\tpack\tf\t1.5",
        "query\tpack\td\t-2.5",
        "query\tdecode\ti\t00000001",
        "query\tdecode\ti\t80000000",
        "query\tdecode\tl\t0000000000000001",
        "query\tdecode\tf\t3fc00000",
        "query\tdecode\td\t4004000000000000",
        "query\tnextup\tf\t1.5",
        "query\tnextup\tf\t-0.0",
        "query\tnextdown\tf\t0.0",
        "query\tnextup\td\t2.5",
        "query\tnextdown\td\t-0.0",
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
        let field = point_field(parts[1], parts[2], &parts[3..])?;
        self.docs[index].add(field);
        Ok(String::new())
    }

    fn query(&mut self, parts: &[&str]) -> Result<String> {
        let query: Box<dyn Query> = match parts[1] {
            "exact" => exact_query(parts[2], parts[3], parts[4])?,
            "range" => range_query(parts[2], parts[3], parts[4], parts[5])?,
            "rangedims" => {
                let field = parts[2];
                let lower: Vec<&str> = parts[4].split(',').collect();
                let upper: Vec<&str> = parts[5].split(',').collect();
                range_query_dims(field, parts[3], &lower, &upper)?
            }
            "set" => set_query(parts[2], parts[3], &parts[4..])?,
            "pack" => return pack(parts[2], &parts[3..]),
            "decode" => return decode(parts[2], parts[3]),
            "nextup" => return step(parts[2], parts[3], true),
            "nextdown" => return step(parts[2], parts[3], false),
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

/// A points field for one line of the script, dispatching on the type token.
fn point_field(name: &str, kind: &str, values: &[&str]) -> Result<Field> {
    let field = match kind {
        "i" => {
            let values: Result<Vec<i32>> = values.iter().map(|value| parse(value)).collect();
            int_point::point_indexable_fields(name, &values?)?
        }
        "l" => {
            let values: Result<Vec<i64>> = values.iter().map(|value| parse(value)).collect();
            long_point::point_indexable_fields(name, &values?)?
        }
        "f" => {
            let values: Result<Vec<f32>> = values.iter().map(|value| parse(value)).collect();
            float_point::point_indexable_fields(name, &values?)?
        }
        "d" => {
            let values: Result<Vec<f64>> = values.iter().map(|value| parse(value)).collect();
            double_point::point_indexable_fields(name, &values?)?
        }
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    };
    field
        .into_iter()
        .next()
        .ok_or_else(|| Error::Other("point field produced no field".to_string()))
}

fn exact_query(field: &str, kind: &str, value: &str) -> Result<Box<dyn Query>> {
    Ok(match kind {
        "i" => int_point::new_exact_query(field, parse(value)?),
        "l" => long_point::new_exact_query(field, parse(value)?),
        "f" => float_point::new_exact_query(field, parse(value)?),
        "d" => double_point::new_exact_query(field, parse(value)?),
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    })
}

fn range_query(field: &str, kind: &str, lower: &str, upper: &str) -> Result<Box<dyn Query>> {
    Ok(match kind {
        "i" => int_point::new_range_query(field, parse(lower)?, parse(upper)?),
        "l" => long_point::new_range_query(field, parse(lower)?, parse(upper)?),
        "f" => float_point::new_range_query(field, parse(lower)?, parse(upper)?),
        "d" => double_point::new_range_query(field, parse(lower)?, parse(upper)?),
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    })
}

fn range_query_dims(
    field: &str,
    kind: &str,
    lower: &[&str],
    upper: &[&str],
) -> Result<Box<dyn Query>> {
    Ok(match kind {
        "i" => {
            let lower: Result<Vec<i32>> = lower.iter().map(|value| parse(value)).collect();
            let upper: Result<Vec<i32>> = upper.iter().map(|value| parse(value)).collect();
            int_point::new_range_query_dims(field, &lower?, &upper?)?
        }
        "f" => {
            let lower: Result<Vec<f32>> = lower.iter().map(|value| parse(value)).collect();
            let upper: Result<Vec<f32>> = upper.iter().map(|value| parse(value)).collect();
            float_point::new_range_query_dims(field, &lower?, &upper?)?
        }
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    })
}

fn set_query(field: &str, kind: &str, values: &[&str]) -> Result<Box<dyn Query>> {
    Ok(match kind {
        "i" => {
            let values: Result<Vec<i32>> = values.iter().map(|value| parse(value)).collect();
            int_point::new_set_query(field, values?)
        }
        "l" => {
            let values: Result<Vec<i64>> = values.iter().map(|value| parse(value)).collect();
            long_point::new_set_query(field, values?)
        }
        "f" => {
            let values: Result<Vec<f32>> = values.iter().map(|value| parse(value)).collect();
            float_point::new_set_query(field, values?)
        }
        "d" => {
            let values: Result<Vec<f64>> = values.iter().map(|value| parse(value)).collect();
            double_point::new_set_query(field, values?)
        }
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    })
}

/// Hex of a packed point.
fn pack(kind: &str, values: &[&str]) -> Result<String> {
    Ok(match kind {
        "i" => {
            let values: Result<Vec<i32>> = values.iter().map(|value| parse(value)).collect();
            hex(&int_point::pack(&values?)?)
        }
        "l" => {
            let values: Result<Vec<i64>> = values.iter().map(|value| parse(value)).collect();
            hex(&long_point::pack(&values?)?)
        }
        "f" => {
            let values: Result<Vec<f32>> = values.iter().map(|value| parse(value)).collect();
            hex(&float_point::pack(&values?)?)
        }
        "d" => {
            let values: Result<Vec<f64>> = values.iter().map(|value| parse(value)).collect();
            hex(&double_point::pack(&values?)?)
        }
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    })
}

/// Hex of the decoded value's raw bits.
fn decode(kind: &str, hex_text: &str) -> Result<String> {
    let bytes = unhex(hex_text)?;
    Ok(match kind {
        "i" => format!("{:08x}", int_point::decode_dimension(&bytes, 0) as u32),
        "l" => format!("{:016x}", long_point::decode_dimension(&bytes, 0) as u64),
        "f" => format!("{:08x}", float_point::decode_dimension(&bytes, 0).to_bits()),
        "d" => format!(
            "{:016x}",
            double_point::decode_dimension(&bytes, 0).to_bits()
        ),
        other => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    })
}

/// Hex of the packed neighbour of a float or double.
fn step(kind: &str, value: &str, up: bool) -> Result<String> {
    let mut bytes = vec![0u8; 8];
    match (kind, up) {
        ("f", true) => {
            float_point::encode_dimension(float_point::next_up(parse(value)?), &mut bytes, 0)
        }
        ("f", false) => {
            float_point::encode_dimension(float_point::next_down(parse(value)?), &mut bytes, 0)
        }
        ("d", true) => {
            double_point::encode_dimension(double_point::next_up(parse(value)?), &mut bytes, 0)
        }
        ("d", false) => {
            double_point::encode_dimension(double_point::next_down(parse(value)?), &mut bytes, 0)
        }
        (other, _) => return Err(Error::illegal_argument(format!("unknown type {other}"))),
    }
    Ok(hex(&bytes[..if kind == "f" { 4 } else { 8 }]))
}

fn parse<T: std::str::FromStr>(text: &str) -> Result<T>
where
    T::Err: std::fmt::Display,
{
    text.parse()
        .map_err(|error| Error::illegal_argument(format!("cannot parse \"{text}\": {error}")))
}

/// Lowercase hex of a packed value.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes a lowercase hex string names.
fn unhex(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return Err(Error::illegal_argument(format!("odd hex length: {text}")));
    }
    (0..text.len() / 2)
        .map(|index| {
            u8::from_str_radix(&text[index * 2..index * 2 + 2], 16)
                .map_err(|_| Error::illegal_argument(format!("not hex: {text}")))
        })
        .collect()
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
            "usage: numeric_point_oracle --generate | --compare <cases> <java>",
        )),
    }
}
