//! A minimal GeoJSON polygon parser, Lucene's `SimpleGeoJSONPolygonParser`.
//!
//! A whole `Feature`, a `FeatureCollection` with a single polygon, or a bare
//! `Polygon`/`MultiPolygon` is accepted; the polygon or polygons it holds are
//! returned. Everything else in the object is scanned but ignored, which is why
//! this cannot be a general JSON parser.

use crate::error::{Error, Result};

use super::polygon::Polygon;

/// A parsed JSON value, in the subset this parser produces.
///
/// Objects parse to [`JsonValue::Null`], because the parser only scans them for
/// the keys it cares about.
#[derive(Clone, Debug, PartialEq)]
enum JsonValue {
    Number(f64),
    String(String),
    Bool(bool),
    Null,
    Array(Vec<JsonValue>),
}

/// Parses a GeoJSON object into polygons, Lucene's
/// `SimpleGeoJSONPolygonParser`.
pub struct SimpleGeoJsonPolygonParser {
    input: Vec<char>,
    upto: usize,
    poly_type: Option<String>,
    coordinates: Option<Vec<JsonValue>>,
}

impl SimpleGeoJsonPolygonParser {
    /// Prepares to parse `input`, Lucene's `SimpleGeoJSONPolygonParser(String)`.
    pub fn new(input: &str) -> SimpleGeoJsonPolygonParser {
        SimpleGeoJsonPolygonParser {
            input: input.chars().collect(),
            upto: 0,
            poly_type: None,
            coordinates: None,
        }
    }

    /// Parses the object, Lucene's `SimpleGeoJSONPolygonParser.parse`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when the text is not a GeoJSON object
    /// holding exactly one polygon or multipolygon.
    pub fn parse(mut self) -> Result<Vec<Polygon>> {
        // Parse the whole object.
        self.parse_object("")?;

        // Nothing may follow it.
        self.read_end()?;

        // JSON object keys may arrive in any order, so the pieces are stitched
        // together only once parsing is done.
        let Some(coordinates) = self.coordinates.take() else {
            return Err(self.new_parse_exception("did not see any polygon coordinates"));
        };
        let Some(poly_type) = self.poly_type.take() else {
            return Err(self.new_parse_exception("did not see type: Polygon or MultiPolygon"));
        };

        if poly_type == "Polygon" {
            Ok(vec![Self::parse_polygon(&coordinates)?])
        } else {
            let mut polygons = Vec::with_capacity(coordinates.len());
            for value in &coordinates {
                let JsonValue::Array(rings) = value else {
                    return Err(Error::illegal_argument(
                        "elements of coordinates array should be an array",
                    ));
                };
                polygons.push(Self::parse_polygon(rings)?);
            }
            Ok(polygons)
        }
    }

    /// Parses an object, Lucene's `parseObject`. `path` is the address of the
    /// object, such as `geometry.coordinates`.
    fn parse_object(&mut self, path: &str) -> Result<()> {
        self.scan('{')?;
        let mut first = true;
        loop {
            let mut ch = self.peek()?;
            if ch == '}' {
                break;
            } else if !first {
                if ch == ',' {
                    self.upto += 1;
                    ch = self.peek()?;
                    if ch == '}' {
                        break;
                    }
                } else {
                    return Err(self.new_parse_exception(format!("expected , but got {ch}")));
                }
            }

            first = false;

            let mut upto_start = self.upto;
            let key = self.parse_string()?;

            if path == "crs.properties" && key == "href" {
                self.upto = upto_start;
                return Err(self.new_parse_exception("cannot handle linked crs"));
            }

            self.scan(':')?;

            ch = self.peek()?;

            upto_start = self.upto;

            let value = match ch {
                '[' => self.parse_array(&Self::child_path(path, &key))?,
                '{' => {
                    self.parse_object(&Self::child_path(path, &key))?;
                    JsonValue::Null
                }
                '"' => JsonValue::String(self.parse_string()?),
                't' => {
                    self.scan_str("true")?;
                    JsonValue::Bool(true)
                }
                'f' => {
                    self.scan_str("false")?;
                    JsonValue::Bool(false)
                }
                'n' => {
                    self.scan_str("null")?;
                    JsonValue::Null
                }
                '-' | '.' | '0'..='9' => JsonValue::Number(self.parse_number()?),
                '}' => break,
                _ => {
                    return Err(self.new_parse_exception(format!(
                        "expected array, object, string or literal value, but got: {ch}"
                    )));
                }
            };

            if path == "crs.properties" && key == "name" {
                let JsonValue::String(crs) = &value else {
                    self.upto = upto_start;
                    return Err(self.new_parse_exception(format!(
                        "crs.properties.name should be a string, but saw: {value:?}"
                    )));
                };
                if !crs.starts_with("urn:ogc:def:crs:OGC") || !crs.ends_with(":CRS84") {
                    self.upto = upto_start;
                    return Err(self.new_parse_exception(format!(
                        "crs must be CRS84 from OGC, but saw: {crs}"
                    )));
                }
            }

            if key == "type" && !path.starts_with("crs") {
                let JsonValue::String(kind) = &value else {
                    self.upto = upto_start;
                    return Err(self.new_parse_exception(format!(
                        "type should be a string, but got: {value:?}"
                    )));
                };
                if kind == "Polygon" && Self::is_valid_geometry_path(path) {
                    self.poly_type = Some("Polygon".to_string());
                } else if kind == "MultiPolygon" && Self::is_valid_geometry_path(path) {
                    self.poly_type = Some("MultiPolygon".to_string());
                } else if (kind == "FeatureCollection" || kind == "Feature")
                    && (path == "features.[]" || path.is_empty())
                {
                    // Recurse into the feature's geometry.
                } else {
                    self.upto = upto_start;
                    return Err(self.new_parse_exception(format!(
                        "can only handle type FeatureCollection (if it has a single polygon geometry), \
                         Feature, Polygon or MultiPolygon, but got {kind}"
                    )));
                }
            } else if key == "coordinates" && Self::is_valid_geometry_path(path) {
                let JsonValue::Array(items) = value else {
                    self.upto = upto_start;
                    return Err(self.new_parse_exception("coordinates should be an array"));
                };
                if self.coordinates.is_some() {
                    self.upto = upto_start;
                    return Err(
                        self.new_parse_exception("only one Polygon or MultiPolygon is supported")
                    );
                }
                self.coordinates = Some(items);
            }
        }

        self.scan('}')
    }

