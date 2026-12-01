//! Diffs ruscene's shape doc values against Lucene's own.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//!
//! A `field` line adds one shape to the current document; the queries are
//! answered against every document added so far. Each line is tab-separated and
//! every coordinate travels as the hex of its IEEE-754 bits, so both sides see
//! the same value:
//!
//! ```text
//! field <field> polygon <check> <n> <lat> <lon> ...
//! field <field> line <n> <lat> <lon> ...
//! field <field> point <lat> <lon>
//! field <field> xy_polygon <check> <n> <x> <y> ...
//! field <field> xy_line <n> <x> <y> ...
//! field <field> xy_point <x> <y>
//! query <field> box <relation> <minLat> <maxLat> <minLon> <maxLon>
//! query <field> xy_box <relation> <minX> <maxX> <minY> <maxY>
//! ```
//!
//! `<relation>` is `intersects`, `within` or `disjoint`; `CONTAINS` is not
//! ported, as in Lucene. A query answers with its matching document ids,
//! ascending.

use std::io::{self, Read, Write};

use ruscene::document::{Document, QueryRelation, lat_lon_shape, xy_shape};
use ruscene::error::{Error, Result};
use ruscene::geo::{Line, Polygon, XYLine, XYPolygon};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The field every latitude/longitude shape is stored in.
const SHAPE: &str = "shape";
/// The field every cartesian shape is stored in.
const XY_SHAPE: &str = "xyshape";

