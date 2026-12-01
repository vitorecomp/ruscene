//! Spatial queries over the points index, Lucene's `SpatialQuery`.
//!
//! A shape field indexes one encoded triangle per indexed geometry per
//! document, and a point field indexes one encoded latitude/longitude pair.
//! Both are answered the same way: walk the BKD tree, decide for each cell
//! whether the query region contains it, is cut through by it, or misses it,
//! and test the individual values of a cell the region cuts through.
//!
//! That per-cell decision is a [`SpatialVisitor`], Lucene's
//! `SpatialQuery.SpatialVisitor`. It is also the whole difference between the
//! concrete queries: a shape query decodes a triangle to get the geometry it
//! tests, a point query decodes two integers.
//!
//! The relation a document has with the query is decided from *every* value the
//! document indexed, which is why [`collect_matches`] accumulates per document
//! instead of collecting matches as they are found:
//!
//! * `INTERSECTS` and `CONTAINS` hold when *some* value satisfies the leaf
//!   predicate;
//! * `WITHIN` and `DISJOINT` hold when *every* value does.
//!
//! Lucene reaches the same answers with separate sparse and dense visitors,
//! choosing between them from how many documents have more than one value.
//! ruscene always runs the general walk — the same answer set, without the
//! special cases.

use std::collections::HashSet;
use std::fmt;

use crate::error::{Error, Result};
use crate::geo::component_2d::{Component2D, WithinRelation};
use crate::geo::geo_encoding_utils::{
    decode_latitude, decode_longitude, encode_latitude, encode_longitude,
};
use crate::geo::xy_encoding_utils;
use crate::index::{IndexReader, Relation};
use crate::search::{IndexSearcher, Query};
use crate::util::bkd::IntersectVisitor;
use crate::util::numeric::sortable_bytes_to_int;

use super::shape_field::{BYTES, DecodedTriangle, QueryRelation, TriangleType, decode_triangle};

/// The number of four-byte dimensions in an encoded shape triangle.
pub(crate) const SHAPE_DIMS: usize = 7;

/// The number of four-byte dimensions in an encoded latitude/longitude point.
pub(crate) const POINT_DIMS: usize = 2;

/// Which coordinate system an encoded triangle's integers describe.
///
/// The same 7 integers are stored either as quantized latitude/longitude or as
/// quantized cartesian coordinates; only the decoding differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Coord {
    /// Quantized latitude/longitude degrees, Lucene's `GeoEncodingUtils`.
    LatLon,
    /// Quantized cartesian coordinates, Lucene's `XYEncodingUtils`.
    Xy,
}

impl Coord {
    /// Decodes one encoded x coordinate to its double value.
    pub(crate) fn x(self, encoded: i32) -> f64 {
        match self {
            Coord::LatLon => decode_longitude(encoded),
            Coord::Xy => f64::from(xy_encoding_utils::decode(encoded)),
        }
    }

    /// Decodes one encoded y coordinate to its double value.
    pub(crate) fn y(self, encoded: i32) -> f64 {
        match self {
            Coord::LatLon => decode_latitude(encoded),
            Coord::Xy => f64::from(xy_encoding_utils::decode(encoded)),
        }
    }

    /// Encodes a component-space x back into this system's integer.
    pub(crate) fn encode_x(self, value: f64) -> Result<i32> {
        match self {
            Coord::LatLon => encode_longitude(value),
            Coord::Xy => xy_encoding_utils::encode(value as f32),
        }
    }

    /// Encodes a component-space y back into this system's integer.
    pub(crate) fn encode_y(self, value: f64) -> Result<i32> {
        match self {
            Coord::LatLon => encode_latitude(value),
            Coord::Xy => xy_encoding_utils::encode(value as f32),
        }
    }

