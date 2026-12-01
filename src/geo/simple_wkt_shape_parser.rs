//! A parser for the WKT shape syntax, Lucene's `SimpleWKTShapeParser`.
//!
//! Only the subset Lucene needs is supported: point, multipoint, linestring,
//! multilinestring, polygon, multipolygon, envelope (the non-standard `BBOX`
//! spelling) and geometry collection. Coordinates are always written
//! longitude first, latitude second.

use crate::error::{Error, Result};

use super::line::Line;
use super::polygon::Polygon;
use super::rectangle::Rectangle;

const EMPTY: &str = "EMPTY";
const LPAREN: &str = "(";
const RPAREN: &str = ")";
const COMMA: &str = ",";
const NAN: &str = "NaN";
const NUMBER: &str = "<NUMBER>";
const EOF: &str = "END-OF-STREAM";

/// The shape a WKT string describes, Lucene's `Object` return value of
/// `SimpleWKTShapeParser.parse`.
#[derive(Clone, Debug, PartialEq)]
pub enum WktShape {
    /// A `POINT`, as `[lon, lat]`.
    Point([f64; 2]),
    /// A `MULTIPOINT`, each as `[lon, lat]`.
    MultiPoint(Vec<[f64; 2]>),
    /// A `LINESTRING`.
    Line(Line),
    /// A `MULTILINESTRING`.
    MultiLine(Vec<Line>),
    /// A `POLYGON`.
    Polygon(Polygon),
    /// A `MULTIPOLYGON`.
    MultiPolygon(Vec<Polygon>),
    /// An `ENVELOPE`, Lucene's `BBOX`.
    Rectangle(Rectangle),
    /// A `GEOMETRYCOLLECTION`; a nested `EMPTY` is kept as `None`, as Lucene
    /// keeps its `null`.
    GeometryCollection(Vec<Option<WktShape>>),
}

/// The geometry types a WKT string can name, Lucene's
/// `SimpleWKTShapeParser.ShapeType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeType {
    Point,
    MultiPoint,
    LineString,
    MultiLineString,
    Polygon,
    MultiPolygon,
    GeometryCollection,
    /// Not part of the actual WKT spec.
    Envelope,
}

impl ShapeType {
    /// The lower-case name used in WKT, Lucene's `ShapeType.typename`.
    fn typename(self) -> &'static str {
        match self {
            ShapeType::Point => "point",
            ShapeType::MultiPoint => "multipoint",
            ShapeType::LineString => "linestring",
            ShapeType::MultiLineString => "multilinestring",
            ShapeType::Polygon => "polygon",
            ShapeType::MultiPolygon => "multipolygon",
            ShapeType::GeometryCollection => "geometrycollection",
            ShapeType::Envelope => "envelope",
        }
    }

    /// The name this type is written as, Lucene's `ShapeType.wktName`.
    pub fn wkt_name(self) -> &'static str {
        if self == ShapeType::Envelope {
            "BBOX"
        } else {
            self.typename()
        }
    }

    /// Resolves a WKT type name, Lucene's `ShapeType.forName`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] for an unknown name.
    pub fn for_name(name: &str) -> Result<ShapeType> {
        match name.to_ascii_lowercase().as_str() {
            "point" => Ok(ShapeType::Point),
            "multipoint" => Ok(ShapeType::MultiPoint),
            "linestring" => Ok(ShapeType::LineString),
            "multilinestring" => Ok(ShapeType::MultiLineString),
            "polygon" => Ok(ShapeType::Polygon),
            "multipolygon" => Ok(ShapeType::MultiPolygon),
            "geometrycollection" => Ok(ShapeType::GeometryCollection),
            "envelope" | "bbox" => Ok(ShapeType::Envelope),
            _ => Err(Error::illegal_argument(format!(
                "unknown geo_shape [{name}]"
            ))),
        }
    }
}

/// Whether the character is part of a word, Java's
/// `StreamTokenizer.wordChars` set for this parser.
fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || c == '-'
        || c == '+'
        || c == '.'
        || ('\u{a0}'..='\u{ff}').contains(&c)
}

/// Whether the character is skipped, Java's `StreamTokenizer.whitespaceChars`.
fn is_whitespace(c: char) -> bool {
    (c as u32) <= 0x20
}

/// A token from [`Tokenizer`], Java's `StreamTokenizer.ttype` plus `sval`.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    /// A run of word characters.
    Word(String),
    /// A single ordinary character.
    Char(char),
    /// The end of the input.
    Eof,
}