/// Renders a double as the hex of its bits.
fn hex64(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

/// Renders a float as the hex of its bits.
fn hex32(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

/// A `field` line's parts for a latitude/longitude polygon.
fn polygon_tag(field: &str, lats: &[f64], lons: &[f64]) -> Vec<String> {
    let mut parts = vec![
        field.to_string(),
        "polygon".to_string(),
        "false".to_string(),
        lats.len().to_string(),
    ];
    for (lat, lon) in lats.iter().zip(lons) {
        parts.push(hex64(*lat));
        parts.push(hex64(*lon));
    }
    parts
}

/// A `field` line's parts for a latitude/longitude linestring.
fn line_tag(field: &str, lats: &[f64], lons: &[f64]) -> Vec<String> {
    let mut parts = vec![
        field.to_string(),
        "line".to_string(),
        lats.len().to_string(),
    ];
    for (lat, lon) in lats.iter().zip(lons) {
        parts.push(hex64(*lat));
        parts.push(hex64(*lon));
    }
    parts
}

/// A `field` line's parts for a latitude/longitude point.
fn point_tag(field: &str, lat: f64, lon: f64) -> Vec<String> {
    vec![
        field.to_string(),
        "point".to_string(),
        hex64(lat),
        hex64(lon),
    ]
}

/// A `field` line's parts for a cartesian polygon.
fn xy_polygon_tag(field: &str, x: &[f32], y: &[f32]) -> Vec<String> {
    let mut parts = vec![
        field.to_string(),
        "xy_polygon".to_string(),
        "false".to_string(),
        x.len().to_string(),
    ];
    for (value, other) in x.iter().zip(y) {
        parts.push(hex32(*value));
        parts.push(hex32(*other));
    }
    parts
}

/// A `field` line's parts for a cartesian linestring.
fn xy_line_tag(field: &str, x: &[f32], y: &[f32]) -> Vec<String> {
    let mut parts = vec![
        field.to_string(),
        "xy_line".to_string(),
        x.len().to_string(),
    ];
    for (value, other) in x.iter().zip(y) {
        parts.push(hex32(*value));
        parts.push(hex32(*other));
    }
    parts
}

/// A `field` line's parts for a cartesian point.
fn xy_point_tag(field: &str, x: f32, y: f32) -> Vec<String> {
    vec![
        field.to_string(),
        "xy_point".to_string(),
        hex32(x),
        hex32(y),
    ]
}

/// A `query` line's parts for a latitude/longitude box.
fn box_query(
    relation: &str,
    min_lat: f64,
    max_lat: f64,
    min_lon: f64,
    max_lon: f64,
) -> Vec<String> {
    vec![
        SHAPE.to_string(),
        "box".to_string(),
        relation.to_string(),
        hex64(min_lat),
        hex64(max_lat),
        hex64(min_lon),
        hex64(max_lon),
    ]
}

/// A `query` line's parts for a cartesian box.
fn xy_box_query(relation: &str, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Vec<String> {
    vec![
        XY_SHAPE.to_string(),
        "xy_box".to_string(),
        relation.to_string(),
        hex32(min_x),
        hex32(max_x),
        hex32(min_y),
        hex32(max_y),
    ]
}

/// The shapes each document carries. The third latitude/longitude document and
/// the second cartesian one carry nothing, so the missing-field path is
/// exercised.
fn documents() -> Vec<Vec<Vec<String>>> {
    vec![
        // 0: a square polygon from (0, 0) to (10, 10).
        vec![polygon_tag(
            SHAPE,
            &[0.0, 0.0, 10.0, 10.0, 0.0],
            &[0.0, 10.0, 10.0, 0.0, 0.0],
        )],
        // 1: a linestring.
        vec![line_tag(SHAPE, &[0.0, 10.0, 20.0], &[0.0, 10.0, 5.0])],
        // 2: a point.
        vec![point_tag(SHAPE, 5.0, 5.0)],
        // 3: nothing.
        vec![],
        // 4: a small polygon far away.
        vec![polygon_tag(
            SHAPE,
            &[40.0, 40.0, 41.0, 41.0, 40.0],
            &[40.0, 41.0, 41.0, 40.0, 40.0],
        )],
        // 5: a point near the dateline.
        vec![point_tag(SHAPE, 50.0, 179.5)],
        // 6: a cartesian square.
        vec![xy_polygon_tag(
            XY_SHAPE,
            &[0.0, 0.0, 10.0, 10.0, 0.0],
            &[0.0, 10.0, 10.0, 0.0, 0.0],
        )],
        // 7: a cartesian linestring.
        vec![xy_line_tag(XY_SHAPE, &[0.0, 10.0, 20.0], &[0.0, 10.0, 5.0])],
        // 8: a cartesian point.
        vec![xy_point_tag(XY_SHAPE, 5.0, 5.0)],
        // 9: nothing.
        vec![],
    ]
}

/// The queries to run.
fn queries() -> Vec<Vec<String>> {
    vec![
        box_query("intersects", 0.0, 10.0, 0.0, 10.0),
        box_query("within", 0.0, 10.0, 0.0, 10.0),
        box_query("intersects", -5.0, 15.0, -5.0, 15.0),
        box_query("within", -5.0, 15.0, -5.0, 15.0),
        box_query("intersects", 80.0, 89.0, 80.0, 89.0),
        box_query("disjoint", 80.0, 89.0, 80.0, 89.0),
        box_query("within", 3.0, 4.0, 3.0, 4.0),
        box_query("intersects", 4.0, 6.0, 4.0, 6.0),
        box_query("within", 4.0, 6.0, 4.0, 6.0),
        box_query("intersects", 40.5, 40.9, 40.5, 40.9),
        box_query("within", 40.0, 41.0, 40.0, 41.0),
        box_query("intersects", 50.0, 50.0, 179.0, 180.0),
        box_query("within", 50.0, 50.0, 179.4, 179.6),
        // The cartesian field, which the latitude/longitude queries cannot see.
        xy_box_query("intersects", 0.0, 10.0, 0.0, 10.0),
        xy_box_query("within", 0.0, 10.0, 0.0, 10.0),
        xy_box_query("intersects", 4.0, 6.0, 4.0, 6.0),
        xy_box_query("disjoint", 100.0, 110.0, 100.0, 110.0),
        xy_box_query("within", -5.0, 15.0, -5.0, 15.0),
    ]
}

/// The script both implementations are run over.
fn script() -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for document in documents() {
        lines.push("doc".to_string());
        for field in document {
            lines.push(format!("field\t{}", field.join("\t")));
        }
    }
    for query in queries() {
        lines.push(format!("query\t{}", query.join("\t")));
    }
    lines
}

/// Reads a double from the hex of its bits.
fn parse_f64(text: &str) -> Result<f64> {
    let bits = u64::from_str_radix(text, 16)
        .map_err(|error| Error::illegal_argument(format!("bad double {text}: {error}")))?;
    Ok(f64::from_bits(bits))
}

/// Reads a float from the hex of its bits.
fn parse_f32(text: &str) -> Result<f32> {
    let bits = u32::from_str_radix(text, 16)
        .map_err(|error| Error::illegal_argument(format!("bad float {text}: {error}")))?;
    Ok(f32::from_bits(bits))
}

/// Reads a relation name.
fn parse_relation(name: &str) -> Result<QueryRelation> {
    match name {
        "intersects" => Ok(QueryRelation::Intersects),
        "within" => Ok(QueryRelation::Within),
        "disjoint" => Ok(QueryRelation::Disjoint),
        other => Err(Error::illegal_argument(format!("unknown relation {other}"))),
    }
}

/// Reads a point count.
fn count(text: &str) -> Result<usize> {
    text.parse()
        .map_err(|error| Error::illegal_argument(format!("bad count {text}: {error}")))
}

/// Reads `n` `(lat, lon)` pairs from `parts` starting at `start`.
fn lats_lons(parts: &[&str], start: usize, n: usize) -> Result<(Vec<f64>, Vec<f64>)> {
    let mut lats = Vec::with_capacity(n);
    let mut lons = Vec::with_capacity(n);
    for index in 0..n {
        lats.push(parse_f64(parts[start + 2 * index])?);
        lons.push(parse_f64(parts[start + 2 * index + 1])?);
    }
    Ok((lats, lons))
}

/// Reads `n` `(x, y)` pairs from `parts` starting at `start`.
fn xs_ys(parts: &[&str], start: usize, n: usize) -> Result<(Vec<f32>, Vec<f32>)> {
    let mut x = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    for index in 0..n {
        x.push(parse_f32(parts[start + 2 * index])?);
        y.push(parse_f32(parts[start + 2 * index + 1])?);
    }
    Ok((x, y))
}

/// Adds one script `field` line's shape to a document.
fn add_field(document: &mut Document, parts: &[&str]) -> Result<()> {
    let field = parts[1];
    match parts[2] {
        "polygon" => {
            let n = count(parts[4])?;
            let (lats, lons) = lats_lons(parts, 5, n)?;
            let polygon = Polygon::new(lats, lons, Vec::new())?;
            document.add(lat_lon_shape::polygon_doc_values_field(
                field, &polygon, false,
            )?);
        }
        "line" => {
            let n = count(parts[3])?;
            let (lats, lons) = lats_lons(parts, 4, n)?;
            let line = Line::new(lats, lons)?;
            document.add(lat_lon_shape::line_doc_values_field(field, &line)?);
        }
        "point" => {
            document.add(lat_lon_shape::point_doc_values_field(
                field,
                parse_f64(parts[3])?,
                parse_f64(parts[4])?,
            )?);
        }
        "xy_polygon" => {
            let n = count(parts[4])?;
            let (x, y) = xs_ys(parts, 5, n)?;
            let polygon = XYPolygon::new(x, y, Vec::new())?;
            document.add(xy_shape::polygon_doc_values_field(field, &polygon, false)?);
        }
        "xy_line" => {
            let n = count(parts[3])?;
            let (x, y) = xs_ys(parts, 4, n)?;
            let line = XYLine::new(x, y)?;
            document.add(xy_shape::line_doc_values_field(field, &line)?);
        }
        "xy_point" => {
            document.add(xy_shape::point_doc_values_field(
                field,
                parse_f32(parts[3])?,
                parse_f32(parts[4])?,
            )?);
        }
        other => {
            return Err(Error::illegal_argument(format!(
                "unknown field kind {other}"
            )));
        }
    }
    Ok(())
}

/// Builds one query from its script line.
fn query(parts: &[&str]) -> Result<Box<dyn Query>> {
    let field = parts[1];
    let relation = parse_relation(parts[3])?;
    match parts[2] {
        "box" => lat_lon_shape::new_slow_doc_values_box_query(
            field,
            relation,
            parse_f64(parts[4])?,
            parse_f64(parts[5])?,
            parse_f64(parts[6])?,
            parse_f64(parts[7])?,
        ),
        "xy_box" => xy_shape::new_slow_doc_values_box_query(
            field,
            relation,
            parse_f32(parts[4])?,
            parse_f32(parts[5])?,
            parse_f32(parts[6])?,
            parse_f32(parts[7])?,
        ),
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
            "usage: shape_doc_values_oracle --generate | --compare <cases> <java>",
        )),
    }
}