    /// Decodes a point value's two dimensions into component-space `(x, y)`.
    ///
    /// A latitude/longitude value packs the latitude first and the longitude
    /// second, so its dimensions are `(y, x)`; a cartesian value packs x first,
    /// so its dimensions already are `(x, y)`.
    fn component_point(self, dim0: i32, dim1: i32) -> (f64, f64) {
        match self {
            Coord::LatLon => (decode_longitude(dim1), decode_latitude(dim0)),
            Coord::Xy => (
                f64::from(xy_encoding_utils::decode(dim0)),
                f64::from(xy_encoding_utils::decode(dim1)),
            ),
        }
    }
}

/// How the query region relates to each cell of the points tree and to each
/// indexed value, Lucene's `SpatialQuery.SpatialVisitor`.
///
/// `relate` sees a cell as the inclusive box its two packed corners describe;
/// `intersects`, `within` and `contains` see one indexed value's packed bytes.
pub(crate) trait SpatialVisitor {
    /// The relation between the cell spanning `[min, max]` and the query.
    fn relate(&self, min: &[u8], max: &[u8]) -> Relation;

    /// Whether the indexed value overlaps the query region.
    fn intersects(&self, packed: &[u8]) -> bool;

    /// Whether the indexed value lies entirely inside the query region.
    fn within(&self, packed: &[u8]) -> bool;

    /// How the query region relates to the indexed value.
    fn contains(&self, packed: &[u8]) -> WithinRelation;
}

impl SpatialVisitor for Box<dyn SpatialVisitor + '_> {
    fn relate(&self, min: &[u8], max: &[u8]) -> Relation {
        (**self).relate(min, max)
    }

    fn intersects(&self, packed: &[u8]) -> bool {
        (**self).intersects(packed)
    }

    fn within(&self, packed: &[u8]) -> bool {
        (**self).within(packed)
    }

    fn contains(&self, packed: &[u8]) -> WithinRelation {
        (**self).contains(packed)
    }
}

/// The cell relation the walk should use, given the cell's true relation.
///
/// `INTERSECTS` and `CONTAINS` prune a cell the query misses and accept one it
/// contains; `WITHIN` and `DISJOINT` only ever accept, never prune, because
/// their verdict is `every value`, and a value in a pruned cell still counts.
fn cell_relation(relation: Relation, query_relation: QueryRelation) -> Relation {
    match query_relation {
        QueryRelation::Intersects | QueryRelation::Contains => relation,
        QueryRelation::Within => match relation {
            Relation::CellOutsideQuery => Relation::CellCrossesQuery,
            other => other,
        },
        QueryRelation::Disjoint => match relation {
            Relation::CellOutsideQuery => Relation::CellInsideQuery,
            Relation::CellInsideQuery | Relation::CellCrossesQuery => Relation::CellCrossesQuery,
        },
    }
}

/// What one document's indexed values have shown about the query so far.
#[derive(Default)]
struct DocResults {
    /// Documents with at least one value that matched the leaf predicate.
    any: HashSet<i32>,
    /// Documents with at least one value that failed it.
    not_all: HashSet<i32>,
    /// Documents that have any indexed value at all.
    seen: HashSet<i32>,
    /// Documents whose query region is a candidate for being inside a value.
    candidate: HashSet<i32>,
    /// Documents with a value the query region is not within.
    not_within: HashSet<i32>,
}

impl DocResults {
    /// The matching documents for `relation`, sorted ascending.
    fn finish(&self, relation: QueryRelation) -> Vec<i32> {
        let mut docs: Vec<i32> = match relation {
            QueryRelation::Intersects => self.any.iter().copied().collect(),
            QueryRelation::Contains => self
                .candidate
                .difference(&self.not_within)
                .copied()
                .collect(),
            QueryRelation::Within | QueryRelation::Disjoint => {
                self.seen.difference(&self.not_all).copied().collect()
            }
        };
        docs.sort_unstable();
        docs
    }

    /// Records the whole-value verdict of a cell the walk accepted.
    fn accept_cell(&mut self, doc: i32, relation: QueryRelation) {
        match relation {
            QueryRelation::Intersects => {
                self.any.insert(doc);
            }
            // The query region contains the cell, so no value there can contain
            // it in turn.
            QueryRelation::Contains => {
                self.not_within.insert(doc);
            }
            QueryRelation::Within | QueryRelation::Disjoint => {
                self.seen.insert(doc);
            }
        }
    }