    /// The path of a key's value, used to recognise `geometry.coordinates`.
    fn child_path(path: &str, key: &str) -> String {
        if path.is_empty() {
            key.to_string()
        } else {
            format!("{path}.{key}")
        }
    }

    /// Whether a geometry may appear at `path`, Lucene's
    /// `isValidGeometryPath`.
    fn is_valid_geometry_path(path: &str) -> bool {
        path.is_empty() || path == "geometry" || path == "features.[].geometry"
    }

    /// Builds a polygon from a coordinate array, Lucene's `parsePolygon`.
    ///
    /// The first ring is the shell and the rest are holes.
    fn parse_polygon(coordinates: &[JsonValue]) -> Result<Polygon> {
        let mut holes = Vec::new();
        let Some(first) = coordinates.first() else {
            return Err(Error::illegal_argument(
                "first element of polygon array must be an array [[lat, lon], [lat, lon] ...]",
            ));
        };
        let JsonValue::Array(shell) = first else {
            return Err(Error::illegal_argument(
                "first element of polygon array must be an array [[lat, lon], [lat, lon] ...]",
            ));
        };
        let (shell_lats, shell_lons) = Self::parse_points(shell)?;
        for value in &coordinates[1..] {
            let JsonValue::Array(ring) = value else {
                return Err(Error::illegal_argument(
                    "elements of coordinates array must be an array [[lat, lon], [lat, lon] ...]",
                ));
            };
            let (lats, lons) = Self::parse_points(ring)?;
            holes.push(Polygon::new(lats, lons, Vec::new())?);
        }
        Polygon::new(shell_lats, shell_lons, holes)
    }

    /// Parses `[[lon, lat], [lon, lat] ...]` into latitudes and longitudes,
    /// Lucene's `parsePoints`.
    fn parse_points(points: &[JsonValue]) -> Result<(Vec<f64>, Vec<f64>)> {
        let mut lats = Vec::with_capacity(points.len());
        let mut lons = Vec::with_capacity(points.len());
        for point in points {
            let JsonValue::Array(pair) = point else {
                return Err(Error::illegal_argument(
                    "elements of coordinates array must [lat, lon] array",
                ));
            };
            if pair.len() != 2 {
                return Err(Error::illegal_argument(
                    "elements of coordinates array must [lat, lon] array, but got a wrong element count",
                ));
            }
            let (JsonValue::Number(lon), JsonValue::Number(lat)) = (&pair[0], &pair[1]) else {
                return Err(Error::illegal_argument(
                    "elements of coordinates array must [lat, lon] array of numbers",
                ));
            };
            // GeoJSON writes longitude first.
            lons.push(*lon);
            lats.push(*lat);
        }
        Ok((lats, lons))
    }

