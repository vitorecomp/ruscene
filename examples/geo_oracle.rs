//! Diffs ruscene's geo port against Lucene's own implementation.
//!
//! Run with `--generate` to print the shared script of cases, or pass a script
//! path to replay it. The Java oracle reads the same script, so diffing the two
//! outputs checks the port — down to the raw bits of every float.

use std::io::{self, Read, Write};

use ruscene::error::Result;
use ruscene::geo::component_tree;
use ruscene::geo::{
    Circle, Component2D, Geometry, Line, MAX_LON_ENCODED, MIN_LON_ENCODED, Point, Polygon,
    Rectangle, ShapeType, Triangle, WithinRelation, WktShape, XYCircle, XYLine, XYPoint, XYPolygon,
    XYRectangle, create_component_predicate, create_distance_predicate, decode_latitude,
    decode_longitude, distance_query_sort_key, encode_latitude, encode_latitude_ceil,
    encode_longitude, encode_longitude_ceil, line_crosses_line, line_crosses_line_with_boundary,
    line_overlap_line, parse_wkt, parse_wkt_expected, relate, tessellate, tessellate_xy,
};
use ruscene::index::Relation;
use ruscene::util::sloppy_math::{
    asin, cos, haversin_meters, haversin_meters_from_sort_key, haversin_sort_key, sin,
};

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

    /// A double in `0..1`.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// A double in `min..max`.
    fn range(&mut self, min: f64, max: f64) -> f64 {
        min + self.unit() * (max - min)
    }
}

/// Formats a double so that both Java and Rust parse it to the same bits.
fn d(value: f64) -> String {
    format!("{value:.17e}")
}

