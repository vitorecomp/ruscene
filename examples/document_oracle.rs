//! Diffs ruscene's document-layer shape encoding against Lucene's own.
//!
//! Run with `--generate` to print the shared script of cases, or pass a script
//! path to replay it. The Java oracle reads the same script, so diffing the two
//! outputs checks the port. Every result here is an integer, so the comparison
//! is exact — there is no floating-point tolerance.

use std::io::{self, Read, Write};

use ruscene::document::shape_field::{TriangleType, decode_triangle, encode_triangle};
use ruscene::document::{lat_lon_shape, xy_shape};
use ruscene::error::{Error, Result};
use ruscene::geo::parse_wkt_expected;
use ruscene::geo::{Line, Polygon, ShapeType, WktShape, XYLine, XYPolygon};
use ruscene::util::numeric::int_to_sortable_bytes;

/// A tiny linear congruential generator, so both sides see the same cases.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Lcg {
        Lcg(seed)
    }

    fn next_u64(&mut self) -> u64 {
        // Numerical Recipes' constants.
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    fn below(&mut self, bound: i64) -> i64 {
        (self.next_u64() >> 11) as i64 % bound
    }

    fn range(&mut self, min: i64, max: i64) -> i32 {
        (min + self.below(max - min + 1)) as i32
    }

    fn flag(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}

/// The script of cases both implementations are run over.
fn script() -> Vec<Vec<String>> {
    let mut cases: Vec<Vec<String>> = Vec::new();
    let mut rng = Lcg::new(0x5EED_0D0C_ABCD_0002);

    // Raw triangles: every combination of vertex orderings and edge flags.
    for _ in 0..60 {
        cases.push(vec![
            "shapeEncode".to_string(),
            rng.range(-1000, 1000).to_string(),
            rng.range(-1000, 1000).to_string(),
            rng.flag().to_string(),
            rng.range(-1000, 1000).to_string(),
            rng.range(-1000, 1000).to_string(),
            rng.flag().to_string(),
            rng.range(-1000, 1000).to_string(),
            rng.range(-1000, 1000).to_string(),
            rng.flag().to_string(),
        ]);
    }

    // Degenerate triangles: repeated vertices and collinear points.
    for _ in 0..20 {
        let x = rng.range(-100, 100);
        let y = rng.range(-100, 100);
        cases.push(vec![
            "shapeEncode".to_string(),
            y.to_string(),
            x.to_string(),
            rng.flag().to_string(),
            y.to_string(),
            x.to_string(),
            rng.flag().to_string(),
            rng.range(-100, 100).to_string(),
            x.to_string(),
            rng.flag().to_string(),
        ]);
    }

    // Round trips: decode what encode produced.
    for case in cases.clone() {
        if case[0] != "shapeEncode" {
            continue;
        }
        let encoded = encode_triangle(
            case[1].parse().unwrap(),
            case[2].parse().unwrap(),
            case[3] == "true",
            case[4].parse().unwrap(),
            case[5].parse().unwrap(),
            case[6] == "true",
            case[7].parse().unwrap(),
            case[8].parse().unwrap(),
            case[9] == "true",
        )
        .unwrap();
        let mut decode_case = vec!["shapeDecode".to_string()];
        decode_case.extend(encoded.iter().map(i32::to_string));
        cases.push(decode_case);
    }

    // Whole shapes, which route through the tessellator and the shape encoder.
    let polygons = [
        "POLYGON ((30 10, 40 40, 20 40, 10 20, 30 10))",
        "POLYGON ((35 10, 45 45, 15 40, 10 20, 35 10), (20 30, 35 35, 30 20, 20 30))",
        "POLYGON ((0 0, 10 0, 10 10, 0 10, 0 0), (1 1, 8 1, 8 8, 1 8, 1 1))",
        "POLYGON ((-170 0, 170 0, 170 5, -170 5, -170 0))",
    ];
    for polygon in polygons {
        cases.push(vec![
            "latLonPolygon".to_string(),
            polygon.to_string(),
            "false".to_string(),
        ]);
        cases.push(vec![
            "latLonPolygon".to_string(),
            polygon.to_string(),
            "true".to_string(),
        ]);
        cases.push(vec![
            "xyPolygon".to_string(),
            polygon.to_string(),
            "true".to_string(),
        ]);
    }

    let lines = [
        "LINESTRING (0 0, 10 5, 20 20)",
        "LINESTRING (-10 -10, 0 0, 10 10, 20 0)",
    ];
    for line in lines {
        cases.push(vec!["latLonLine".to_string(), line.to_string()]);
        cases.push(vec!["xyLine".to_string(), line.to_string()]);
    }

    cases.push(vec![
        "latLonPoint".to_string(),
        "45.5".to_string(),
        "90.25".to_string(),
    ]);
    cases.push(vec![
        "latLonPoint".to_string(),
        "-33.0".to_string(),
        "151.0".to_string(),
    ]);
    cases.push(vec![
        "xyPoint".to_string(),
        "1.5".to_string(),
        "-2.25".to_string(),
    ]);

    cases
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let first = args.get(1).map(String::as_str);
    let mut stdout = io::stdout();
    if first == Some("--generate") {
        for case in script() {
            writeln!(stdout, "{}", case.join("\t")).map_err(other)?;
        }
        return Ok(());
    }
    if first == Some("--compare") {
        let cases = args
            .get(2)
            .ok_or_else(|| Error::illegal_argument("--compare needs a cases path"))?;
        let java = args
            .get(3)
            .ok_or_else(|| Error::illegal_argument("--compare needs a java path"))?;
        return compare(cases, java);
    }

    let mut input = String::new();
    match first {
        Some(path) => {
            let file = std::fs::File::open(path)
                .map_err(|error| Error::Other(format!("open {path}: {error}")))?;
            io::BufReader::new(file)
                .read_to_string(&mut input)
                .map_err(other)?;
        }
        None => {
            io::stdin().read_to_string(&mut input).map_err(other)?;
        }
    }

    for line in input.lines() {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let result = run(&parts).unwrap_or_else(|_| "<error>".to_string());
        writeln!(stdout, "{line} => {result}").map_err(other)?;
    }
    Ok(())
}

fn other(error: io::Error) -> Error {
    Error::Other(error.to_string())
}

/// Runs one case, Lucene's side of which lives in `tools/document/Oracle.java`.
fn run(parts: &[&str]) -> Result<String> {
    match parts[0] {
        "shapeEncode" => {
            let encoded = encode_triangle(
                int(parts, 1)?,
                int(parts, 2)?,
                flag(parts, 3)?,
                int(parts, 4)?,
                int(parts, 5)?,
                flag(parts, 6)?,
                int(parts, 7)?,
                int(parts, 8)?,
                flag(parts, 9)?,
            )?;
            Ok(encoded
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(","))
        }
        "shapeDecode" => {
            let mut bytes = Vec::with_capacity(7 * 4);
            for index in 1..=7 {
                bytes.extend_from_slice(&int_to_sortable_bytes(int(parts, index)?));
            }
            Ok(decoded(&decode_triangle(&bytes)?))
        }
        "latLonPolygon" => {
            let polygon = polygon(parts[1])?;
            let fields =
                lat_lon_shape::polygon_indexable_fields("shape", &polygon, flag(parts, 2)?)?;
            Ok(field_dims(&fields))
        }
        "latLonLine" => {
            let line = line(parts[1])?;
            Ok(field_dims(&lat_lon_shape::line_indexable_fields(
                "shape", &line,
            )?))
        }
        "latLonPoint" => {
            let latitude = number(parts, 1)?;
            let longitude = number(parts, 2)?;
            let fields = lat_lon_shape::point_indexable_fields("shape", latitude, longitude)?;
            Ok(field_dims(&fields))
        }
        "xyPolygon" => {
            let polygon = polygon(parts[1])?;
            let xy = as_xy_polygon(&polygon)?;
            let fields = xy_shape::polygon_indexable_fields("shape", &xy, flag(parts, 2)?)?;
            Ok(field_dims(&fields))
        }
        "xyLine" => {
            let line = line(parts[1])?;
            let xy = XYLine::new(
                line.lons().into_iter().map(|value| value as f32).collect(),
                line.lats().into_iter().map(|value| value as f32).collect(),
            )?;
            Ok(field_dims(&xy_shape::line_indexable_fields("shape", &xy)?))
        }
        "xyPoint" => {
            let x = number(parts, 1)? as f32;
            let y = number(parts, 2)? as f32;
            let fields = xy_shape::point_indexable_fields("shape", x, y)?;
            Ok(field_dims(&fields))
        }
        other => Err(Error::illegal_argument(format!("unknown command {other}"))),
    }
}

fn int(parts: &[&str], index: usize) -> Result<i32> {
    parts
        .get(index)
        .ok_or_else(|| Error::illegal_argument(format!("missing argument {index}")))?
        .parse()
        .map_err(|_| Error::illegal_argument(format!("argument {index} is not an integer")))
}

fn number(parts: &[&str], index: usize) -> Result<f64> {
    parts
        .get(index)
        .ok_or_else(|| Error::illegal_argument(format!("missing argument {index}")))?
        .parse()
        .map_err(|_| Error::illegal_argument(format!("argument {index} is not a number")))
}

fn flag(parts: &[&str], index: usize) -> Result<bool> {
    parts
        .get(index)
        .map(|value| *value == "true")
        .ok_or_else(|| Error::illegal_argument(format!("missing argument {index}")))
}

fn polygon(wkt: &str) -> Result<Polygon> {
    match parse_wkt_expected(wkt, Some(ShapeType::Polygon))? {
        Some(WktShape::Polygon(polygon)) => Ok(polygon),
        _ => Err(Error::illegal_argument(format!("{wkt} is not a polygon"))),
    }
}

fn line(wkt: &str) -> Result<Line> {
    match parse_wkt_expected(wkt, Some(ShapeType::LineString))? {
        Some(WktShape::Line(line)) => Ok(line),
        _ => Err(Error::illegal_argument(format!("{wkt} is not a line"))),
    }
}

/// Reinterprets a polygon's `(lon, lat)` pairs as cartesian `(x, y)`.
fn as_xy_polygon(polygon: &Polygon) -> Result<XYPolygon> {
    let mut holes = Vec::with_capacity(polygon.num_holes());
    for hole in polygon.holes() {
        holes.push(XYPolygon::new(
            hole.poly_lons().into_iter().map(|v| v as f32).collect(),
            hole.poly_lats().into_iter().map(|v| v as f32).collect(),
            Vec::new(),
        )?);
    }
    XYPolygon::new(
        polygon.poly_lons().into_iter().map(|v| v as f32).collect(),
        polygon.poly_lats().into_iter().map(|v| v as f32).collect(),
        holes,
    )
}

/// The decoded vertices, edge flags and resolved type of a triangle.
fn decoded(triangle: &ruscene::document::shape_field::DecodedTriangle) -> String {
    let kind = match triangle.triangle_type {
        TriangleType::Point => "POINT",
        TriangleType::Line => "LINE",
        TriangleType::Triangle => "TRIANGLE",
    };
    format!(
        "{},{},{},{},{},{},{},{},{},{}",
        triangle.a_x,
        triangle.a_y,
        i32::from(triangle.ab),
        triangle.b_x,
        triangle.b_y,
        i32::from(triangle.bc),
        triangle.c_x,
        triangle.c_y,
        i32::from(triangle.ca),
        kind
    )
}

/// Every field's stored dimensions, joined by `|`.
fn field_dims(fields: &[ruscene::document::Field]) -> String {
    fields
        .iter()
        .map(|field| field.value().to_string())
        .collect::<Vec<_>>()
        .join("|")
}

/// Compares ruscene's results against the Java oracle's, exactly.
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

    let mut total = 0_usize;
    let mut mismatches: Vec<String> = Vec::new();
    for (line, java_line) in cases.lines().zip(java.lines()) {
        if line.is_empty() {
            continue;
        }
        total += 1;
        let parts: Vec<&str> = line.split('\t').collect();
        let ours = run(&parts).unwrap_or_else(|_| "<error>".to_string());
        let theirs = java_line
            .rsplit_once(" => ")
            .map(|(_, result)| result.to_string())
            .unwrap_or_default();
        if ours != theirs {
            mismatches.push(format!("{line}\n  ours:   {ours}\n  theirs: {theirs}"));
        }
    }

    if mismatches.is_empty() {
        println!("identical ({total} lines)");
        Ok(())
    } else {
        println!("DIFFERS on {} lines", mismatches.len());
        for mismatch in mismatches.iter().take(40) {
            println!("{mismatch}");
        }
        Err(Error::Other("oracle mismatch".to_string()))
    }
}
