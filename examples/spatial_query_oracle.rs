//! Diffs ruscene's spatial queries against Lucene's.
//!
//! Run with `--generate` to print the shared script of documents and queries,
//! or with `--compare` to diff ruscene's answers against the Java oracle's.
//! Every answer is a set of document ids, so the comparison is exact.
//!
//! The script is line-oriented: a `doc` line starts a document, each `field`
//! line adds one indexable shape to the current document, and each `query` line
//! is answered against every document added so far.

use std::io::{self, Read, Write};

use ruscene::document::lat_lon_shape::GeometryRef;
use ruscene::document::{
    Document, Field, QueryRelation, lat_lon_point, lat_lon_shape, xy_point, xy_shape,
};
use ruscene::error::{Error, Result};
use ruscene::geo::{
    Circle, Point, Polygon, Rectangle, ShapeType, WktShape, XYCircle, XYLine, XYPolygon,
    parse_wkt_expected,
};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, Query};
use ruscene::store::RamDirectory;

/// The script both implementations are run over.
///
/// The documents are chosen to make each relation interesting: shapes that
/// fully contain the region, shapes fully inside it, shapes that straddle its
/// edge, a shape that misses it, shapes whose triangles disagree (so a
/// `WITHIN` or `DISJOINT` verdict has to be `every value`), and a shape that
/// crosses the dateline.
fn script() -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    macro_rules! field {
        ($kind:expr, $geometry:expr) => {
            lines.push(format!("field\t{}\t{}", $kind, $geometry))
        };
    }

    // 0: a polygon well inside the query box.
    lines.push("doc".to_string());
    field!(
        "latLonShape",
        "polygon\tPOLYGON ((10 10, 20 10, 20 20, 10 20, 10 10))\ttrue"
    );
    // 1: a polygon straddling the query box's edge.
    lines.push("doc".to_string());
    field!(
        "latLonShape",
        "polygon\tPOLYGON ((25 25, 40 25, 40 40, 25 40, 25 25))\ttrue"
    );
    // 2: a polygon far from the query box.
    lines.push("doc".to_string());
    field!(
        "latLonShape",
        "polygon\tPOLYGON ((60 60, 70 60, 70 70, 60 70, 60 60))\ttrue"
    );
    // 3: a polygon that contains the query box.
    lines.push("doc".to_string());
    field!(
        "latLonShape",
        "polygon\tPOLYGON ((-190 0, -190 50, 190 50, 190 0, -190 0))\ttrue"
    );
    // 4: a linestring crossing the query box.
    lines.push("doc".to_string());
    field!("latLonShape", "line\tLINESTRING (0 0, 50 50)");
    // 5: a point inside the query box.
    lines.push("doc".to_string());
    field!("latLonShape", "point\t15.0\t15.0");
    // 6: a point outside it.
    lines.push("doc".to_string());
    field!("latLonShape", "point\t80.0\t80.0");
    // 7: two triangles, one inside the query box and one far away. A `WITHIN`
    //    or `DISJOINT` verdict on this document must look at both.
    lines.push("doc".to_string());
    field!(
        "latLonShape",
        "polygon\tPOLYGON ((11 11, 13 11, 13 13, 11 13, 11 11))\ttrue"
    );
    field!(
        "latLonShape",
        "polygon\tPOLYGON ((81 81, 83 81, 83 83, 81 83, 81 81))\ttrue"
    );
    // 8: a polygon that crosses the dateline.
    lines.push("doc".to_string());
    field!(
        "latLonShape",
        "polygon\tPOLYGON ((170 0, -170 0, -170 10, 170 10, 170 0))\ttrue"
    );
    // 9: a cartesian polygon inside the query box.
    lines.push("doc".to_string());
    field!(
        "xyShape",
        "polygon\tPOLYGON ((10 10, 20 10, 20 20, 10 20, 10 10))\ttrue"
    );
    // 10: a cartesian polygon that contains it.
    lines.push("doc".to_string());
    field!(
        "xyShape",
        "polygon\tPOLYGON ((-10 -10, 40 -10, 40 40, -10 40, -10 -10))\ttrue"
    );
    // 11: a cartesian line through it.
    lines.push("doc".to_string());
    field!("xyShape", "line\tLINESTRING (0 0, 50 50)");
    // 12: a cartesian point inside it.
    lines.push("doc".to_string());
    field!("xyShape", "point\t15.0\t15.0");
    // 13: a latitude/longitude point inside the query box.
    lines.push("doc".to_string());
    field!("latLonPoint", "point\t15.0\t15.0");
    // 14: one far outside it.
    lines.push("doc".to_string());
    field!("latLonPoint", "point\t80.0\t80.0");
    // 15: one on the query box's corner, and a second value far away, so a
    //     `WITHIN`/`DISJOINT` verdict has to consider both.
    lines.push("doc".to_string());
    field!("latLonPoint", "point\t0.0\t0.0");
    field!("latLonPoint", "point\t80.0\t80.0");
    // 16: two points on opposite sides of the dateline.
    lines.push("doc".to_string());
    field!("latLonPoint", "point\t0.0\t179.0");
    // 17: and the other side.
    lines.push("doc".to_string());
    field!("latLonPoint", "point\t0.0\t-179.0");

    let relations = ["intersects", "within", "disjoint", "contains"];
    for relation in relations {
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\tbox\t0.0\t30.0\t0.0\t30.0"
        ));
        // A box that crosses the dateline, where the query has to include the
        // point on each side it wraps over.
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\tbox\t-10.0\t10.0\t170.0\t-170.0"
        ));
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\tdistance\t15.0\t15.0\t200000.0"
        ));
        // A circle that also crosses the dateline.
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\tdistance\t0.0\t179.5\t200000.0"
        ));
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\tpolygon\tPOLYGON ((5 5, 25 5, 25 25, 5 25, 5 5))"
        ));
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\tmultipolygon\tPOLYGON ((0 0, 5 0, 5 5, 0 5, 0 0))#POLYGON ((22 22, 27 22, 27 27, 22 27, 22 22))"
        ));
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\trectangle\t0.0\t30.0\t0.0\t30.0"
        ));
        // A rectangle that crosses the dateline, which becomes two components.
        lines.push(format!(
            "query\tlatLonPoint\t{relation}\trectangle\t-10.0\t10.0\t170.0\t-170.0"
        ));
        lines.push(format!("query\tlatLonPoint\t{relation}\tpoint\t15.0\t15.0"));
    }

    // 18: a cartesian point inside the query box.
    lines.push("doc".to_string());
    field!("xyPoint", "point\t15.0\t15.0");
    // 19: one far outside it.
    lines.push("doc".to_string());
    field!("xyPoint", "point\t80.0\t80.0");
    // 20: two values, one in the box and one out, so a `WITHIN`/`DISJOINT`
    //     verdict has to consider both.
    lines.push("doc".to_string());
    field!("xyPoint", "point\t0.0\t0.0");
    field!("xyPoint", "point\t80.0\t80.0");

    let relations = ["intersects", "within", "disjoint", "contains"];
    for relation in relations {
        lines.push(format!(
            "query\txyPoint\t{relation}\tbox\t0.0\t30.0\t0.0\t30.0"
        ));
        lines.push(format!(
            "query\txyPoint\t{relation}\tdistance\t15.0\t15.0\t20.0"
        ));
        lines.push(format!(
            "query\txyPoint\t{relation}\tpolygon\tPOLYGON ((5 5, 25 5, 25 25, 5 25, 5 5))"
        ));
        lines.push(format!(
            "query\txyPoint\t{relation}\tmultipolygon\tPOLYGON ((0 0, 5 0, 5 5, 0 5, 0 0))#POLYGON ((22 22, 27 22, 27 27, 22 27, 22 22))"
        ));
    }

    let relations = ["intersects", "within", "disjoint", "contains"];
    for relation in relations {
        lines.push(format!(
            "query\tlatLonShape\t{relation}\tbox\t0.0\t30.0\t0.0\t30.0"
        ));
        // A box that crosses the dateline, where `contains` has to become the
        // intersection of the two halves it spans.
        lines.push(format!(
            "query\tlatLonShape\t{relation}\tbox\t0.0\t10.0\t170.0\t-170.0"
        ));
        lines.push(format!(
            "query\tlatLonShape\t{relation}\tpolygon\tPOLYGON ((5 5, 25 5, 25 25, 5 25, 5 5))"
        ));
        // Two geometries at once, joined by `#`: `contains` intersects their
        // results and `intersects`/`within`/`disjoint` union them.
        lines.push(format!(
            "query\tlatLonShape\t{relation}\tmultipolygon\tPOLYGON ((0 0, 5 0, 5 5, 0 5, 0 0))#POLYGON ((22 22, 27 22, 27 27, 22 27, 22 22))"
        ));
        lines.push(format!(
            "query\tlatLonShape\t{relation}\tline\tLINESTRING (5 5, 25 25)"
        ));
        lines.push(format!("query\tlatLonShape\t{relation}\tpoint\t15.0\t15.0"));
        lines.push(format!(
            "query\tlatLonShape\t{relation}\tdistance\t15.0\t15.0\t200000.0"
        ));
        lines.push(format!(
            "query\txyShape\t{relation}\tbox\t0.0\t30.0\t0.0\t30.0"
        ));
        lines.push(format!(
            "query\txyShape\t{relation}\tpolygon\tPOLYGON ((5 5, 25 5, 25 25, 5 25, 5 5))"
        ));
        lines.push(format!(
            "query\txyShape\t{relation}\tmultipolygon\tPOLYGON ((0 0, 5 0, 5 5, 0 5, 0 0))#POLYGON ((22 22, 27 22, 27 27, 22 27, 22 22))"
        ));
        lines.push(format!(
            "query\txyShape\t{relation}\tline\tLINESTRING (5 5, 25 25)"
        ));
        lines.push(format!("query\txyShape\t{relation}\tpoint\t15.0\t15.0"));
        lines.push(format!(
            "query\txyShape\t{relation}\tdistance\t15.0\t15.0\t20.0"
        ));
    }

    lines
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let first = args.get(1).map(String::as_str);
    let mut stdout = io::stdout();
    if first == Some("--generate") {
        for line in script() {
            writeln!(stdout, "{line}").map_err(other)?;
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

    let mut session = Session::default();
    for line in input.lines() {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let result = session
            .run(&parts)
            .unwrap_or_else(|_| "<error>".to_string());
        writeln!(stdout, "{line} => {result}").map_err(other)?;
    }
    Ok(())
}

fn other(error: io::Error) -> Error {
    Error::Other(error.to_string())
}

/// The documents and the answers accumulated while replaying a script.
#[derive(Default)]
struct Session {
    docs: Vec<Document>,
    current: Option<usize>,
    cached: Option<Vec<i32>>,
}

impl Session {
    fn run(&mut self, parts: &[&str]) -> Result<String> {
        match parts[0] {
            "doc" => {
                self.docs.push(Document::new());
                self.current = Some(self.docs.len() - 1);
                self.cached = None;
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
        let id = index as i32;
        let document = &mut self.docs[index];
        document.add(Field::stored("id", id.to_string()));
        let fields = match (parts[1], parts[2]) {
            ("latLonShape", "polygon") => {
                let polygon = polygon(parts[3])?;
                lat_lon_shape::polygon_indexable_fields("shape", &polygon, flag(parts, 4)?)?
            }
            ("latLonShape", "line") => {
                lat_lon_shape::line_indexable_fields("shape", &line(parts[3])?)?
            }
            ("latLonShape", "point") => lat_lon_shape::point_indexable_fields(
                "shape",
                number(parts, 3)?,
                number(parts, 4)?,
            )?,
            ("latLonPoint", "point") => lat_lon_point::point_indexable_fields(
                "shape",
                number(parts, 3)?,
                number(parts, 4)?,
            )?,
            ("xyShape", "polygon") => {
                let polygon = as_xy_polygon(&polygon(parts[3])?)?;
                xy_shape::polygon_indexable_fields("shape", &polygon, flag(parts, 4)?)?
            }
            ("xyShape", "line") => {
                let line = line(parts[3])?;
                let xy = XYLine::new(
                    line.lons().into_iter().map(|value| value as f32).collect(),
                    line.lats().into_iter().map(|value| value as f32).collect(),
                )?;
                xy_shape::line_indexable_fields("shape", &xy)?
            }
            ("xyShape", "point") => {
                let x = number(parts, 3)? as f32;
                let y = number(parts, 4)? as f32;
                xy_shape::point_indexable_fields("shape", x, y)?
            }
            ("xyPoint", "point") => xy_point::point_indexable_fields(
                "shape",
                number(parts, 3)? as f32,
                number(parts, 4)? as f32,
            )?,
            (shape, geometry) => {
                return Err(Error::illegal_argument(format!(
                    "unknown field {shape}/{geometry}"
                )));
            }
        };
        for field in fields {
            document.add(field);
        }
        self.cached = None;
        Ok(String::new())
    }

    fn query(&mut self, parts: &[&str]) -> Result<String> {
        let relation = relation(parts[2])?;
        let shape = parts[1];
        let geometry = parts[3];
        let query: Box<dyn Query> = match (shape, geometry) {
            ("latLonShape", "box") => lat_lon_shape::new_box_query(
                "shape",
                relation,
                number(parts, 4)?,
                number(parts, 5)?,
                number(parts, 6)?,
                number(parts, 7)?,
            )?,
            ("latLonShape", "polygon") => {
                lat_lon_shape::new_polygon_query("shape", relation, &[&polygon(parts[4])?])?
            }
            ("latLonShape", "multipolygon") => {
                let polygons = polygons(parts[4])?;
                let refs: Vec<&Polygon> = polygons.iter().collect();
                lat_lon_shape::new_polygon_query("shape", relation, &refs)?
            }
            ("latLonShape", "line") => {
                lat_lon_shape::new_line_query("shape", relation, &[&line(parts[4])?])?
            }
            ("latLonShape", "point") => lat_lon_shape::new_point_query(
                "shape",
                relation,
                &[(number(parts, 4)?, number(parts, 5)?)],
            )?,
            ("latLonShape", "distance") => lat_lon_shape::new_distance_query(
                "shape",
                relation,
                &[&Circle::new(
                    number(parts, 4)?,
                    number(parts, 5)?,
                    number(parts, 6)?,
                )?],
            )?,
            ("latLonPoint", "point") => lat_lon_point::new_geometry_query(
                "shape",
                relation,
                &[GeometryRef::Point(&Point::new(
                    number(parts, 4)?,
                    number(parts, 5)?,
                )?)],
            )?,
            // A box or a distance query has no relation of its own: it always
            // asks whether an indexed point is inside the region.
            ("latLonPoint", "box") => lat_lon_point::new_box_query(
                "shape",
                number(parts, 4)?,
                number(parts, 5)?,
                number(parts, 6)?,
                number(parts, 7)?,
            )?,
            ("latLonPoint", "distance") => lat_lon_point::new_distance_query(
                "shape",
                number(parts, 4)?,
                number(parts, 5)?,
                number(parts, 6)?,
            )?,
            ("latLonPoint", "polygon") => lat_lon_point::new_geometry_query(
                "shape",
                relation,
                &[GeometryRef::Polygon(&polygon(parts[4])?)],
            )?,
            ("latLonPoint", "multipolygon") => {
                let owned = polygons(parts[4])?;
                let refs: Vec<GeometryRef<'_>> = owned.iter().map(GeometryRef::Polygon).collect();
                lat_lon_point::new_geometry_query("shape", relation, &refs)?
            }
            ("latLonPoint", "rectangle") => lat_lon_point::new_geometry_query(
                "shape",
                relation,
                &[GeometryRef::Rectangle(&Rectangle::new(
                    number(parts, 4)?,
                    number(parts, 5)?,
                    number(parts, 6)?,
                    number(parts, 7)?,
                )?)],
            )?,
            ("xyShape", "box") => xy_shape::new_box_query(
                "shape",
                relation,
                number(parts, 4)? as f32,
                number(parts, 5)? as f32,
                number(parts, 6)? as f32,
                number(parts, 7)? as f32,
            )?,
            ("xyShape", "polygon") => {
                let polygon = as_xy_polygon(&polygon(parts[4])?)?;
                xy_shape::new_polygon_query("shape", relation, &[&polygon])?
            }
            ("xyShape", "multipolygon") => {
                let mut owned = Vec::new();
                for wkt in parts[4].split('#') {
                    owned.push(as_xy_polygon(&polygon(wkt)?)?);
                }
                let refs: Vec<&XYPolygon> = owned.iter().collect();
                xy_shape::new_polygon_query("shape", relation, &refs)?
            }
            ("xyShape", "line") => {
                let line = line(parts[4])?;
                let xy = XYLine::new(
                    line.lons().into_iter().map(|value| value as f32).collect(),
                    line.lats().into_iter().map(|value| value as f32).collect(),
                )?;
                xy_shape::new_line_query("shape", relation, &[&xy])?
            }
            ("xyShape", "point") => xy_shape::new_point_query(
                "shape",
                relation,
                &[(number(parts, 4)? as f32, number(parts, 5)? as f32)],
            )?,
            ("xyShape", "distance") => xy_shape::new_distance_query(
                "shape",
                relation,
                &[&XYCircle::new(
                    number(parts, 4)? as f32,
                    number(parts, 5)? as f32,
                    number(parts, 6)? as f32,
                )?],
            )?,
            // A cartesian point query has no relation either; the relation the
            // script names is ignored.
            ("xyPoint", "box") => xy_point::new_box_query(
                "shape",
                number(parts, 4)? as f32,
                number(parts, 5)? as f32,
                number(parts, 6)? as f32,
                number(parts, 7)? as f32,
            )?,
            ("xyPoint", "distance") => xy_point::new_distance_query(
                "shape",
                number(parts, 4)? as f32,
                number(parts, 5)? as f32,
                number(parts, 6)? as f32,
            )?,
            ("xyPoint", "polygon") => {
                let polygon = as_xy_polygon(&polygon(parts[4])?)?;
                xy_point::new_polygon_query("shape", &[&polygon])?
            }
            ("xyPoint", "multipolygon") => {
                let mut owned = Vec::new();
                for wkt in parts[4].split('#') {
                    owned.push(as_xy_polygon(&polygon(wkt)?)?);
                }
                let refs: Vec<&XYPolygon> = owned.iter().collect();
                xy_point::new_polygon_query("shape", &refs)?
            }
            (shape, geometry) => {
                return Err(Error::illegal_argument(format!(
                    "unknown query {shape}/{geometry}"
                )));
            }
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

    fn reader(&mut self) -> Result<IndexReader> {
        let directory = RamDirectory::new();
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        for document in &self.docs {
            writer.add_document(document.clone())?;
        }
        writer.commit()?;
        writer.close()?;
        self.cached = None;
        IndexReader::open(Box::new(directory))
    }
}

fn relation(name: &str) -> Result<QueryRelation> {
    match name {
        "intersects" => Ok(QueryRelation::Intersects),
        "within" => Ok(QueryRelation::Within),
        "disjoint" => Ok(QueryRelation::Disjoint),
        "contains" => Ok(QueryRelation::Contains),
        other => Err(Error::illegal_argument(format!("unknown relation {other}"))),
    }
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

/// Splits a `#`-joined list of polygon WKTs into the polygons it names.
fn polygons(wkts: &str) -> Result<Vec<Polygon>> {
    wkts.split('#').map(polygon).collect()
}

fn line(wkt: &str) -> Result<ruscene::geo::Line> {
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
