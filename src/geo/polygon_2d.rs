//! A polygon as a geometry component, Lucene's `Polygon2D`.

#![allow(clippy::too_many_arguments)]

use crate::error::Result;
use crate::index::Relation;

use super::component_2d::{
    Component2D, WithinRelation, contains_point, disjoint, point_in_triangle, within,
};
use super::edge_tree::{EdgeTree, create_tree};
use super::geometry::{LatLonGeometry, XYGeometry, lat_lon_geometry, xy_geometry};
use super::polygon::{Polygon, XYPolygon};
use super::xy_encoding_utils::float_array_to_double_array;

/// A polygon as a [`Component2D`], Lucene's `Polygon2D`.
pub struct Polygon2D {
    min_y: f64,
    max_y: f64,
    min_x: f64,
    max_x: f64,
    /// The holes as one component, or `None` when there are none.
    holes: Option<Box<dyn Component2D>>,
    tree: Box<EdgeTree>,
}

impl Polygon2D {
    fn new(
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        x: &[f64],
        y: &[f64],
        holes: Option<Box<dyn Component2D>>,
    ) -> Polygon2D {
        Polygon2D {
            min_y,
            max_y,
            min_x,
            max_x,
            holes,
            tree: create_tree(x, y).expect("a polygon has at least two vertices"),
        }
    }

    /// Builds a component from a lat/lon polygon, Lucene's
    /// `Polygon2D.create(Polygon)`.
    ///
    /// # Errors
    ///
    /// Propagates any error from building the hole components.
    pub fn from_polygon(polygon: &Polygon) -> Result<Box<dyn Component2D>> {
        let holes = if polygon.holes().is_empty() {
            None
        } else {
            let refs: Vec<&dyn LatLonGeometry> = polygon
                .holes()
                .iter()
                .map(|hole| hole as &dyn LatLonGeometry)
                .collect();
            Some(lat_lon_geometry(&refs)?)
        };
        Ok(Box::new(Polygon2D::new(
            polygon.min_lon,
            polygon.max_lon,
            polygon.min_lat,
            polygon.max_lat,
            &polygon.poly_lons(),
            &polygon.poly_lats(),
            holes,
        )))
    }

    /// Builds a component from a cartesian polygon, Lucene's
    /// `Polygon2D.create(XYPolygon)`.
    ///
    /// # Errors
    ///
    /// Propagates any error from building the hole components.
    pub fn from_xy_polygon(polygon: &XYPolygon) -> Result<Box<dyn Component2D>> {
        let holes = if polygon.holes().is_empty() {
            None
        } else {
            let refs: Vec<&dyn XYGeometry> = polygon
                .holes()
                .iter()
                .map(|hole| hole as &dyn XYGeometry)
                .collect();
            Some(xy_geometry(&refs)?)
        };
        Ok(Box::new(Polygon2D::new(
            f64::from(polygon.min_x),
            f64::from(polygon.max_x),
            f64::from(polygon.min_y),
            f64::from(polygon.max_y),
            &float_array_to_double_array(&polygon.poly_x()),
            &float_array_to_double_array(&polygon.poly_y()),
            holes,
        )))
    }

    /// How many of the box's four corners the polygon contains: `0`, `4`, or
    /// something in between, Lucene's `Polygon2D.numberOfCorners`.
    fn number_of_corners(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> i32 {
        let mut contains_count = 0;
        if self.contains(min_x, min_y) {
            contains_count += 1;
        }
        if self.contains(max_x, min_y) {
            contains_count += 1;
        }
        if contains_count == 1 {
            return contains_count;
        }
        if self.contains(max_x, max_y) {
            contains_count += 1;
        }
        if contains_count == 2 {
            return contains_count;
        }
        if self.contains(min_x, max_y) {
            contains_count += 1;
        }
        contains_count
    }
}

impl Component2D for Polygon2D {
    fn min_x(&self) -> f64 {
        self.min_x
    }

    fn max_x(&self) -> f64 {
        self.max_x
    }

    fn min_y(&self) -> f64 {
        self.min_y
    }

