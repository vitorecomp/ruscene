//! Diffs ruscene's latitude/longitude doc values against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! Every `double` argument travels as the lowercase hex of its IEEE-754 bits so
//! both sides see the same value. A `field` line adds one location to the
//! current document; the queries are answered against every document added so
//! far:
//!
//! ```text
//! query box       <field> <minLat> <maxLat> <minLon> <maxLon>
//! query distance  <field> <lat> <lon> <radiusMeters>
//! query polygon   <field> <lat0> <lon0> <lat1> <lon1> <lat2> <lon2> <lat3> <lon3>
//! query within    <field> <minLat> <maxLat> <minLon> <maxLon>
//! query disjoint  <field> <minLat> <maxLat> <minLon> <maxLon>
//! query contains  <field> <lat> <lon>
//! sort            <field> <lat> <lon>
//! ```
//!
//! A query answers with its matching document ids, ascending. A `sort` line
//! answers with every document id in ascending distance order. Both queries and
//! sorts are constant-score, so no scores travel.

use std::io::{self, Read, Write};

use ruscene::document::Document;
use ruscene::document::lat_lon_doc_values;
use ruscene::document::lat_lon_shape::GeometryRef;
use ruscene::document::shape_field::QueryRelation;
use ruscene::error::{Error, Result};
use ruscene::geo::{Point, Polygon, Rectangle};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, MatchAllDocsQuery, Query, Sort};
use ruscene::store::RamDirectory;

/// The field every location is stored in.
const FIELD: &str = "location";

/// How many documents a `sort` line asks for.
///
/// It is kept below the document count because Lucene skips sorting entirely
/// when the requested size reaches `maxDoc`, returning the hits in document
/// order instead. Seven covers the six documents that have a location plus the
/// first of the two that do not, so the missing-value ordering is still checked.
const SORT_TOP_N: usize = 7;

/// The locations each document carries. Documents 1 and 6 carry none, and
/// document 5 carries several, so the missing and multi-valued paths are both
/// exercised.
fn documents() -> Vec<Vec<(f64, f64)>> {
    vec![
        vec![(45.0, 90.0)],
        vec![],
        vec![(-33.0, 151.0)],
        vec![(0.0, 0.0)],
        vec![(51.5, -0.12)],
        vec![(70.0, 170.0), (10.0, -20.0), (-45.0, 100.0)],
        vec![],
        vec![(-89.0, -179.0)],
    ]
}

/// A `double` argument as the hex of its bits.
fn bits(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

/// The queries to run, as lines without the leading `query `/`sort `.
fn queries() -> Vec<String> {
    let mut lines = Vec::new();
    let mut push = |line: String| lines.push(line);

    // The box query, including one that crosses the dateline.
    push(format!(
        "query\tbox\t{FIELD}\t{}\t{}\t{}\t{}",
        bits(-40.0),
        bits(60.0),
        bits(-10.0),
        bits(120.0)
    ));
    push(format!(
        "query\tbox\t{FIELD}\t{}\t{}\t{}\t{}",
        bits(-90.0),
        bits(90.0),
        bits(160.0),
        bits(-160.0)
    ));
    // An empty box: below every stored latitude.
    push(format!(
        "query\tbox\t{FIELD}\t{}\t{}\t{}\t{}",
        bits(-90.0),
        bits(-80.0),
        bits(-180.0),
        bits(180.0)
    ));

    // Distance queries of different radii.
    for radius in [500_000.0, 5_000_000.0, 20_000_000.0] {
        push(format!(
            "query\tdistance\t{FIELD}\t{}\t{}\t{}",
            bits(0.0),
            bits(0.0),
            bits(radius)
        ));
    }

    // A closed triangle around the equator, and one around Europe.
    push(format!(
        "query\tpolygon\t{FIELD}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        bits(-10.0),
        bits(-10.0),
        bits(-10.0),
        bits(10.0),
        bits(10.0),
        bits(0.0),
        bits(-10.0),
        bits(-10.0)
    ));
    push(format!(
        "query\tpolygon\t{FIELD}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        bits(40.0),
        bits(-5.0),
        bits(40.0),
        bits(5.0),
        bits(60.0),
        bits(0.0),
        bits(40.0),
        bits(-5.0)
    ));

    // The rectangle relations that do not collapse to the box query.
    push(format!(
        "query\twithin\t{FIELD}\t{}\t{}\t{}\t{}",
        bits(-40.0),
        bits(60.0),
        bits(-20.0),
        bits(130.0)
    ));
    push(format!(
        "query\tdisjoint\t{FIELD}\t{}\t{}\t{}\t{}",
        bits(-40.0),
        bits(60.0),
        bits(-20.0),
        bits(130.0)
    ));

    // CONTAINS against points.
    push(format!(
        "query\tcontains\t{FIELD}\t{}\t{}",
        bits(45.0),
        bits(90.0)
    ));

    // Distance sorts, including one that puts the missing documents last.
    push(format!("sort\t{FIELD}\t{}\t{}", bits(0.0), bits(0.0)));
    push(format!("sort\t{FIELD}\t{}\t{}", bits(52.0), bits(0.0)));

    lines
}

/// The script both implementations are run over.
fn script() -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for document in documents() {
        lines.push("doc".to_string());
        for (latitude, longitude) in document {
            lines.push(format!(
                "field\t{FIELD}\t{}\t{}",
                bits(latitude),
                bits(longitude)
            ));
        }
    }
    lines.extend(queries());
    lines
}