    /// Records the leaf verdict of one indexed value.
    fn accept_value(
        &mut self,
        doc: i32,
        relation: QueryRelation,
        visitor: &dyn SpatialVisitor,
        packed: &[u8],
    ) {
        match relation {
            QueryRelation::Intersects => {
                if visitor.intersects(packed) {
                    self.any.insert(doc);
                }
            }
            QueryRelation::Within => {
                self.seen.insert(doc);
                if !visitor.within(packed) {
                    self.not_all.insert(doc);
                }
            }
            QueryRelation::Disjoint => {
                self.seen.insert(doc);
                if visitor.intersects(packed) {
                    self.not_all.insert(doc);
                }
            }
            QueryRelation::Contains => match visitor.contains(packed) {
                WithinRelation::Candidate => {
                    self.candidate.insert(doc);
                }
                WithinRelation::NotWithin => {
                    self.not_within.insert(doc);
                }
                WithinRelation::Disjoint => {}
            },
        }
    }
}

/// The accumulating [`IntersectVisitor`] shared by every spatial query.
struct SpatialIntersectVisitor<'a> {
    visitor: &'a dyn SpatialVisitor,
    relation: QueryRelation,
    results: DocResults,
}

impl IntersectVisitor for SpatialIntersectVisitor<'_> {
    fn compare(&mut self, min: &[u8], max: &[u8]) -> Relation {
        cell_relation(self.visitor.relate(min, max), self.relation)
    }

    fn visit_doc(&mut self, doc: i32) {
        self.results.accept_cell(doc, self.relation);
    }

    fn visit_point(&mut self, doc: i32, packed_value: &[u8]) {
        self.results
            .accept_value(doc, self.relation, self.visitor, packed_value);
    }
}

/// The matching documents of a spatial query, each scored the constant `1.0`.
///
/// Lucene's `ConstantScoreScorer` over the visitors of
/// `SpatialQuery.getScorerSupplier`; the walk is the same, the score is not.
pub(crate) fn collect_matches(
    reader: &IndexReader,
    field: &str,
    relation: QueryRelation,
    visitor: &dyn SpatialVisitor,
    expected_dims: usize,
) -> Vec<(i32, f32)> {
    let Some(config) = reader.points_config(field) else {
        return Vec::new();
    };
    // A shape value is 7 four-byte dimensions and a point value is 2; a field
    // of any other shape is not one of ours, and querying one with the wrong
    // decoder would read past a value.
    if config.num_dims != expected_dims || config.bytes_per_dim != BYTES {
        return Vec::new();
    }
    let mut walk = SpatialIntersectVisitor {
        visitor,
        relation,
        results: DocResults::default(),
    };
    reader.points_intersect_visitor(field, &mut walk);
    walk.results
        .finish(relation)
        .into_iter()
        .map(|doc| (doc, 1.0))
        .collect()
}

/// The shared body of a shape query, Lucene's `SpatialQuery`.
///
/// A shape query holds the field, the relation the indexed shape must have with
/// the query region, and the region itself as a [`Component2D`]. The three
/// concrete queries differ only in how they decode the indexed triangle.
pub(crate) struct ShapeQuery {
    field: String,
    relation: QueryRelation,
    component: Box<dyn Component2D>,
    coord: Coord,
}

impl ShapeQuery {
    /// Validates the arguments every shape query shares.
    pub(crate) fn new(
        field: impl Into<String>,
        relation: QueryRelation,
        component: Box<dyn Component2D>,
        coord: Coord,
    ) -> Result<ShapeQuery> {
        let field = field.into();
        if field.is_empty() {
            return Err(Error::illegal_argument("field must not be null"));
        }
        Ok(ShapeQuery {
            field,
            relation,
            component,
            coord,
        })
    }

    /// The field name.
    pub(crate) fn field(&self) -> &str {
        &self.field
    }

    /// The relation the indexed shape must have with the query region.
    pub(crate) fn relation(&self) -> QueryRelation {
        self.relation
    }