/// The script of cases both implementations are run over.
fn script() -> Vec<Vec<String>> {
    let mut cases: Vec<Vec<String>> = Vec::new();
    macro_rules! push {
        ([$($part:expr),* $(,)?]) => {
            cases.push(vec![$($part.to_string()),*]);
        };
    }

    let mut rng = Lcg::new(0x5EED_1234_ABCD_0001);

    // Distances.
    for _ in 0..40 {
        let lat1 = rng.range(-89.9, 89.9);
        let lon1 = rng.range(-179.9, 179.9);
        let lat2 = rng.range(-89.9, 89.9);
        let lon2 = rng.range(-179.9, 179.9);
        push!(["haversinSortKey", &d(lat1), &d(lon1), &d(lat2), &d(lon2),]);
        push!(["haversinMeters", &d(lat1), &d(lon1), &d(lat2), &d(lon2),]);
    }
    for key in [0.0, 1e-12, 0.5, 1.0, 2.0, 4.0, 1e-3] {
        push!(["haversinMetersFromKey", &d(key)]);
    }

    // Trigonometry.
    let mut trig_inputs = vec![0.0, 1.0, -1.0, 0.5, -0.5, 2.0, -2.0, 1e-8, 1e8];
    for _ in 0..60 {
        trig_inputs.push(rng.range(-10.0, 10.0));
    }
    for value in &trig_inputs {
        push!(["cos", &d(*value)]);
        push!(["asin", &d(*value)]);
        push!(["sin", &d(*value)]);
    }
    for value in [
        0.999_999_999,
        0.999_999_99,
        -0.999_999_999,
        1.0,
        -1.0,
        1.000_000_1,
    ] {
        push!(["asin", &d(value)]);
    }

    // Distance sort keys.
    for radius in [
        0.0,
        1.0,
        100.0,
        5_000.5,
        1e6,
        1e7,
        2.0e7,
        1e9,
        1e18,
        f64::MAX,
    ] {
        push!(["distanceQuerySortKey", &d(radius)]);
    }
    push!(["axisLatError"]);

    // Coordinate encoding.
    let latitudes = [
        -90.0,
        -89.999_999,
        -45.0,
        -0.000_001,
        0.0,
        0.000_001,
        45.0,
        89.999_999,
        90.0,
    ];
    for lat in latitudes {
        push!(["encodeLat", &d(lat)]);
        push!(["encodeLatCeil", &d(lat)]);
    }
    let longitudes = [
        -180.0,
        -179.999_999,
        -90.0,
        -0.000_001,
        0.0,
        0.000_001,
        90.0,
        179.999_999,
        180.0,
    ];
    for lon in longitudes {
        push!(["encodeLon", &d(lon)]);
        push!(["encodeLonCeil", &d(lon)]);
    }
    for _ in 0..40 {
        push!(["encodeLat", &d(rng.range(-90.0, 90.0))]);
        push!(["encodeLon", &d(rng.range(-180.0, 180.0))]);
    }
    push!(["minLonEncoded"]);
    push!(["maxLonEncoded"]);

    let mut encoded: Vec<i32> = vec![i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX];
    for _ in 0..30 {
        encoded.push(rng.next_u64() as i32);
    }
    for value in &encoded {
        push!(["decodeLat", &value.to_string()]);
        push!(["decodeLon", &value.to_string()]);
    }

    // Cartesian encoding.
    let xy_values = [
        -3.402_823_5e38_f32,
        -1e30,
        -1.5,
        -0.0,
        0.0,
        1.5,
        1e30,
        3.402_823_5e38,
    ];
    for value in xy_values {
        push!(["xyEncode", &format!("{value:e}")]);
    }
    for value in &encoded {
        push!(["xyDecode", &value.to_string()]);
    }

    // Orientation and line relations.
    let mut orient_cases: Vec<[f64; 6]> = vec![
        [0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
        [0.0, 0.0, 1.0, 1.0, 2.0, 2.0],
        [0.0, 0.0, 2.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 2.0, 0.0, 1.0, 2.0],
        [0.0, 0.0, 1.0, 1.0, 2.0, 2.0],
        [0.0, 0.0, 2.0, 2.0, 0.0, 2.0],
    ];
    for _ in 0..30 {
        orient_cases.push([
            rng.range(-5.0, 5.0),
            rng.range(-5.0, 5.0),
            rng.range(-5.0, 5.0),
            rng.range(-5.0, 5.0),
            rng.range(-5.0, 5.0),
            rng.range(-5.0, 5.0),
        ]);
    }
    for case in &orient_cases {
        push!([
            "orient",
            &d(case[0]),
            &d(case[1]),
            &d(case[2]),
            &d(case[3]),
            &d(case[4]),
            &d(case[5])
        ]);
    }

    let mut lines: Vec<[f64; 8]> = vec![
        [0.0, 0.0, 2.0, 2.0, 0.0, 2.0, 2.0, 0.0],
        [0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 1.0, 2.0],
        [0.0, 0.0, 0.0, 2.0, 1.0, 0.0, 1.0, 2.0],
        [0.0, 0.0, 2.0, 2.0, 2.0, 2.0, 4.0, 4.0],
    ];
    for _ in 0..30 {
        let mut case = [0.0; 8];
        for slot in &mut case {
            *slot = rng.range(-5.0, 5.0);
        }
        lines.push(case);
    }
    for case in &lines {
        let args: Vec<String> = case.iter().map(|value| d(*value)).collect();
        let mut refs = vec!["lineCrosses".to_string()];
        refs.extend(args.clone());
        cases.push(refs);
        let mut refs = vec!["lineCrossesBoundary".to_string()];
        refs.extend(args.clone());
        cases.push(refs);
        let mut refs = vec!["lineOverlap".to_string()];
        refs.extend(args);
        cases.push(refs);
    }

    // Box/query relations.
    let mut relates: Vec<[f64; 8]> = vec![
        [-0.000_1, 0.000_1, -0.000_1, 0.000_1, 0.0, 0.0, 1e-4, 0.0],
        [10.0, 10.1, 10.0, 10.1, 0.0, 0.0, 1e-4, 0.0],
    ];
    for _ in 0..40 {
        let min_lat = rng.range(-80.0, 80.0);
        let min_lon = rng.range(-179.0, 179.0);
        relates.push([
            min_lat,
            min_lat + rng.range(0.0, 5.0),
            min_lon,
            min_lon + rng.range(0.0, 5.0),
            rng.range(-85.0, 85.0),
            rng.range(-179.5, 179.5),
            rng.range(0.0, 0.01),
            rng.range(-10.0, 10.0),
        ]);
    }
    for case in &relates {
        let mut parts = vec!["relate".to_string()];
        parts.extend(case.iter().map(|value| d(*value)));
        cases.push(parts);
    }

    // Circles.
    let mut circles: Vec<(f64, f64, f64)> = vec![
        (0.0, 0.0, 111_000.0),
        (40.0, -3.0, 111_000.0),
        (89.0, 0.0, 500_000.0),
        (-89.5, 179.0, 250_000.0),
        (0.0, 179.9, 50_000.0),
        (51.5074, -0.1278, 1_000.0),
    ];
    for _ in 0..20 {
        circles.push((
            rng.range(-89.0, 89.0),
            rng.range(-179.9, 179.9),
            rng.range(1.0, 500_000.0),
        ));
    }
    for (lat, lon, radius) in &circles {
        push!(["axisLat", &d(*lat), &d(*radius)]);
        push!(["rectFromPointDistance", &d(*lat), &d(*lon), &d(*radius)]);
    }

    // Distance predicates, each probed at a handful of encoded points.
    let mut probes: Vec<i32> = vec![i32::MIN, -1, 0, 1, i32::MAX];
    for _ in 0..25 {
        probes.push(rng.next_u64() as i32);
    }
    for (lat, lon, radius) in circles.iter().take(12) {
        for _ in 0..8 {
            let plat = rng.next_u64() as i32;
            let plon = rng.next_u64() as i32;
            push!([
                "distPredTest",
                &d(*lat),
                &d(*lon),
                &d(*radius),
                &plat.to_string(),
                &plon.to_string(),
            ]);
        }
    }
    for probe in &probes {
        push!([
            "distPredTest",
            &d(0.0),
            &d(0.0),
            &d(100_000.0),
            &probe.to_string(),
            &probe.to_string(),
        ]);
    }

    // Geometry components: leaf shapes and combined trees.
    let shapes: Vec<String> = vec![
        "point:0.5,0.5".to_string(),
        "point:89.999999,179.999999".to_string(),
        "point:-90,-180".to_string(),
        "xyPoint:0.5,0.5".to_string(),
        "rect:0,1,0,1".to_string(),
        "rect:-10,10,-20,20".to_string(),
        "rect:0,1,179,-179".to_string(),
        "rect:80,90,-180,180".to_string(),
        "xyRect:0,1,0,1".to_string(),
        "xyRect:-5,5,-5,5".to_string(),
        "line:0,0,0,1".to_string(),
        "line:0,0,1,1,2,0".to_string(),
        "xyLine:0,0,1,1".to_string(),
        "poly:0,0,0,4,4,4,4,0,0,0".to_string(),
        "poly:0,0,0,4,4,4,4,0,0,0|1,1,1,3,3,3,3,1,1,1".to_string(),
        "xyPoly:0,0,0,4,4,4,4,0,0,0".to_string(),
        "tree:rect:0,1,0,1;rect:2,3,2,3".to_string(),
        "tree:point:-89,0;rect:0,1,0,1;poly:0,0,0,4,4,4,4,0,0,0".to_string(),
        "circle:0,0,100000".to_string(),
        "circle:45,45,500000".to_string(),
        "circle:0,179,200000".to_string(),
        "xyCircle:0,0,1".to_string(),
    ];
    // `within_*` needs a single component, so dateline and tree shapes are left
    // out: both sides reject them.
    let within_shapes: Vec<String> = vec![
        "point:0.5,0.5".to_string(),
        "xyPoint:0.5,0.5".to_string(),
        "rect:0,1,0,1".to_string(),
        "xyRect:0,1,0,1".to_string(),
        "line:0,0,1,1,2,0".to_string(),
        "xyLine:0,0,1,1".to_string(),
        "poly:0,0,0,4,4,4,4,0,0,0".to_string(),
        "poly:0,0,0,4,4,4,4,0,0,0|1,1,1,3,3,3,3,1,1,1".to_string(),
        "xyPoly:0,0,0,4,4,4,4,0,0,0".to_string(),
        "circle:0,0,100000".to_string(),
        "circle:0,179,200000".to_string(),
        "xyCircle:0,0,1".to_string(),
    ];

    // Query boxes: some that sit inside, outside and across the shapes, then
    // random ones.
    let mut boxes: Vec<[f64; 4]> = vec![
        [-0.5, 0.5, -0.5, 0.5],
        [0.4, 0.6, 0.4, 0.6],
        [2.0, 3.0, 2.0, 2.9],
        [-1.0, 0.5, -1.0, 0.5],
        [179.4, 179.9, 0.2, 0.8],
        [-179.9, -179.4, 0.2, 0.8],
        [1.0, 3.0, 1.0, 3.0],
        [0.0, 4.0, 0.0, 4.0],
    ];
    for _ in 0..8 {
        let x = rng.range(-5.0, 5.0);
        let y = rng.range(-5.0, 5.0);
        boxes.push([x, x + rng.range(0.0, 2.0), y, y + rng.range(0.0, 2.0)]);
    }

    for shape in &shapes {
        push!(["c2dBounds", shape]);
        for box_ in &boxes {
            let (min_x, max_x, min_y, max_y) = (box_[0], box_[1], box_[2], box_[3]);
            push!([
                "c2dRelate",
                shape,
                &d(min_x),
                &d(max_x),
                &d(min_y),
                &d(max_y)
            ]);
            push!([
                "c2dContains",
                shape,
                &d((min_x + max_x) / 2.0),
                &d((min_y + max_y) / 2.0)
            ]);
            // A segment and a triangle inside the box.
            let a_x = rng.range(min_x, max_x);
            let a_y = rng.range(min_y, max_y);
            let b_x = rng.range(min_x, max_x);
            let b_y = rng.range(min_y, max_y);
            let c_x = rng.range(min_x, max_x);
            let c_y = rng.range(min_y, max_y);
            push!([
                "c2dIntersectsLine",
                shape,
                &d(min_x),
                &d(max_x),
                &d(min_y),
                &d(max_y),
                &d(a_x),
                &d(a_y),
                &d(b_x),
                &d(b_y)
            ]);
            push!([
                "c2dContainsLine",
                shape,
                &d(min_x),
                &d(max_x),
                &d(min_y),
                &d(max_y),
                &d(a_x),
                &d(a_y),
                &d(b_x),
                &d(b_y)
            ]);
            push!([
                "c2dIntersectsTriangle",
                shape,
                &d(min_x),
                &d(max_x),
                &d(min_y),
                &d(max_y),
                &d(a_x),
                &d(a_y),
                &d(b_x),
                &d(b_y),
                &d(c_x),
                &d(c_y)
            ]);
            push!([
                "c2dContainsTriangle",
                shape,
                &d(min_x),
                &d(max_x),
                &d(min_y),
                &d(max_y),
                &d(a_x),
                &d(a_y),
                &d(b_x),
                &d(b_y),
                &d(c_x),
                &d(c_y)
            ]);
        }
    }

    // The within relations, on shapes that are a single component.
    let mut within_boxes: Vec<[f64; 4]> = vec![
        [-0.5, 0.5, -0.5, 0.5],
        [0.2, 0.8, 0.2, 0.8],
        [1.0, 3.0, 1.0, 3.0],
        [10.0, 11.0, 10.0, 11.0],
        [-0.5, 2.5, -0.5, 2.5],
    ];
    for _ in 0..5 {
        let x = rng.range(-3.0, 3.0);
        let y = rng.range(-3.0, 3.0);
        within_boxes.push([x, x + rng.range(0.0, 2.0), y, y + rng.range(0.0, 2.0)]);
    }
    for shape in &within_shapes {
        for box_ in &within_boxes {
            let (min_x, max_x, min_y, max_y) = (box_[0], box_[1], box_[2], box_[3]);
            let a_x = rng.range(min_x, max_x);
            let a_y = rng.range(min_y, max_y);
            let b_x = rng.range(min_x, max_x);
            let b_y = rng.range(min_y, max_y);
            let c_x = rng.range(min_x, max_x);
            let c_y = rng.range(min_y, max_y);
            push!([
                "c2dWithinPoint",
                shape,
                &d((min_x + max_x) / 2.0),
                &d((min_y + max_y) / 2.0)
            ]);
            for owned in ["true", "false"] {
                push!([
                    "c2dWithinLine",
                    shape,
                    &d(min_x),
                    &d(max_x),
                    &d(min_y),
                    &d(max_y),
                    &d(a_x),
                    &d(a_y),
                    owned,
                    &d(b_x),
                    &d(b_y)
                ]);
                push!([
                    "c2dWithinTriangle",
                    shape,
                    &d(min_x),
                    &d(max_x),
                    &d(min_y),
                    &d(max_y),
                    &d(a_x),
                    &d(a_y),
                    owned,
                    &d(b_x),
                    &d(b_y),
                    owned,
                    &d(c_x),
                    &d(c_y),
                    owned
                ]);
            }
        }
    }

    // The component predicate reads encoded points directly.
    let mut encoded_points: Vec<(i32, i32)> = Vec::new();
    for lat in [-90.0, -45.0, 0.0, 45.0, 89.999999, 90.0] {
        for lon in [-180.0, -90.0, 0.0, 90.0, 179.999999, 179.4, -179.4] {
            encoded_points.push((
                encode_latitude(lat).unwrap(),
                encode_longitude(lon).unwrap(),
            ));
        }
    }
    for _ in 0..40 {
        let lat = rng.range(-90.0, 90.0);
        let lon = rng.range(-180.0, 180.0);
        encoded_points.push((
            encode_latitude(lat).unwrap(),
            encode_longitude(lon).unwrap(),
        ));
    }
    for shape in &shapes {
        for (lat, lon) in &encoded_points {
            push!(["c2dPredTest", shape, &lat.to_string(), &lon.to_string()]);
        }
    }

    // WKT parsing.
    let wkts = [
        "POINT (30 10)",
        "POINT (30 10 5)",
        "POINT EMPTY",
        "POINT(30 10)",
        "point (30 10)",
        "multipoint (10 40, 40 30, 20 20, 30 10)",
        "MULTIPOINT ((10 40), (40 30), (20 20), (30 10))",
        "MULTIPOINT EMPTY",
        "LINESTRING (30 10, 10 30, 40 40)",
        "LINESTRING EMPTY",
        "LINESTRING (30 10, 10 30)",
        "MULTILINESTRING ((10 10, 20 20, 10 40), (40 40, 30 30, 40 20, 30 10))",
        "MULTILINESTRING EMPTY",
        "POLYGON ((30 10, 40 40, 20 40, 10 20, 30 10))",
        "POLYGON ((35 10, 45 45, 15 40, 10 20, 35 10), (20 30, 35 35, 30 20, 20 30))",
        "POLYGON EMPTY",
        "MULTIPOLYGON (((30 20, 45 40, 10 40, 30 20)), ((15 5, 40 10, 10 20, 5 10, 15 5)))",
        "MULTIPOLYGON EMPTY",
        "BBOX (10 20 40 30)",
        "BBOX (10, 20, 40, 30)",
        "ENVELOPE (10, 20, 40, 30)",
        "GEOMETRYCOLLECTION (POINT (40 10), LINESTRING (10 10, 20 20, 10 40), POLYGON ((40 40, 20 45, 45 30, 40 40)))",
        "GEOMETRYCOLLECTION EMPTY",
        "GEOMETRYCOLLECTION (POINT EMPTY)",
        "POINT (30 10) # a trailing comment",
        "LINESTRING (30 10, 10 30) # comment",
        "POINT (30)",
        "FOO (30 10)",
        "POINT (30 10) EXTRA",
        "LINESTRING (30 10, 10 30, 40)",
        "POLYGON ((30 10, 40 40, 20 40, 10 20))",
        "POINT (NaN 10)",
    ];
    for wkt in wkts {
        push!(["wktParse", wkt]);
    }

    // GeoJSON parsing.
    let geojsons = [
        r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]}"#,
        r#"{ "type" : "Polygon" , "coordinates" : [ [ [100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0] ] , [ [100.2,0.2],[100.8,0.2],[100.8,0.8],[100.2,0.8],[100.2,0.2] ] ] }"#,
        r#"{"coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]],"type":"Polygon"}"#,
        r#"{"type":"MultiPolygon","coordinates":[[[[102.0,2.0],[103.0,2.0],[103.0,3.0],[102.0,3.0],[102.0,2.0]]],[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]],[[100.2,0.2],[100.8,0.2],[100.8,0.8],[100.2,0.8],[100.2,0.2]]]]}"#,
        r#"{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]},"properties":{"prop0":"value0","prop1":{"this":"that"}}}"#,
        r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]},"properties":{}}]}"#,
        r#"{"type":"Polygon","crs":{"type":"name","properties":{"name":"urn:ogc:def:crs:OGC:1.3:CRS84"}},"coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]}"#,
        r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]],"properties":{"a":"\u0041","b":"x\\y"}}"#,
        r#"{"type":"Point","coordinates":[100.0,0.0]}"#,
        r#"{"type":"Polygon"}"#,
        r#"{"coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]}"#,
        r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]],"extra":{"type":"Polygon"}}"#,
        r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0]]]}"#,
        r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]} trailing"#,
        r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]],"properties":{"p":true,"q":false,"r":null}}"#,
    ];
    for geojson in geojsons {
        push!(["geojsonParse", geojson]);
    }

    // Tessellation: simple polygons, holes, shared-vertex holes, an illegal
    // hole, and rings large enough to switch to z-order sorting.
    let wkt_polygons = [
        "POLYGON ((30 10, 40 40, 20 40, 10 20, 30 10))",
        "POLYGON ((35 10, 45 45, 15 40, 10 20, 35 10), (20 30, 35 35, 30 20, 20 30))",
        "POLYGON ((0 0, 10 0, 10 10, 0 10, 0 0), (1 1, 8 1, 8 8, 1 8, 1 1))",
        "POLYGON ((0 0, 10 0, 10 10, 0 10, 0 0), (0 0, 5 0, 5 5, 0 5, 0 0))",
        "POLYGON ((0 0, 10 0, 10 10, 0 10, 0 0), (20 20, 25 20, 25 25, 20 25, 20 20))",
        "POLYGON ((-170 0, 170 0, 170 5, -170 5, -170 0))",
        "POLYGON ((30 10, 40 40, 20 40, 10 20, 30 10), \
         (20 30, 35 35, 30 20, 20 30), (25 15, 28 15, 28 18, 25 18, 25 15))",
        "POLYGON ((0 0, 30 0, 30 30, 20 30, 20 10, 10 10, 10 30, 0 30, 0 0))",
    ];
    for wkt in wkt_polygons {
        for check in ["false", "true"] {
            push!(["tessellate", wkt, check]);
        }
    }

    // Ring sizes straddling the z-order threshold.
    for points in [40usize, 90usize, 200usize] {
        let mut ring = String::new();
        let mut first = String::new();
        for i in 0..points {
            if i > 0 {
                ring.push_str(", ");
            }
            let theta = std::f64::consts::TAU * i as f64 / points as f64;
            let point = format!("{} {}", d(20.0 * theta.cos()), d(10.0 * theta.sin()));
            if i == 0 {
                first.clone_from(&point);
            }
            ring.push_str(&point);
        }
        ring.push_str(", ");
        ring.push_str(&first);
        let wkt = format!("POLYGON (({ring}))");
        for check in ["false", "true"] {
            push!(["tessellate", &wkt, check]);
        }
        push!(["tessellateXy", &wkt, "true"]);
    }

    push!([
        "tessellateMulti",
        "MULTIPOLYGON (((30 20, 45 40, 10 40, 30 20)), ((15 5, 40 10, 10 20, 5 10, 15 5)))",
        "true"
    ]);

    cases
}