/// Parses the hex of a `double`'s bits.
fn parse_bits(text: &str) -> Result<f64> {
    let bits = u64::from_str_radix(text, 16)
        .map_err(|error| Error::illegal_argument(format!("bad double bits \"{text}\": {error}")))?;
    Ok(f64::from_bits(bits))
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
                let field = lat_lon_doc_values::lat_lon_doc_values_field(
                    parts[1],
                    parse_bits(parts[2])?,
                    parse_bits(parts[3])?,
                )?;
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
    let bits = parse_bits;
    match parts[1] {
        "box" => lat_lon_doc_values::new_slow_box_query(
            parts[2],
            bits(parts[3])?,
            bits(parts[4])?,
            bits(parts[5])?,
            bits(parts[6])?,
        ),
        "distance" => lat_lon_doc_values::new_slow_distance_query(
            parts[2],
            bits(parts[3])?,
            bits(parts[4])?,
            bits(parts[5])?,
        ),
        "polygon" => {
            let lats = vec![
                bits(parts[3])?,
                bits(parts[5])?,
                bits(parts[7])?,
                bits(parts[9])?,
            ];
            let lons = vec![
                bits(parts[4])?,
                bits(parts[6])?,
                bits(parts[8])?,
                bits(parts[10])?,
            ];
            let polygon = Polygon::new(lats, lons, Vec::new())?;
            lat_lon_doc_values::new_slow_polygon_query(parts[2], &[&polygon])
        }
        "within" | "disjoint" => {
            let rectangle = Rectangle::new(
                bits(parts[3])?,
                bits(parts[4])?,
                bits(parts[5])?,
                bits(parts[6])?,
            )?;
            let relation = if parts[1] == "within" {
                QueryRelation::Within
            } else {
                QueryRelation::Disjoint
            };
            lat_lon_doc_values::new_slow_geometry_query(
                parts[2],
                relation,
                &[GeometryRef::Rectangle(&rectangle)],
            )
        }
        "contains" => {
            let point = Point::new(bits(parts[3])?, bits(parts[4])?)?;
            lat_lon_doc_values::new_slow_geometry_query(
                parts[2],
                QueryRelation::Contains,
                &[GeometryRef::Point(&point)],
            )
        }
        other => Err(Error::illegal_argument(format!("unknown query {other}"))),
    }
}

/// Answers one script line against an already built index.
fn answer(directory: &RamDirectory, parts: &[&str]) -> Result<String> {
    let reader = IndexReader::open(Box::new(directory.clone()))?;
    let searcher = IndexSearcher::new(reader);
    match parts[0] {
        "query" => {
            let query = query(parts)?;
            let mut hits = query.matches(&searcher)?;
            hits.sort_unstable_by_key(|&(doc, _)| doc);
            Ok(hits
                .into_iter()
                .map(|(doc, _)| doc.to_string())
                .collect::<Vec<_>>()
                .join(","))
        }
        "sort" => {
            let sort = Sort::by_distance(parts[1], parse_bits(parts[2])?, parse_bits(parts[3])?);
            let top = searcher.search_sorted(&MatchAllDocsQuery, SORT_TOP_N, &sort)?;
            Ok(top
                .score_docs
                .iter()
                .map(|hit| hit.doc.to_string())
                .collect::<Vec<_>>()
                .join(","))
        }
        other => Err(Error::illegal_argument(format!("unknown command {other}"))),
    }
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
    let mut mismatches: Vec<String> = Vec::new();
    for (line, java_line) in cases.lines().zip(java.lines()) {
        if !(line.starts_with("query") || line.starts_with("sort")) {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let ours = answer(&directory, &parts).unwrap_or_else(|_| "<error>".to_string());
        let theirs = java_line
            .rsplit_once(" => ")
            .map(|(_, result)| result.to_string())
            .unwrap_or_default();
        total += 1;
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
            "usage: lat_lon_doc_values_oracle --generate | --compare <cases> <java>",
        )),
    }
}