    /// The query region.
    pub(crate) fn component(&self) -> &dyn Component2D {
        &*self.component
    }

    /// The visitor that decodes an indexed triangle and tests it.
    pub(crate) fn visitor(&self) -> ShapeSpatialVisitor<'_> {
        ShapeSpatialVisitor {
            component: &*self.component,
            coord: self.coord,
        }
    }

    /// Runs the query against a searcher.
    pub(crate) fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let visitor = self.visitor();
        Ok(collect_matches(
            searcher.reader(),
            &self.field,
            self.relation,
            &visitor,
            SHAPE_DIMS,
        ))
    }
}

impl fmt::Debug for ShapeQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShapeQuery")
            .field("field", &self.field)
            .field("relation", &self.relation)
            .field("coord", &self.coord)
            .finish()
    }
}

/// Decodes an indexed triangle and tests it against the query region.
pub(crate) struct ShapeSpatialVisitor<'a> {
    component: &'a dyn Component2D,
    coord: Coord,
}

impl ShapeSpatialVisitor<'_> {
    /// The decoded triangle, treating an unreadable value as no match.
    fn decode(&self, packed: &[u8]) -> Option<DecodedTriangle> {
        decode_triangle(packed).ok()
    }
}

impl SpatialVisitor for ShapeSpatialVisitor<'_> {
    fn relate(&self, min: &[u8], max: &[u8]) -> Relation {
        let min_y = self.coord.y(sortable_bytes_to_int(&min[..BYTES]));
        let min_x = self.coord.x(sortable_bytes_to_int(&min[BYTES..2 * BYTES]));
        let max_y = self
            .coord
            .y(sortable_bytes_to_int(&max[2 * BYTES..3 * BYTES]));
        let max_x = self
            .coord
            .x(sortable_bytes_to_int(&max[3 * BYTES..4 * BYTES]));
        self.component.relate(min_x, max_x, min_y, max_y)
    }

    fn intersects(&self, packed: &[u8]) -> bool {
        let Some(triangle) = self.decode(packed) else {
            return false;
        };
        let coord = self.coord;
        match triangle.triangle_type {
            TriangleType::Point => self
                .component
                .contains(coord.x(triangle.a_x), coord.y(triangle.a_y)),
            TriangleType::Line => self.component.intersects_line_segment(
                coord.x(triangle.a_x),
                coord.y(triangle.a_y),
                coord.x(triangle.b_x),
                coord.y(triangle.b_y),
            ),
            TriangleType::Triangle => self.component.intersects_triangle_points(
                coord.x(triangle.a_x),
                coord.y(triangle.a_y),
                coord.x(triangle.b_x),
                coord.y(triangle.b_y),
                coord.x(triangle.c_x),
                coord.y(triangle.c_y),
            ),
        }
    }

    fn within(&self, packed: &[u8]) -> bool {
        let Some(triangle) = self.decode(packed) else {
            return false;
        };
        let coord = self.coord;
        match triangle.triangle_type {
            TriangleType::Point => self
                .component
                .contains(coord.x(triangle.a_x), coord.y(triangle.a_y)),
            TriangleType::Line => self.component.contains_line_segment(
                coord.x(triangle.a_x),
                coord.y(triangle.a_y),
                coord.x(triangle.b_x),
                coord.y(triangle.b_y),
            ),
            TriangleType::Triangle => self.component.contains_triangle_points(
                coord.x(triangle.a_x),
                coord.y(triangle.a_y),
                coord.x(triangle.b_x),
                coord.y(triangle.b_y),
                coord.x(triangle.c_x),
                coord.y(triangle.c_y),
            ),
        }
    }

    fn contains(&self, packed: &[u8]) -> WithinRelation {
        let Some(triangle) = self.decode(packed) else {
            return WithinRelation::Disjoint;
        };
        let coord = self.coord;
        match triangle.triangle_type {
            TriangleType::Point => self
                .component
                .within_point(coord.x(triangle.a_x), coord.y(triangle.a_y)),
            TriangleType::Line => self.component.within_line_segment(
                coord.x(triangle.a_x),
                coord.y(triangle.a_y),
                triangle.ab,
                coord.x(triangle.b_x),
                coord.y(triangle.b_y),
            ),
            TriangleType::Triangle => self.component.within_triangle_points(
                coord.x(triangle.a_x),
                coord.y(triangle.a_y),
                triangle.ab,
                coord.x(triangle.b_x),
                coord.y(triangle.b_y),
                triangle.bc,
                coord.x(triangle.c_x),
                coord.y(triangle.c_y),
                triangle.ca,
            ),
        }
    }
}