/// A tokenizer configured the way `SimpleWKTShapeParser` configures Java's
/// `StreamTokenizer`: word characters are alphanumerics plus `-`, `+` and `.`,
/// everything up to a space is whitespace, and `#` starts a comment.
struct Tokenizer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    pushed: Option<Token>,
}

impl Tokenizer {
    fn new(input: &str) -> Tokenizer {
        Tokenizer {
            chars: input.chars().collect(),
            pos: 0,
            line: 1,
            pushed: None,
        }
    }

    /// The current line number.
    fn line(&self) -> usize {
        self.line
    }

    /// Reads the next token, Java's `StreamTokenizer.nextToken`.
    fn next_token(&mut self) -> Token {
        if let Some(token) = self.pushed.take() {
            return token;
        }
        loop {
            let c = match self.chars.get(self.pos) {
                Some(&c) => c,
                None => return Token::Eof,
            };
            self.pos += 1;
            if c == '\n' {
                self.line += 1;
            }
            if is_whitespace(c) {
                continue;
            }
            if c == '#' {
                // A comment runs to the end of the line.
                while let Some(&next) = self.chars.get(self.pos) {
                    self.pos += 1;
                    if next == '\n' {
                        self.line += 1;
                        break;
                    }
                }
                continue;
            }
            if is_word_char(c) {
                let mut word = String::new();
                word.push(c);
                while let Some(&next) = self.chars.get(self.pos) {
                    if is_word_char(next) {
                        word.push(next);
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                return Token::Word(word);
            }
            return Token::Char(c);
        }
    }

    /// Pushes a token back, Java's `StreamTokenizer.pushBack`.
    fn push_back(&mut self, token: Token) {
        self.pushed = Some(token);
    }
}

/// How a token is named in an error, Java's `SimpleWKTShapeParser.tokenString`.
fn token_string(token: &Token) -> String {
    match token {
        Token::Word(word) => word.clone(),
        Token::Eof => EOF.to_string(),
        _ => NUMBER.to_string(),
    }
}

/// Reports a parse failure with the tokenizer's line number.
fn parse_error(message: String, line: usize) -> Error {
    Error::illegal_argument(format!("{message} (line {line})"))
}

/// Reads the next token, failing when it is the end of the input.
fn next_token_or_eof(tokenizer: &mut Tokenizer, expected: &str) -> Result<Token> {
    let token = tokenizer.next_token();
    if token == Token::Eof {
        return Err(parse_error(
            format!("expected {expected} but found: {EOF}"),
            tokenizer.line(),
        ));
    }
    Ok(token)
}

/// Reads the next word, Java's `SimpleWKTShapeParser.nextWord`.
fn next_word(tokenizer: &mut Tokenizer) -> Result<String> {
    match next_token_or_eof(tokenizer, "word")? {
        Token::Word(word) => {
            if word.eq_ignore_ascii_case(EMPTY) {
                Ok(EMPTY.to_string())
            } else {
                Ok(word)
            }
        }
        Token::Char('(') => Ok(LPAREN.to_string()),
        Token::Char(')') => Ok(RPAREN.to_string()),
        Token::Char(',') => Ok(COMMA.to_string()),
        other => Err(parse_error(
            format!("expected word but found: {}", token_string(&other)),
            tokenizer.line(),
        )),
    }
}

/// Reads the next number, Java's `SimpleWKTShapeParser.nextNumber`.
fn next_number(tokenizer: &mut Tokenizer) -> Result<f64> {
    match next_token_or_eof(tokenizer, "number")? {
        Token::Word(word) => {
            if word.eq_ignore_ascii_case(NAN) {
                return Ok(f64::NAN);
            }
            word.parse::<f64>()
                .map_err(|_| parse_error(format!("invalid number found: {word}"), tokenizer.line()))
        }
        other => Err(parse_error(
            format!("expected number but found: {}", token_string(&other)),
            tokenizer.line(),
        )),
    }
}

/// Whether the next token is a word, Java's
/// `SimpleWKTShapeParser.isNumberNext`.
fn is_number_next(tokenizer: &mut Tokenizer) -> Result<bool> {
    let token = tokenizer.next_token();
    let is_word = matches!(token, Token::Word(_));
    tokenizer.push_back(token);
    Ok(is_word)
}

/// Reads the next token and requires a specific word, Java's
/// `SimpleWKTShapeParser.nextEmptyOrOpen` and friends.
fn next_expected(tokenizer: &mut Tokenizer, expected: &[&str]) -> Result<String> {
    let word = next_word(tokenizer)?;
    if expected.contains(&word.as_str()) {
        Ok(word)
    } else {
        Err(parse_error(
            format!("expected {} but found: {}", expected.join(" or "), word),
            tokenizer.line(),
        ))
    }
}

/// The upper-case name of the type, as Java's `enum.toString` would print it.
fn java_name(shape_type: ShapeType) -> &'static str {
    match shape_type {
        ShapeType::Point => "POINT",
        ShapeType::MultiPoint => "MULTIPOINT",
        ShapeType::LineString => "LINESTRING",
        ShapeType::MultiLineString => "MULTILINESTRING",
        ShapeType::Polygon => "POLYGON",
        ShapeType::MultiPolygon => "MULTIPOLYGON",
        ShapeType::GeometryCollection => "GEOMETRYCOLLECTION",
        ShapeType::Envelope => "ENVELOPE",
    }
}

/// Parses a single coordinate, with an optional third dimension, Java's
/// `SimpleWKTShapeParser.parseCoordinate`.
fn parse_coordinate(
    tokenizer: &mut Tokenizer,
    lats: &mut Vec<f64>,
    lons: &mut Vec<f64>,
) -> Result<()> {
    lons.push(next_number(tokenizer)?);
    lats.push(next_number(tokenizer)?);
    if is_number_next(tokenizer)? {
        next_number(tokenizer)?;
    }
    Ok(())
}

/// Parses a list of coordinates into parallel latitude and longitude vectors,
/// Java's `SimpleWKTShapeParser.parseCoordinates`.
fn parse_coordinates(tokenizer: &mut Tokenizer) -> Result<(Vec<f64>, Vec<f64>)> {
    let mut lats = Vec::new();
    let mut lons = Vec::new();

    // The short-circuit matters: when a number follows, the word is not read.
    let mut is_open_paren = false;
    if is_number_next(tokenizer)? {
        parse_coordinate(tokenizer, &mut lats, &mut lons)?;
    } else if next_word(tokenizer)? == LPAREN {
        is_open_paren = true;
        parse_coordinate(tokenizer, &mut lats, &mut lons)?;
    }

    while next_expected(tokenizer, &[COMMA, RPAREN])? == COMMA {
        is_open_paren = false;
        if is_number_next(tokenizer)? {
            parse_coordinate(tokenizer, &mut lats, &mut lons)?;
        } else if next_word(tokenizer)? == LPAREN {
            is_open_paren = true;
            parse_coordinate(tokenizer, &mut lats, &mut lons)?;
        }
        if is_open_paren {
            // A parenthesised coordinate closes itself.
            next_expected(tokenizer, &[RPAREN])?;
        }
    }

    if is_open_paren {
        next_expected(tokenizer, &[RPAREN])?;
    }

    Ok((lats, lons))
}

/// Parses a `POINT`.
fn parse_point(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    let first = next_number(tokenizer)?;
    let second = next_number(tokenizer)?;
    if is_number_next(tokenizer)? {
        next_number(tokenizer)?;
    }
    next_expected(tokenizer, &[RPAREN])?;
    Ok(Some(WktShape::Point([first, second])))
}

/// Parses a `MULTIPOINT`.
fn parse_multi_point(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    let (lats, lons) = parse_coordinates(tokenizer)?;
    let points = lons
        .iter()
        .zip(lats.iter())
        .map(|(&lon, &lat)| [lon, lat])
        .collect();
    Ok(Some(WktShape::MultiPoint(points)))
}

/// Parses a `LINESTRING`.
fn parse_line(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    let (lats, lons) = parse_coordinates(tokenizer)?;
    Ok(Some(WktShape::Line(Line::new(lats, lons)?)))
}

/// Parses a `MULTILINESTRING`.
fn parse_multi_line(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    let mut lines = Vec::new();
    lines.push(take_line(parse_line(tokenizer)?)?);
    while next_expected(tokenizer, &[COMMA, RPAREN])? == COMMA {
        lines.push(take_line(parse_line(tokenizer)?)?);
    }
    Ok(Some(WktShape::MultiLine(lines)))
}

/// Unwraps a `LINESTRING` parse result.
fn take_line(shape: Option<WktShape>) -> Result<Line> {
    match shape {
        Some(WktShape::Line(line)) => Ok(line),
        _ => Err(Error::illegal_argument("EMPTY linestring in a collection")),
    }
}

/// Unwraps a `POLYGON` parse result.
fn take_polygon(shape: Option<WktShape>) -> Result<Polygon> {
    match shape {
        Some(WktShape::Polygon(polygon)) => Ok(polygon),
        _ => Err(Error::illegal_argument("EMPTY polygon in a collection")),
    }
}

/// Parses a polygon hole, Java's `SimpleWKTShapeParser.parsePolygonHole`.
fn parse_polygon_hole(tokenizer: &mut Tokenizer) -> Result<Polygon> {
    let (lats, lons) = parse_coordinates(tokenizer)?;
    Polygon::new(lats, lons, Vec::new())
}

/// Parses a `POLYGON`.
fn parse_polygon(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    next_expected(tokenizer, &[LPAREN])?;
    let (lats, lons) = parse_coordinates(tokenizer)?;
    let mut holes = Vec::new();
    while next_expected(tokenizer, &[COMMA, RPAREN])? == COMMA {
        holes.push(parse_polygon_hole(tokenizer)?);
    }
    Ok(Some(WktShape::Polygon(Polygon::new(lats, lons, holes)?)))
}

/// Parses a `MULTIPOLYGON`.
fn parse_multi_polygon(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    let mut polygons = Vec::new();
    polygons.push(take_polygon(parse_polygon(tokenizer)?)?);
    while next_expected(tokenizer, &[COMMA, RPAREN])? == COMMA {
        polygons.push(take_polygon(parse_polygon(tokenizer)?)?);
    }
    Ok(Some(WktShape::MultiPolygon(polygons)))
}

/// Parses an `ENVELOPE`, written `BBOX` outside the WKT spec.
fn parse_bbox(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    let min_lon = next_number(tokenizer)?;
    next_expected(tokenizer, &[COMMA])?;
    let max_lon = next_number(tokenizer)?;
    next_expected(tokenizer, &[COMMA])?;
    let max_lat = next_number(tokenizer)?;
    next_expected(tokenizer, &[COMMA])?;
    let min_lat = next_number(tokenizer)?;
    next_expected(tokenizer, &[RPAREN])?;
    Ok(Some(WktShape::Rectangle(Rectangle::new(
        min_lat, max_lat, min_lon, max_lon,
    )?)))
}

/// Parses a `GEOMETRYCOLLECTION`.
fn parse_geometry_collection(tokenizer: &mut Tokenizer) -> Result<Option<WktShape>> {
    if next_expected(tokenizer, &[EMPTY, LPAREN])? == EMPTY {
        return Ok(None);
    }
    let mut geometries = Vec::new();
    geometries.push(parse_geometry(
        tokenizer,
        Some(ShapeType::GeometryCollection),
    )?);
    while next_expected(tokenizer, &[COMMA, RPAREN])? == COMMA {
        geometries.push(parse_geometry(tokenizer, None)?);
    }
    Ok(Some(WktShape::GeometryCollection(geometries)))
}

/// Parses a geometry, Java's `SimpleWKTShapeParser.parseGeometry`.
fn parse_geometry(
    tokenizer: &mut Tokenizer,
    shape_type: Option<ShapeType>,
) -> Result<Option<WktShape>> {
    let name = next_word(tokenizer)?;
    let geometry_type = ShapeType::for_name(&name)?;
    if let Some(expected) = shape_type
        && expected != ShapeType::GeometryCollection
        && geometry_type.wkt_name() != expected.wkt_name()
    {
        return Err(parse_error(
            format!(
                "Expected geometry type: [{}], but found: [{}]",
                java_name(expected),
                java_name(geometry_type)
            ),
            tokenizer.line(),
        ));
    }
    match geometry_type {
        ShapeType::Point => parse_point(tokenizer),
        ShapeType::MultiPoint => parse_multi_point(tokenizer),
        ShapeType::LineString => parse_line(tokenizer),
        ShapeType::MultiLineString => parse_multi_line(tokenizer),
        ShapeType::Polygon => parse_polygon(tokenizer),
        ShapeType::MultiPolygon => parse_multi_polygon(tokenizer),
        ShapeType::Envelope => parse_bbox(tokenizer),
        ShapeType::GeometryCollection => parse_geometry_collection(tokenizer),
    }
}

/// Requires the end of the input, Java's `SimpleWKTShapeParser.checkEOF`.
fn check_eof(tokenizer: &mut Tokenizer) -> Result<()> {
    let token = tokenizer.next_token();
    if token != Token::Eof {
        return Err(parse_error(
            format!(
                "expected end of WKT string but found additional text: {}",
                token_string(&token)
            ),
            tokenizer.line(),
        ));
    }
    Ok(())
}

/// Parses a WKT shape, Lucene's `SimpleWKTShapeParser.parse`.
///
/// `Ok(None)` is Lucene's `null`, returned for the `EMPTY` spelling.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the text is not valid WKT or the
/// shape it describes is invalid.
pub fn parse(wkt: &str) -> Result<Option<WktShape>> {
    parse_expected_type(wkt, None)
}

/// Parses a WKT shape, requiring it to be of the expected type, Lucene's
/// `SimpleWKTShapeParser.parseExpectedType`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when the text is not valid WKT, when the
/// type does not match, or when the shape it describes is invalid.
pub fn parse_expected_type(wkt: &str, shape_type: Option<ShapeType>) -> Result<Option<WktShape>> {
    let mut tokenizer = Tokenizer::new(wkt);
    let geometry = parse_geometry(&mut tokenizer, shape_type)?;
    check_eof(&mut tokenizer)?;
    Ok(geometry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_parsed_as_lon_lat() {
        match parse("POINT (30 10)").unwrap() {
            Some(WktShape::Point(point)) => assert_eq!(point, [30.0, 10.0]),
            other => panic!("expected a point, got {other:?}"),
        }
        // A third dimension is read and discarded.
        match parse("POINT (30 10 5)").unwrap() {
            Some(WktShape::Point(point)) => assert_eq!(point, [30.0, 10.0]),
            other => panic!("expected a point, got {other:?}"),
        }
        assert!(parse("POINT EMPTY").unwrap().is_none());
    }

    #[test]
    fn a_linestring_is_parsed() {
        match parse("LINESTRING (30 10, 10 30, 40 40)").unwrap() {
            Some(WktShape::Line(line)) => {
                assert_eq!(line.num_points(), 3);
                assert_eq!(line.lats(), vec![10.0, 30.0, 40.0]);
                assert_eq!(line.lons(), vec![30.0, 10.0, 40.0]);
            }
            other => panic!("expected a line, got {other:?}"),
        }
    }

    #[test]
    fn a_polygon_with_a_hole_is_parsed() {
        let wkt = "POLYGON ((35 10, 45 45, 15 40, 10 20, 35 10), \
                   (20 30, 35 35, 30 20, 20 30))";
        match parse(wkt).unwrap() {
            Some(WktShape::Polygon(polygon)) => {
                assert_eq!(polygon.num_points(), 5);
                assert_eq!(polygon.num_holes(), 1);
                assert_eq!(polygon.holes()[0].num_points(), 4);
            }
            other => panic!("expected a polygon, got {other:?}"),
        }
    }

    #[test]
    fn an_envelope_is_parsed() {
        match parse("BBOX (10, 20, 40, 30)").unwrap() {
            Some(WktShape::Rectangle(rectangle)) => {
                assert_eq!(rectangle.min_lon, 10.0);
                assert_eq!(rectangle.max_lon, 20.0);
                assert_eq!(rectangle.max_lat, 40.0);
                assert_eq!(rectangle.min_lat, 30.0);
            }
            other => panic!("expected a rectangle, got {other:?}"),
        }
    }

    #[test]
    fn a_geometry_collection_is_parsed() {
        let wkt = "GEOMETRYCOLLECTION (POINT (40 10), LINESTRING (10 10, 20 20))";
        match parse(wkt).unwrap() {
            Some(WktShape::GeometryCollection(shapes)) => {
                assert_eq!(shapes.len(), 2);
                assert!(matches!(shapes[0], Some(WktShape::Point(_))));
                assert!(matches!(shapes[1], Some(WktShape::Line(_))));
            }
            other => panic!("expected a collection, got {other:?}"),
        }
    }

    #[test]
    fn a_comment_is_skipped() {
        assert_eq!(
            parse("POINT (30 10) # trailing").unwrap(),
            parse("POINT (30 10)").unwrap()
        );
    }

    #[test]
    fn malformed_input_is_rejected() {
        assert!(parse("POINT (30)").is_err());
        assert!(parse("FOO (30 10)").is_err());
        assert!(parse("POINT (30 10) EXTRA").is_err());
        assert!(parse("POLYGON ((30 10, 40 40, 20 40, 10 20))").is_err());
        assert!(parse_expected_type("POINT (30 10)", Some(ShapeType::LineString)).is_err());
        assert!(parse_expected_type("LINESTRING (0 0, 1 1)", Some(ShapeType::LineString)).is_ok());
    }

    #[test]
    fn the_shape_types_resolve_by_name() {
        assert_eq!(ShapeType::for_name("bbOx").unwrap(), ShapeType::Envelope);
        assert_eq!(ShapeType::for_name("polygon").unwrap(), ShapeType::Polygon);
        assert_eq!(ShapeType::Envelope.wkt_name(), "BBOX");
        assert!(ShapeType::for_name("circle").is_err());
    }
}