/// Formats a float result as its raw bits, matching the Java oracle.
fn f(value: f64) -> String {
    format!("f:{:x}", value.to_bits())
}

/// Formats an int result.
fn i(value: i64) -> String {
    format!("i:{value}")
}

/// Formats a boolean result.
fn b(value: bool) -> String {
    format!("b:{value}")
}

/// Formats a relation result by its name.
fn r(relation: Relation) -> String {
    let name = match relation {
        Relation::CellInsideQuery => "CELL_INSIDE_QUERY",
        Relation::CellOutsideQuery => "CELL_OUTSIDE_QUERY",
        Relation::CellCrossesQuery => "CELL_CROSSES_QUERY",
    };
    format!("r:{name}")
}

/// Parses an argument as a double.
fn arg_d(parts: &[&str], index: usize) -> f64 {
    parts[index].parse().unwrap_or(f64::NAN)
}

/// Parses an argument as an int.
fn arg_i(parts: &[&str], index: usize) -> i32 {
    parts[index].parse().unwrap_or(0)
}

/// Parses an argument as a float.
fn arg_f(parts: &[&str], index: usize) -> f32 {
    parts[index].parse().unwrap_or(f32::NAN)
}

/// Parses an argument as a boolean.
fn arg_bool(parts: &[&str], index: usize) -> bool {
    parts[index] == "true"
}