/// The shared body of a point query, Lucene's `SpatialQuery` as used by
/// `LatLonPointQuery` and `XYPointInGeometryQuery`.
///
/// It is a [`ShapeQuery`] that decodes two integers per value instead of a
/// triangle, and whose cell relation is taken in the encoded space first: a cell
/// whose quantized range misses the query region's own encoded range is outside
/// regardless of what the region says. The coordinate system decides how the
/// two dimensions decode.
pub(crate) struct PointQuery {
    field: String,
    relation: QueryRelation,
    coord: Coord,
    component: Box<dyn Component2D>,
    bounds: EncodedBounds,
}

/// A query region's bounding box in the encoded space of one coordinate system.
///
/// Dimension 0 is a latitude/longitude value's latitude and a cartesian value's
/// x; dimension 1 is the other coordinate.
#[derive(Clone, Copy, Debug)]
struct EncodedBounds {
    dim0_min: i32,
    dim0_max: i32,
    dim1_min: i32,
    dim1_max: i32,
}

impl EncodedBounds {
    /// Encodes a component's bounding box, Lucene's
    /// `SpatialQuery.getSpatialVisitor`.
    fn of(component: &dyn Component2D, coord: Coord) -> Result<EncodedBounds> {
        Ok(EncodedBounds {
            dim0_min: coord.encode_y(component.min_y())?,
            dim0_max: coord.encode_y(component.max_y())?,
            dim1_min: coord.encode_x(component.min_x())?,
            dim1_max: coord.encode_x(component.max_x())?,
        })
    }
}

impl PointQuery {
    /// Validates the arguments every point query shares.
    pub(crate) fn new(
        field: impl Into<String>,
        relation: QueryRelation,
        coord: Coord,
        component: Box<dyn Component2D>,
    ) -> Result<PointQuery> {
        let field = field.into();
        if field.is_empty() {
            return Err(Error::illegal_argument("field must not be null"));
        }
        let bounds = EncodedBounds::of(&*component, coord)?;
        Ok(PointQuery {
            field,
            relation,
            coord,
            component,
            bounds,
        })
    }

    /// The field name.
    pub(crate) fn field(&self) -> &str {
        &self.field
    }

    /// The relation the indexed point must have with the query region.
    pub(crate) fn relation(&self) -> QueryRelation {
        self.relation
    }

    /// The query region.
    pub(crate) fn component(&self) -> &dyn Component2D {
        &*self.component
    }

    /// The visitor that decodes an indexed point and tests it.
    pub(crate) fn visitor(&self) -> PointSpatialVisitor<'_> {
        PointSpatialVisitor {
            coord: self.coord,
            component: &*self.component,
            bounds: self.bounds,
        }
    }

    /// Runs the query against a searcher.
    pub(crate) fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let visitor = self.visitor();
        Ok(collect_matches(
            searcher.reader(),
            &self.field,
            self.relation,
            &visitor,
            POINT_DIMS,
        ))
    }
}

impl fmt::Debug for PointQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PointQuery")
            .field("field", &self.field)
            .field("relation", &self.relation)
            .finish()
    }
}

/// Decodes an indexed point and tests it against the query region.
pub(crate) struct PointSpatialVisitor<'a> {
    coord: Coord,
    component: &'a dyn Component2D,
    bounds: EncodedBounds,
}