    /// Parses an array, Lucene's `parseArray`.
    fn parse_array(&mut self, path: &str) -> Result<JsonValue> {
        let mut result = Vec::new();
        self.scan('[')?;
        while self.upto < self.input.len() {
            let mut ch = self.peek()?;
            if ch == ']' {
                self.scan(']')?;
                return Ok(JsonValue::Array(result));
            }

            if !result.is_empty() {
                if ch != ',' {
                    return Err(self.new_parse_exception(format!(
                        "expected ',' separating list items, but got '{ch}'"
                    )));
                }
                // Skip the comma.
                self.upto += 1;
                if self.upto == self.input.len() {
                    return Err(self.new_parse_exception("hit EOF while parsing array"));
                }
                ch = self.peek()?;
            }

            let value = match ch {
                '[' => self.parse_array(&format!("{path}.[]"))?,
                '{' => {
                    // Only used for the "features" of a FeatureCollection.
                    self.parse_object(&format!("{path}.[]"))?;
                    JsonValue::Null
                }
                '-' | '.' | '0'..='9' => JsonValue::Number(self.parse_number()?),
                '"' => JsonValue::String(self.parse_string()?),
                _ => {
                    return Err(self.new_parse_exception(format!(
                        "expected another array or number while parsing array, not '{ch}'"
                    )));
                }
            };

            result.push(value);
        }

        Err(self.new_parse_exception("hit EOF while reading array"))
    }

    /// Parses a number, Lucene's `parseNumber`. Only doubles are handled.
    fn parse_number(&mut self) -> Result<f64> {
        let mut text = String::new();
        let upto_start = self.upto;
        while self.upto < self.input.len() {
            let ch = self.input[self.upto];
            if ch == '-' || ch == '.' || ch.is_ascii_digit() || ch == 'e' || ch == 'E' {
                self.upto += 1;
                text.push(ch);
            } else {
                break;
            }
        }

        text.parse::<f64>().map_err(|_| {
            self.upto = upto_start;
            self.new_parse_exception("could not parse number as double")
        })
    }

    /// Parses a string literal, Lucene's `parseString`.
    fn parse_string(&mut self) -> Result<String> {
        self.scan('"')?;
        let mut text = String::new();
        while self.upto < self.input.len() {
            let mut ch = self.input[self.upto];
            if ch == '"' {
                self.upto += 1;
                return Ok(text);
            }
            if ch == '\\' {
                // An escaped character.
                self.upto += 1;
                if self.upto == self.input.len() {
                    return Err(self.new_parse_exception("hit EOF inside string literal"));
                }
                ch = self.input[self.upto];
                if ch == 'u' {
                    // A four hex digit BMP escape.
                    self.upto += 1;
                    if self.upto + 4 > self.input.len() {
                        return Err(self.new_parse_exception("hit EOF inside string literal"));
                    }
                    let digits: String = self.input[self.upto..self.upto + 4].iter().collect();
                    let code = u32::from_str_radix(&digits, 16)
                        .map_err(|_| self.new_parse_exception("invalid unicode escape"))?;
                    text.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    self.upto += 4;
                } else if ch == '\\' {
                    text.push('\\');
                    self.upto += 1;
                } else {
                    return Err(self.new_parse_exception(format!(
                        "unsupported string escape character \\{ch}"
                    )));
                }
            } else {
                text.push(ch);
                self.upto += 1;
            }
        }

        Err(self.new_parse_exception("hit EOF inside string literal"))
    }

    /// Skips whitespace and returns the next character, Lucene's `peek`.
    fn peek(&mut self) -> Result<char> {
        while self.upto < self.input.len() {
            let ch = self.input[self.upto];
            if is_json_whitespace(ch) {
                self.upto += 1;
                continue;
            }
            return Ok(ch);
        }

        Err(self.new_parse_exception("unexpected EOF"))
    }

    /// Skips whitespace and consumes `expected`, Lucene's `scan(char)`.
    fn scan(&mut self, expected: char) -> Result<()> {
        while self.upto < self.input.len() {
            let ch = self.input[self.upto];
            if is_json_whitespace(ch) {
                self.upto += 1;
                continue;
            }
            if ch != expected {
                return Err(
                    self.new_parse_exception(format!("expected '{expected}' but got '{ch}'"))
                );
            }
            self.upto += 1;
            return Ok(());
        }
        Err(self.new_parse_exception(format!("expected '{expected}' but got EOF")))
    }

    /// Consumes the literal `expected`, Lucene's `scan(String)`.
    fn scan_str(&mut self, expected: &str) -> Result<()> {
        if self.upto + expected.len() > self.input.len() {
            return Err(self.new_parse_exception(format!("expected \"{expected}\" but hit EOF")));
        }
        let found: String = self.input[self.upto..self.upto + expected.len()]
            .iter()
            .collect();
        if found != expected {
            return Err(
                self.new_parse_exception(format!("expected \"{expected}\" but got \"{found}\""))
            );
        }
        self.upto += expected.len();
        Ok(())
    }