/// Formats a within relation by its name.
fn w(relation: WithinRelation) -> String {
    format!("w:{}", relation.name())
}

/// Parses a comma-separated list of doubles.
fn parse_doubles(list: &str) -> Vec<f64> {
    list.split(',')
        .map(|part| part.parse().unwrap_or(f64::NAN))
        .collect()
}

/// Parses a comma-separated list of floats.
fn parse_f32s(list: &str) -> Vec<f32> {
    list.split(',')
        .map(|part| part.parse().unwrap_or(f32::NAN))
        .collect()
}

/// The even-indexed elements.
fn evens<T: Copy>(values: &[T]) -> Vec<T> {
    values.iter().step_by(2).copied().collect()
}

/// The odd-indexed elements.
fn odds<T: Copy>(values: &[T]) -> Vec<T> {
    values.iter().skip(1).step_by(2).copied().collect()
}

/// Builds the component a shape spec describes, mirroring the Java `Shapes`.
///
/// The grammar is `<kind>:<args>`, where the args are comma-separated numbers;
/// polygon segments are separated by `|` (shell first, then holes) and combined
/// shapes by `;` under a `tree:` prefix.
fn build_shape(spec: &str) -> Result<Box<dyn Component2D>> {
    if let Some(rest) = spec.strip_prefix("tree:") {
        let mut components = Vec::new();
        for part in rest.split(';') {
            components.push(build_shape(part)?);
        }
        return Ok(component_tree::create(components));
    }
    let (kind, rest) = spec.split_once(':').ok_or_else(|| {
        ruscene::error::Error::illegal_argument(format!("missing ':' in shape spec: {spec}"))
    })?;
    match kind {
        "point" => {
            let v = parse_doubles(rest);
            Point::new(v[0], v[1])?.to_component_2d()
        }
        "xyPoint" => {
            let v = parse_f32s(rest);
            XYPoint::new(v[0], v[1])?.to_component_2d()
        }
        "rect" => {
            let v = parse_doubles(rest);
            Rectangle::new(v[0], v[1], v[2], v[3])?.to_component_2d()
        }
        "xyRect" => {
            let v = parse_f32s(rest);
            XYRectangle::new(v[0], v[1], v[2], v[3])?.to_component_2d()
        }
        "line" => {
            let v = parse_doubles(rest);
            Line::new(evens(&v), odds(&v))?.to_component_2d()
        }
        "xyLine" => {
            let v = parse_f32s(rest);
            XYLine::new(evens(&v), odds(&v))?.to_component_2d()
        }
        "poly" => {
            let segments: Vec<&str> = rest.split('|').collect();
            let mut holes = Vec::new();
            for segment in &segments[1..] {
                let v = parse_doubles(segment);
                holes.push(Polygon::new(evens(&v), odds(&v), Vec::new())?);
            }
            let shell = parse_doubles(segments[0]);
            Polygon::new(evens(&shell), odds(&shell), holes)?.to_component_2d()
        }
        "xyPoly" => {
            let segments: Vec<&str> = rest.split('|').collect();
            let mut holes = Vec::new();
            for segment in &segments[1..] {
                let v = parse_f32s(segment);
                holes.push(XYPolygon::new(evens(&v), odds(&v), Vec::new())?);
            }
            let shell = parse_f32s(segments[0]);
            XYPolygon::new(evens(&shell), odds(&shell), holes)?.to_component_2d()
        }
        "circle" => {
            let v = parse_doubles(rest);
            Circle::new(v[0], v[1], v[2])?.to_component_2d()
        }
        "xyCircle" => {
            let v = parse_f32s(rest);
            XYCircle::new(v[0], v[1], v[2])?.to_component_2d()
        }
        _ => Err(ruscene::error::Error::illegal_argument(format!(
            "unknown shape kind: {kind}"
        ))),
    }
}