impl PointSpatialVisitor<'_> {
    /// The two encoded dimensions of an indexed value.
    fn decode(packed: &[u8]) -> (i32, i32) {
        (
            sortable_bytes_to_int(&packed[..BYTES]),
            sortable_bytes_to_int(&packed[BYTES..2 * BYTES]),
        )
    }

    /// Whether the encoded point is inside the query region.
    ///
    /// Lucene runs the point through a precomputed grid of sub-boxes
    /// (`GeoEncodingUtils.Component2DPredicate`) as a fast path; that grid can
    /// only say inside, outside or ask the region, so testing the region
    /// directly gives the same answer. ruscene always takes the direct route.
    fn contains_value(&self, packed: &[u8]) -> bool {
        let (dim0, dim1) = Self::decode(packed);
        let (x, y) = self.coord.component_point(dim0, dim1);
        self.component.contains(x, y)
    }
}

impl SpatialVisitor for PointSpatialVisitor<'_> {
    fn relate(&self, min: &[u8], max: &[u8]) -> Relation {
        let (dim0_min, dim1_min) = Self::decode(min);
        let (dim0_max, dim1_max) = Self::decode(max);
        if dim0_min > self.bounds.dim0_max || dim0_max < self.bounds.dim0_min {
            return Relation::CellOutsideQuery;
        }
        if dim1_min > self.bounds.dim1_max || dim1_max < self.bounds.dim1_min {
            return Relation::CellOutsideQuery;
        }
        let (min_x, min_y) = self.coord.component_point(dim0_min, dim1_min);
        let (max_x, max_y) = self.coord.component_point(dim0_max, dim1_max);
        self.component.relate(min_x, max_x, min_y, max_y)
    }

    fn intersects(&self, packed: &[u8]) -> bool {
        self.contains_value(packed)
    }

    fn within(&self, packed: &[u8]) -> bool {
        self.contains_value(packed)
    }

    fn contains(&self, packed: &[u8]) -> WithinRelation {
        let (dim0, dim1) = Self::decode(packed);
        let (x, y) = self.coord.component_point(dim0, dim1);
        self.component.within_point(x, y)
    }
}

/// A query over the points indexed by a `LatLonPoint` field,
/// Lucene's `LatLonPointQuery`.
///
/// See the factory functions on [`lat_lon_point`](super::lat_lon_point).
pub struct LatLonPointQuery {
    inner: PointQuery,
}

impl LatLonPointQuery {
    /// Creates a query from an already built query region.
    pub(crate) fn from_component(
        field: impl Into<String>,
        relation: QueryRelation,
        component: Box<dyn Component2D>,
    ) -> Result<LatLonPointQuery> {
        Ok(LatLonPointQuery {
            inner: PointQuery::new(field, relation, Coord::LatLon, component)?,
        })
    }
}

impl Query for LatLonPointQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        self.inner.matches(searcher)
    }

    fn describe(&self) -> String {
        describe_point("LatLonPointQuery", &self.inner)
    }
}

impl fmt::Debug for LatLonPointQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LatLonPointQuery({:?})", self.inner)
    }
}

impl fmt::Debug for XYPointInGeometryQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "XYPointInGeometryQuery({:?})", self.inner)
    }
}

/// A query over the points indexed by an `XYPointField`,
/// Lucene's `XYPointInGeometryQuery`.
///
/// Unlike [`LatLonPointQuery`], Lucene's cartesian point query has no relation:
/// a point either falls inside the query region or it does not. It is the
/// membership test [`QueryRelation::Intersects`] gives a point.
///
/// See the factory functions on [`xy_point`](super::xy_point).
pub struct XYPointInGeometryQuery {
    inner: PointQuery,
}

impl XYPointInGeometryQuery {
    /// Creates a query from an already built query region.
    pub(crate) fn from_component(
        field: impl Into<String>,
        component: Box<dyn Component2D>,
    ) -> Result<XYPointInGeometryQuery> {
        Ok(XYPointInGeometryQuery {
            inner: PointQuery::new(field, QueryRelation::Intersects, Coord::Xy, component)?,
        })
    }
}