    /// Requires only whitespace to follow, Lucene's `readEnd`.
    fn read_end(&mut self) -> Result<()> {
        while self.upto < self.input.len() {
            let ch = self.input[self.upto];
            if !is_json_whitespace(ch) {
                return Err(self.new_parse_exception(format!(
                    "unexpected character '{ch}' after end of GeoJSON object"
                )));
            }
            self.upto += 1;
        }
        Ok(())
    }

    /// Builds a parse error carrying the surrounding fragment, Lucene's
    /// `newParseException`.
    fn new_parse_exception(&self, details: impl AsRef<str>) -> Error {
        let end = self.input.len().min(self.upto + 1);
        let fragment: String = if self.upto < 50 {
            self.input[..end].iter().collect()
        } else {
            let start = self.upto - 50;
            format!("...{}", self.input[start..end].iter().collect::<String>())
        };
        Error::illegal_argument(format!(
            "{} at character offset {}; fragment leading to this:\n{}",
            details.as_ref(),
            self.upto,
            fragment
        ))
    }
}

/// Whether the character is JSON whitespace.
fn is_json_whitespace(ch: char) -> bool {
    ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r'
}

/// Parses a GeoJSON object into polygons, Lucene's
/// `SimpleGeoJSONPolygonParser.parse`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the text is not a GeoJSON object
/// holding exactly one polygon or multipolygon.
pub fn parse(input: &str) -> Result<Vec<Polygon>> {
    SimpleGeoJsonPolygonParser::new(input).parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHELL: &str = r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]}"#;

    #[test]
    fn a_bare_polygon_is_parsed() {
        let polygons = parse(SHELL).unwrap();
        assert_eq!(polygons.len(), 1);
        assert_eq!(polygons[0].num_points(), 5);
        // GeoJSON writes longitude first.
        assert_eq!(polygons[0].poly_lat(0), 0.0);
        assert_eq!(polygons[0].poly_lon(0), 100.0);
    }

    #[test]
    fn a_polygon_with_a_hole_is_parsed() {
        let geojson = r#"{ "type" : "Polygon" , "coordinates" : [
            [ [100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0] ] ,
            [ [100.2,0.2],[100.8,0.2],[100.8,0.8],[100.2,0.8],[100.2,0.2] ] ] }"#;
        let polygons = parse(geojson).unwrap();
        assert_eq!(polygons[0].num_holes(), 1);
    }

    #[test]
    fn a_feature_and_a_collection_are_unwrapped() {
        let feature = r#"{"type":"Feature","geometry":{"type":"Polygon","coordinates":
            [[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]},
            "properties":{"prop0":"value0","prop1":{"this":"that"}}}"#;
        assert_eq!(parse(feature).unwrap().len(), 1);

        let collection = r#"{"type":"FeatureCollection","features":[{"type":"Feature",
            "geometry":{"type":"Polygon","coordinates":
            [[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]},"properties":{}}]}"#;
        assert_eq!(parse(collection).unwrap().len(), 1);
    }

    #[test]
    fn a_multipolygon_is_parsed() {
        let geojson = r#"{"type":"MultiPolygon","coordinates":[
            [[[102.0,2.0],[103.0,2.0],[103.0,3.0],[102.0,3.0],[102.0,2.0]]],
            [[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]],
             [[100.2,0.2],[100.8,0.2],[100.8,0.8],[100.2,0.8],[100.2,0.2]]]]}"#;
        let polygons = parse(geojson).unwrap();
        assert_eq!(polygons.len(), 2);
        assert_eq!(polygons[1].num_holes(), 1);
    }

    #[test]
    fn keys_may_arrive_in_any_order() {
        let geojson = r#"{"coordinates":[[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]],"type":"Polygon"}"#;
        assert_eq!(parse(geojson).unwrap().len(), 1);
    }

    #[test]
    fn a_crs84_reference_is_accepted() {
        let geojson = r#"{"type":"Polygon","crs":{"type":"name","properties":
            {"name":"urn:ogc:def:crs:OGC:1.3:CRS84"}},"coordinates":
            [[[100.0,0.0],[101.0,0.0],[101.0,1.0],[100.0,1.0],[100.0,0.0]]]}"#;
        assert_eq!(parse(geojson).unwrap().len(), 1);
    }

    #[test]
    fn bad_input_is_rejected() {
        assert!(parse(r#"{"type":"Point","coordinates":[100.0,0.0]}"#).is_err());
        assert!(parse(r#"{"type":"Polygon"}"#).is_err());
        assert!(parse(r#"{"coordinates":[[[100.0,0.0]]]}"#).is_err());
        assert!(parse(&format!("{SHELL} trailing")).is_err());
        assert!(parse(r#"{"type":"Polygon","coordinates":[[[100.0,0.0],[101.0]]]}"#).is_err());
    }
}