/// Runs `f` against the shape a spec describes, or reports `<error>` when the
/// shape cannot be built.
fn with_shape(spec: &str, f: impl FnOnce(&dyn Component2D) -> String) -> String {
    match build_shape(spec) {
        Ok(component) => f(component.as_ref()),
        Err(_) => "<error>".to_string(),
    }
}

/// Formats a double as its raw bits, matching the Java oracle.
fn hex_f64(value: f64) -> String {
    format!("{:x}", value.to_bits())
}

/// Formats a vector of doubles as comma-separated raw bits.
fn bits(values: &[f64]) -> String {
    values
        .iter()
        .map(|value| hex_f64(*value))
        .collect::<Vec<_>>()
        .join(",")
}

/// Renders a polygon ring set, matching the Java `polygonDump`.
fn polygon_dump(polygon: &Polygon) -> String {
    let mut dump = format!(
        "poly:{}|{}",
        bits(&polygon.poly_lons()),
        bits(&polygon.poly_lats())
    );
    if !polygon.holes().is_empty() {
        dump.push('[');
        for (index, hole) in polygon.holes().iter().enumerate() {
            if index > 0 {
                dump.push(';');
            }
            dump.push_str(&format!(
                "{}|{}",
                bits(&hole.poly_lons()),
                bits(&hole.poly_lats())
            ));
        }
        dump.push(']');
    }
    dump
}

/// Renders a parsed WKT shape, matching the Java `wktDump`.
fn wkt_dump(shape: &Option<WktShape>) -> String {
    match shape {
        None => "empty".to_string(),
        Some(WktShape::Point(point)) => format!("pt:{},{}", hex_f64(point[0]), hex_f64(point[1])),
        Some(WktShape::MultiPoint(points)) => {
            let inner = points
                .iter()
                .map(|point| format!("{},{}", hex_f64(point[0]), hex_f64(point[1])))
                .collect::<Vec<_>>()
                .join(";");
            format!("mpt:{inner}")
        }
        Some(WktShape::Line(line)) => {
            format!("line:{}|{}", bits(&line.lons()), bits(&line.lats()))
        }
        Some(WktShape::MultiLine(lines)) => {
            let inner = lines
                .iter()
                .map(|line| format!("line:{}|{}", bits(&line.lons()), bits(&line.lats())))
                .collect::<Vec<_>>()
                .join(";");
            format!("mls:{inner}")
        }
        Some(WktShape::Polygon(polygon)) => polygon_dump(polygon),
        Some(WktShape::MultiPolygon(polygons)) => {
            let inner = polygons
                .iter()
                .map(polygon_dump)
                .collect::<Vec<_>>()
                .join(";");
            format!("mpoly:{inner}")
        }
        Some(WktShape::Rectangle(rectangle)) => format!(
            "rect:{},{},{},{}",
            hex_f64(rectangle.min_lat),
            hex_f64(rectangle.max_lat),
            hex_f64(rectangle.min_lon),
            hex_f64(rectangle.max_lon)
        ),
        Some(WktShape::GeometryCollection(shapes)) => {
            let inner = shapes.iter().map(wkt_dump).collect::<Vec<_>>().join(";");
            format!("gc:{inner}")
        }
    }
}