impl Query for XYPointInGeometryQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        self.inner.matches(searcher)
    }

    fn describe(&self) -> String {
        describe_point("XYPointInGeometryQuery", &self.inner)
    }
}

/// The human-readable description of a point query, shared by
/// [`LatLonPointQuery`] and [`XYPointInGeometryQuery`].
fn describe_point(name: &str, query: &PointQuery) -> String {
    let component = query.component();
    format!(
        "{name}: field={}: relation={:?}: bbox=[{},{} x {},{}]",
        query.field(),
        query.relation(),
        component.min_x(),
        component.max_x(),
        component.min_y(),
        component.max_y()
    )
}

/// A query over the triangles indexed by a `LatLonShape` field,
/// Lucene's `LatLonShapeQuery`.
///
/// See the factory functions on [`lat_lon_shape`](super::lat_lon_shape).
pub struct LatLonShapeQuery {
    inner: ShapeQuery,
}

impl LatLonShapeQuery {
    /// Creates a query from an already built query region.
    pub(crate) fn from_component(
        field: impl Into<String>,
        relation: QueryRelation,
        component: Box<dyn Component2D>,
    ) -> Result<LatLonShapeQuery> {
        Ok(LatLonShapeQuery {
            inner: ShapeQuery::new(field, relation, component, Coord::LatLon)?,
        })
    }
}

impl Query for LatLonShapeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        self.inner.matches(searcher)
    }

    fn describe(&self) -> String {
        describe_shape("LatLonShapeQuery", &self.inner)
    }
}

impl fmt::Debug for LatLonShapeQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LatLonShapeQuery({:?})", self.inner)
    }
}

/// A query over the triangles indexed by an `XYShape` field,
/// Lucene's `XYShapeQuery`.
pub struct XYShapeQuery {
    inner: ShapeQuery,
}

impl XYShapeQuery {
    /// Creates a query from an already built query region.
    pub(crate) fn from_component(
        field: impl Into<String>,
        relation: QueryRelation,
        component: Box<dyn Component2D>,
    ) -> Result<XYShapeQuery> {
        Ok(XYShapeQuery {
            inner: ShapeQuery::new(field, relation, component, Coord::Xy)?,
        })
    }
}

impl Query for XYShapeQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        self.inner.matches(searcher)
    }

    fn describe(&self) -> String {
        describe_shape("XYShapeQuery", &self.inner)
    }
}

impl fmt::Debug for XYShapeQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "XYShapeQuery({:?})", self.inner)
    }
}

/// The `toString` of a shape query, Lucene's `SpatialQuery.toString`.
///
/// Lucene prints the geometries themselves; ruscene keeps only the region they
/// became, so it prints that region's bounding box.
fn describe_shape(name: &str, query: &ShapeQuery) -> String {
    let component = query.component();
    format!(
        "{name}: field={}: relation={:?}: bbox=[{},{} x {},{}]",
        query.field(),
        query.relation(),
        component.min_x(),
        component.max_x(),
        component.min_y(),
        component.max_y()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Geometry;

    #[test]
    fn the_query_relation_reaches_the_borrowed_walk() {
        let rectangle = crate::geo::Rectangle::new(0.0, 1.0, 0.0, 1.0).unwrap();
        let query = ShapeQuery::new(
            "shape",
            QueryRelation::Intersects,
            rectangle.to_component_2d().unwrap(),
            Coord::LatLon,
        )
        .unwrap();
        assert_eq!(query.field(), "shape");
        assert_eq!(query.relation(), QueryRelation::Intersects);
        assert_eq!(query.component().min_x(), 0.0);
    }

    #[test]
    fn an_empty_field_is_rejected() {
        let rectangle = crate::geo::Rectangle::new(0.0, 1.0, 0.0, 1.0).unwrap();
        let error = ShapeQuery::new(
            "",
            QueryRelation::Intersects,
            rectangle.to_component_2d().unwrap(),
            Coord::LatLon,
        )
        .unwrap_err();
        assert!(matches!(error, Error::IllegalArgument(_)));
    }
}