    fn max_y(&self) -> f64 {
        self.max_y
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        if contains_point(x, y, self.min_x, self.max_x, self.min_y, self.max_y)
            && self.tree.contains(x, y)
        {
            return self
                .holes
                .as_ref()
                .is_none_or(|holes| !holes.contains(x, y));
        }
        false
    }

    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return Relation::CellOutsideQuery;
        }
        if within(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return Relation::CellCrossesQuery;
        }
        // A hole decides the answer whenever it is not simply disjoint.
        if let Some(holes) = &self.holes {
            let hole_relation = holes.relate(min_x, max_x, min_y, max_y);
            if hole_relation == Relation::CellCrossesQuery {
                return Relation::CellCrossesQuery;
            } else if hole_relation == Relation::CellInsideQuery {
                return Relation::CellOutsideQuery;
            }
        }
        // With all four corners inside and no hole in the way, the box is inside.
        let num_corners = self.number_of_corners(min_x, max_x, min_y, max_y);
        if num_corners == 4 {
            if self.tree.crosses_box(min_x, max_x, min_y, max_y, true) {
                return Relation::CellCrossesQuery;
            }
            return Relation::CellInsideQuery;
        } else if num_corners == 0 {
            if contains_point(self.tree.x1, self.tree.y1, min_x, max_x, min_y, max_y) {
                return Relation::CellCrossesQuery;
            }
            if self.tree.crosses_box(min_x, max_x, min_y, max_y, true) {
                return Relation::CellCrossesQuery;
            }
            return Relation::CellOutsideQuery;
        }
        Relation::CellCrossesQuery
    }

    fn intersects_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
    ) -> bool {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return false;
        }
        if self.contains(a_x, a_y)
            || self.contains(b_x, b_y)
            || self
                .tree
                .crosses_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, true)
        {
            return self.holes.as_ref().is_none_or(|holes| {
                !holes.contains_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y)
            });
        }
        false
    }

    fn intersects_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
    ) -> bool {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return false;
        }
        if self.contains(a_x, a_y)
            || self.contains(b_x, b_y)
            || self.contains(c_x, c_y)
            || point_in_triangle(
                min_x,
                max_x,
                min_y,
                max_y,
                self.tree.x1,
                self.tree.y1,
                a_x,
                a_y,
                b_x,
                b_y,
                c_x,
                c_y,
            )
            || self.tree.crosses_triangle(
                min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y, true,
            )
        {
            return self.holes.as_ref().is_none_or(|holes| {
                !holes.contains_triangle(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y)
            });
        }
        false
    }

    fn contains_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
    ) -> bool {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return false;
        }
        if self.contains(a_x, a_y)
            && self.contains(b_x, b_y)
            && !self
                .tree
                .crosses_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, false)
        {
            return self.holes.as_ref().is_none_or(|holes| {
                !holes.intersects_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y)
            });
        }
        false
    }

    fn contains_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        b_x: f64,
        b_y: f64,
        c_x: f64,
        c_y: f64,
    ) -> bool {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return false;
        }
        if self.contains(a_x, a_y)
            && self.contains(b_x, b_y)
            && self.contains(c_x, c_y)
            && !self.tree.crosses_triangle(
                min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y, false,
            )
        {
            return self.holes.as_ref().is_none_or(|holes| {
                !holes.intersects_triangle(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y)
            });
        }
        false
    }

    fn within_point(&self, x: f64, y: f64) -> WithinRelation {
        if self.contains(x, y) {
            WithinRelation::NotWithin
        } else {
            WithinRelation::Disjoint
        }
    }

    fn within_line(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        ab: bool,
        b_x: f64,
        b_y: f64,
    ) -> WithinRelation {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return WithinRelation::Disjoint;
        }
        if self.contains(a_x, a_y) || self.contains(b_x, b_y) {
            return WithinRelation::NotWithin;
        }
        if ab
            && self
                .tree
                .crosses_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, true)
        {
            return WithinRelation::NotWithin;
        }
        WithinRelation::Disjoint
    }

    fn within_triangle(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        a_x: f64,
        a_y: f64,
        ab: bool,
        b_x: f64,
        b_y: f64,
        bc: bool,
        c_x: f64,
        c_y: f64,
        ca: bool,
    ) -> WithinRelation {
        if disjoint(
            self.min_x, self.max_x, self.min_y, self.max_y, min_x, max_x, min_y, max_y,
        ) {
            return WithinRelation::Disjoint;
        }
        // A triangle point inside the polygon means the polygon cannot be within,
        // because points belong to the original indexed shape.
        if self.contains(a_x, a_y) || self.contains(b_x, b_y) || self.contains(c_x, c_y) {
            return WithinRelation::NotWithin;
        }

        let mut relation = WithinRelation::Disjoint;
        if self
            .tree
            .crosses_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, true)
        {
            if ab {
                return WithinRelation::NotWithin;
            }
            relation = WithinRelation::Candidate;
        }
        if self
            .tree
            .crosses_line(min_x, max_x, min_y, max_y, b_x, b_y, c_x, c_y, true)
        {
            if bc {
                return WithinRelation::NotWithin;
            }
            relation = WithinRelation::Candidate;
        }
        if self
            .tree
            .crosses_line(min_x, max_x, min_y, max_y, c_x, c_y, a_x, a_y, true)
        {
            if ca {
                return WithinRelation::NotWithin;
            }
            relation = WithinRelation::Candidate;
        }
        if relation == WithinRelation::Candidate {
            return WithinRelation::Candidate;
        }

        if point_in_triangle(
            min_x,
            max_x,
            min_y,
            max_y,
            self.tree.x1,
            self.tree.y1,
            a_x,
            a_y,
            b_x,
            b_y,
            c_x,
            c_y,
        ) {
            return WithinRelation::Candidate;
        }
        relation
    }
}