/// Parses a boolean oracle argument.
fn parse_bool(text: &str) -> bool {
    text == "true"
}

/// The single polygon a WKT `POLYGON` describes.
fn wkt_polygon(wkt: &str) -> std::result::Result<Polygon, String> {
    match parse_wkt_expected(wkt, Some(ShapeType::Polygon)) {
        Ok(Some(WktShape::Polygon(polygon))) => Ok(polygon),
        _ => Err("not a polygon".to_string()),
    }
}

/// The polygons a WKT `MULTIPOLYGON` describes.
fn wkt_multi_polygon(wkt: &str) -> std::result::Result<Vec<Polygon>, String> {
    match parse_wkt_expected(wkt, Some(ShapeType::MultiPolygon)) {
        Ok(Some(WktShape::MultiPolygon(polygons))) => Ok(polygons),
        _ => Err("not a multipolygon".to_string()),
    }
}

/// Reinterprets a WKT polygon's `(lon, lat)` pairs as cartesian `(x, y)`.
fn wkt_xy_polygon(wkt: &str) -> std::result::Result<XYPolygon, String> {
    let polygon = wkt_polygon(wkt)?;
    let mut holes = Vec::with_capacity(polygon.num_holes());
    for hole in polygon.holes() {
        holes.push(
            XYPolygon::new(
                hole.poly_lons().into_iter().map(|v| v as f32).collect(),
                hole.poly_lats().into_iter().map(|v| v as f32).collect(),
                Vec::new(),
            )
            .map_err(|error| error.to_string())?,
        );
    }
    XYPolygon::new(
        polygon.poly_lons().into_iter().map(|v| v as f32).collect(),
        polygon.poly_lats().into_iter().map(|v| v as f32).collect(),
        holes,
    )
    .map_err(|error| error.to_string())
}

/// Renders a tessellation the way the Java oracle does.
fn triangle_dump(triangles: &[Triangle]) -> String {
    let mut parts = Vec::with_capacity(triangles.len());
    for triangle in triangles {
        let mut row = String::new();
        for vertex in 0..3 {
            if vertex > 0 {
                row.push(';');
            }
            row.push_str(&format!(
                "{},{},{}",
                triangle.encoded_x(vertex),
                triangle.encoded_y(vertex),
                i32::from(triangle.is_edge_from_polygon(vertex))
            ));
        }
        parts.push(row);
    }
    parts.join("|")
}

/// Computes one case, mirroring the Java oracle.
fn run(parts: &[&str]) -> Result<String> {
    let command = parts[0];
    Ok(match command {
        "haversinSortKey" => f(haversin_sort_key(
            arg_d(parts, 1),
            arg_d(parts, 2),
            arg_d(parts, 3),
            arg_d(parts, 4),
        )),
        "haversinMeters" => f(haversin_meters(
            arg_d(parts, 1),
            arg_d(parts, 2),
            arg_d(parts, 3),
            arg_d(parts, 4),
        )),
        "haversinMetersFromKey" => f(haversin_meters_from_sort_key(arg_d(parts, 1))),
        "cos" => f(cos(arg_d(parts, 1))),
        "asin" => f(asin(arg_d(parts, 1))),
        "sin" => f(sin(arg_d(parts, 1))),
        "distanceQuerySortKey" => f(distance_query_sort_key(arg_d(parts, 1))),
        "encodeLat" => match encode_latitude(arg_d(parts, 1)) {
            Ok(value) => i(i64::from(value)),
            Err(_) => "<error>".to_string(),
        },
        "encodeLatCeil" => match encode_latitude_ceil(arg_d(parts, 1)) {
            Ok(value) => i(i64::from(value)),
            Err(_) => "<error>".to_string(),
        },
        "encodeLon" => match encode_longitude(arg_d(parts, 1)) {
            Ok(value) => i(i64::from(value)),
            Err(_) => "<error>".to_string(),
        },
        "encodeLonCeil" => match encode_longitude_ceil(arg_d(parts, 1)) {
            Ok(value) => i(i64::from(value)),
            Err(_) => "<error>".to_string(),
        },
        "decodeLat" => f(decode_latitude(arg_i(parts, 1))),
        "decodeLon" => f(decode_longitude(arg_i(parts, 1))),
        "minLonEncoded" => i(i64::from(MIN_LON_ENCODED)),
        "maxLonEncoded" => i(i64::from(MAX_LON_ENCODED)),
        "xyEncode" => match ruscene::geo::xy_encoding_utils::encode(arg_f(parts, 1)) {
            Ok(value) => i(i64::from(value)),
            Err(_) => "<error>".to_string(),
        },
        "xyDecode" => f(f64::from(ruscene::geo::xy_encoding_utils::decode(arg_i(
            parts, 1,
        )))),
        "orient" => i(i64::from(ruscene::geo::orient(
            arg_d(parts, 1),
            arg_d(parts, 2),
            arg_d(parts, 3),
            arg_d(parts, 4),
            arg_d(parts, 5),
            arg_d(parts, 6),
        ))),
        "lineCrosses" => b(line_crosses_line(
            arg_d(parts, 1),
            arg_d(parts, 2),
            arg_d(parts, 3),
            arg_d(parts, 4),
            arg_d(parts, 5),
            arg_d(parts, 6),
            arg_d(parts, 7),
            arg_d(parts, 8),
        )),
        "lineCrossesBoundary" => b(line_crosses_line_with_boundary(
            arg_d(parts, 1),
            arg_d(parts, 2),
            arg_d(parts, 3),
            arg_d(parts, 4),
            arg_d(parts, 5),
            arg_d(parts, 6),
            arg_d(parts, 7),
            arg_d(parts, 8),
        )),
        "lineOverlap" => b(line_overlap_line(
            arg_d(parts, 1),
            arg_d(parts, 2),
            arg_d(parts, 3),
            arg_d(parts, 4),
            arg_d(parts, 5),
            arg_d(parts, 6),
            arg_d(parts, 7),
            arg_d(parts, 8),
        )),
        "relate" => match relate(
            arg_d(parts, 1),
            arg_d(parts, 2),
            arg_d(parts, 3),
            arg_d(parts, 4),
            arg_d(parts, 5),
            arg_d(parts, 6),
            arg_d(parts, 7),
            arg_d(parts, 8),
        ) {
            Ok(relation) => r(relation),
            Err(_) => "<error>".to_string(),
        },
        "axisLat" => f(Rectangle::axis_lat(arg_d(parts, 1), arg_d(parts, 2))),
        "axisLatError" => f(Rectangle::AXISLAT_ERROR),
        "rectFromPointDistance" => {
            match Rectangle::from_point_distance(arg_d(parts, 1), arg_d(parts, 2), arg_d(parts, 3))
            {
                Ok(box_) => format!(
                    "{},{},{},{}",
                    f(box_.min_lat),
                    f(box_.max_lat),
                    f(box_.min_lon),
                    f(box_.max_lon)
                ),
                Err(_) => "<error>".to_string(),
            }
        }
        "distPredTest" => {
            match create_distance_predicate(arg_d(parts, 1), arg_d(parts, 2), arg_d(parts, 3)) {
                Ok(predicate) => b(predicate.test(arg_i(parts, 4), arg_i(parts, 5))),
                Err(_) => "<error>".to_string(),
            }
        }
        "wktParse" => match parse_wkt(parts[1]) {
            Ok(shape) => wkt_dump(&shape),
            Err(_) => "<error>".to_string(),
        },
        "geojsonParse" => match ruscene::geo::simple_geo_json_polygon_parser::parse(parts[1]) {
            Ok(polygons) => wkt_dump(&Some(WktShape::MultiPolygon(polygons))),
            Err(_) => "<error>".to_string(),
        },
        "tessellate" => match wkt_polygon(parts[1]) {
            Ok(polygon) => match tessellate(&polygon, parse_bool(parts[2])) {
                Ok(triangles) => triangle_dump(&triangles),
                Err(_) => "<error>".to_string(),
            },
            Err(_) => "<error>".to_string(),
        },
        "tessellateMulti" => match wkt_multi_polygon(parts[1]) {
            Ok(polygons) => {
                let mut triangles = Vec::new();
                let mut failed = false;
                for polygon in &polygons {
                    match tessellate(polygon, parse_bool(parts[2])) {
                        Ok(mut part) => triangles.append(&mut part),
                        Err(_) => {
                            failed = true;
                            break;
                        }
                    }
                }
                if failed {
                    "<error>".to_string()
                } else {
                    triangle_dump(&triangles)
                }
            }
            Err(_) => "<error>".to_string(),
        },
        "tessellateXy" => match wkt_xy_polygon(parts[1]) {
            Ok(polygon) => match tessellate_xy(&polygon, parse_bool(parts[2])) {
                Ok(triangles) => triangle_dump(&triangles),
                Err(_) => "<error>".to_string(),
            },
            Err(_) => "<error>".to_string(),
        },
        "c2dPredTest" => match build_shape(parts[1]) {
            Ok(component) => match create_component_predicate(component) {
                Ok(predicate) => b(predicate.test(arg_i(parts, 2), arg_i(parts, 3))),
                Err(_) => "<error>".to_string(),
            },
            Err(_) => "<error>".to_string(),
        },
        "c2dBounds" => with_shape(parts[1], |c| {
            format!(
                "{},{},{},{}",
                f(c.min_x()),
                f(c.max_x()),
                f(c.min_y()),
                f(c.max_y())
            )
        }),
        "c2dContains" => with_shape(
            parts[1],
            |c| b(c.contains(arg_d(parts, 2), arg_d(parts, 3))),
        ),
        "c2dRelate" => with_shape(parts[1], |c| {
            r(c.relate(
                arg_d(parts, 2),
                arg_d(parts, 3),
                arg_d(parts, 4),
                arg_d(parts, 5),
            ))
        }),
        "c2dIntersectsLine" => with_shape(parts[1], |c| {
            b(c.intersects_line(
                arg_d(parts, 2),
                arg_d(parts, 3),
                arg_d(parts, 4),
                arg_d(parts, 5),
                arg_d(parts, 6),
                arg_d(parts, 7),
                arg_d(parts, 8),
                arg_d(parts, 9),
            ))
        }),
        "c2dContainsLine" => with_shape(parts[1], |c| {
            b(c.contains_line(
                arg_d(parts, 2),
                arg_d(parts, 3),
                arg_d(parts, 4),
                arg_d(parts, 5),
                arg_d(parts, 6),
                arg_d(parts, 7),
                arg_d(parts, 8),
                arg_d(parts, 9),
            ))
        }),
        "c2dIntersectsTriangle" => with_shape(parts[1], |c| {
            b(c.intersects_triangle(
                arg_d(parts, 2),
                arg_d(parts, 3),
                arg_d(parts, 4),
                arg_d(parts, 5),
                arg_d(parts, 6),
                arg_d(parts, 7),
                arg_d(parts, 8),
                arg_d(parts, 9),
                arg_d(parts, 10),
                arg_d(parts, 11),
            ))
        }),
        "c2dContainsTriangle" => with_shape(parts[1], |c| {
            b(c.contains_triangle(
                arg_d(parts, 2),
                arg_d(parts, 3),
                arg_d(parts, 4),
                arg_d(parts, 5),
                arg_d(parts, 6),
                arg_d(parts, 7),
                arg_d(parts, 8),
                arg_d(parts, 9),
                arg_d(parts, 10),
                arg_d(parts, 11),
            ))
        }),
        "c2dWithinPoint" => with_shape(parts[1], |c| {
            w(c.within_point(arg_d(parts, 2), arg_d(parts, 3)))
        }),
        "c2dWithinLine" => with_shape(parts[1], |c| {
            w(c.within_line(
                arg_d(parts, 2),
                arg_d(parts, 3),
                arg_d(parts, 4),
                arg_d(parts, 5),
                arg_d(parts, 6),
                arg_d(parts, 7),
                arg_bool(parts, 8),
                arg_d(parts, 9),
                arg_d(parts, 10),
            ))
        }),
        "c2dWithinTriangle" => with_shape(parts[1], |c| {
            w(c.within_triangle(
                arg_d(parts, 2),
                arg_d(parts, 3),
                arg_d(parts, 4),
                arg_d(parts, 5),
                arg_d(parts, 6),
                arg_d(parts, 7),
                arg_bool(parts, 8),
                arg_d(parts, 9),
                arg_d(parts, 10),
                arg_bool(parts, 11),
                arg_d(parts, 12),
                arg_d(parts, 13),
                arg_bool(parts, 14),
            ))
        }),
        _ => "?".to_string(),
    })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let first = args.get(1).map(String::as_str);
    let mut stdout = io::stdout();
    if first == Some("--generate") {
        for case in script() {
            writeln!(stdout, "{}", case.join("\t"))
                .map_err(|error| ruscene::error::Error::Other(error.to_string()))?;
        }
        return Ok(());
    }
    if first == Some("--compare") {
        let cases = args.get(2).ok_or_else(|| {
            ruscene::error::Error::illegal_argument("--compare needs a cases path")
        })?;
        let java = args.get(3).ok_or_else(|| {
            ruscene::error::Error::illegal_argument("--compare needs a java path")
        })?;
        return compare(cases, java);
    }

    let mut input = String::new();
    match first {
        Some(path) => {
            let file = std::fs::File::open(path)
                .map_err(|error| ruscene::error::Error::Other(format!("open {path}: {error}")))?;
            io::BufReader::new(file)
                .read_to_string(&mut input)
                .map_err(|error| ruscene::error::Error::Other(error.to_string()))?;
        }
        None => {
            io::stdin()
                .read_to_string(&mut input)
                .map_err(|error| ruscene::error::Error::Other(error.to_string()))?;
        }
    }

    for line in input.lines() {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let result = run(&parts).unwrap_or_else(|_| "<error>".to_string());
        writeln!(stdout, "{line} => {result}")
            .map_err(|error| ruscene::error::Error::Other(error.to_string()))?;
    }
    Ok(())
}

/// Maps a double onto an integer whose difference from another double's is the
/// number of representable values between them.
fn ordered(value: f64) -> u64 {
    let bits = value.to_bits();
    if bits & (1 << 63) != 0 {
        !bits
    } else {
        bits | (1 << 63)
    }
}

/// The largest difference, in representable doubles, that still counts as a
/// match.
///
/// Lucene's `SloppyMath` builds its look-up tables from Java's `StrictMath`,
/// which is a port of fdlibm, while this port builds them from the platform's
/// libm. Correctly-rounded versus semi-correctly-rounded sine and cosine differ
/// by an ulp or two, and the geodesic helpers inherit that difference. Anything
/// larger than a handful of ulps would be a porting bug rather than a
/// platform difference.
const ULP_TOLERANCE: u64 = 16;

/// The largest proportional difference that still counts as a match.
///
/// The geodesic helpers feed `asin` an argument that approaches one for
/// near-antipodal points, where `asin` is ill-conditioned and a single-ulp
/// difference in the input becomes many ulps in the result. The relative
/// difference stays negligible there, so it is the better test.
const RELATIVE_TOLERANCE: f64 = 1e-12;

/// Compares ruscene's results against the Java oracle's, exactly for everything
/// but the platform-dependent floating point.
fn compare(cases_path: &str, java_path: &str) -> Result<()> {
    let read = |path: &str| -> Result<String> {
        let file = std::fs::File::open(path)
            .map_err(|error| ruscene::error::Error::Other(format!("open {path}: {error}")))?;
        let mut text = String::new();
        io::BufReader::new(file)
            .read_to_string(&mut text)
            .map_err(|error| ruscene::error::Error::Other(error.to_string()))?;
        Ok(text)
    };
    let cases = read(cases_path)?;
    let java = read(java_path)?;

    let mut total = 0_usize;
    let mut exact = 0_usize;
    let mut approximate = 0_usize;
    let mut worst_ulp = 0_u64;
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

        if ours == theirs {
            exact += 1;
            continue;
        }
        match compare_result(&ours, &theirs) {
            Ok(distance) => {
                approximate += 1;
                worst_ulp = worst_ulp.max(distance);
            }
            Err(detail) => mismatches.push(format!("{line} => {detail}")),
        }
    }

    if mismatches.is_empty() {
        println!(
            "identical ({total} lines, {exact} exact, {approximate} within {ULP_TOLERANCE} ulp or {RELATIVE_TOLERANCE:e} relative, worst {worst_ulp} ulp)"
        );
        Ok(())
    } else {
        println!("DIFFERS on {} lines", mismatches.len());
        for mismatch in mismatches.iter().take(80) {
            println!("{mismatch}");
        }
        Err(ruscene::error::Error::Other("oracle mismatch".to_string()))
    }
}

/// The double behind an `f:<hex>` result, when the result is one.
fn float_value(result: &str) -> Option<f64> {
    let bits = result.strip_prefix("f:")?;
    let bits = u64::from_str_radix(bits, 16).ok()?;
    Some(f64::from_bits(bits))
}

/// Compares two results, returning the largest ulp difference when they agree.
///
/// Composite results such as a bounding box are comma-separated floats and are
/// compared element-wise.
fn compare_result(ours: &str, theirs: &str) -> std::result::Result<u64, String> {
    if ours == theirs {
        return Ok(0);
    }
    if let (Some(ours), Some(theirs)) = (float_value(ours), float_value(theirs)) {
        if ours.is_nan() || theirs.is_nan() {
            return if ours.to_bits() == theirs.to_bits() {
                Ok(0)
            } else {
                Err(format!("{ours} != {theirs}"))
            };
        }
        let distance = ordered(ours).abs_diff(ordered(theirs));
        let relative = (ours - theirs).abs() / ours.abs().max(theirs.abs()).max(f64::MIN_POSITIVE);
        if distance <= ULP_TOLERANCE || relative <= RELATIVE_TOLERANCE {
            return Ok(distance);
        }
        return Err(format!(
            "{ours} != {theirs} ({distance} ulp, relative {relative:e})"
        ));
    }
    if ours.contains(',') && theirs.contains(',') {
        let ours: Vec<&str> = ours.split(',').collect();
        let theirs: Vec<&str> = theirs.split(',').collect();
        if ours.len() != theirs.len() {
            return Err(format!("{} != {}", ours.len(), theirs.len()));
        }
        let mut worst = 0;
        for (a, b) in ours.iter().zip(theirs.iter()) {
            worst = worst.max(
                compare_result(a, b)
                    .map_err(|_| format!("{} != {}", ours.join(","), theirs.join(",")))?,
            );
        }
        return Ok(worst);
    }
    Err(format!("{ours} != {theirs}"))
}
