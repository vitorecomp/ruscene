//! A polyline as a geometry component, Lucene's `Line2D`.

#![allow(clippy::too_many_arguments)]

use crate::index::Relation;

use super::component_2d::{Component2D, WithinRelation, disjoint, point_in_triangle, within};
use super::edge_tree::{EdgeTree, create_tree};
use super::line::{Line, XYLine};
use super::xy_encoding_utils::float_array_to_double_array;

/// A polyline as a [`Component2D`], Lucene's `Line2D`.
pub struct Line2D {
    min_y: f64,
    max_y: f64,
    min_x: f64,
    max_x: f64,
    tree: Box<EdgeTree>,
}

impl Line2D {
    fn new(min_x: f64, max_x: f64, min_y: f64, max_y: f64, x: &[f64], y: &[f64]) -> Line2D {
        Line2D {
            min_y,
            max_y,
            min_x,
            max_x,
            tree: create_tree(x, y).expect("a line has at least two vertices"),
        }
    }

    /// Builds a component from a lat/lon polyline, Lucene's
    /// `Line2D.create(Line)`.
    pub fn from_line(line: &Line) -> Line2D {
        Line2D::new(
            line.min_lon,
            line.max_lon,
            line.min_lat,
            line.max_lat,
            &line.lons(),
            &line.lats(),
        )
    }

    /// Builds a component from a cartesian polyline, Lucene's
    /// `Line2D.create(XYLine)`.
    pub fn from_xy_line(line: &XYLine) -> Line2D {
        Line2D::new(
            f64::from(line.min_x),
            f64::from(line.max_x),
            f64::from(line.min_y),
            f64::from(line.max_y),
            &float_array_to_double_array(&line.xs()),
            &float_array_to_double_array(&line.ys()),
        )
    }
}

impl Component2D for Line2D {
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
        if super::component_2d::contains_point(x, y, self.min_x, self.max_x, self.min_y, self.max_y)
        {
            return self.tree.is_point_on_line(x, y);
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
        if self.tree.crosses_box(min_x, max_x, min_y, max_y, true) {
            return Relation::CellCrossesQuery;
        }
        Relation::CellOutsideQuery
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
        self.tree
            .crosses_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, true)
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
        point_in_triangle(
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
        ) || self.tree.crosses_triangle(
            min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y, c_x, c_y, true,
        )
    }

    fn contains_line(
        &self,
        _min_x: f64,
        _max_x: f64,
        _min_y: f64,
        _max_y: f64,
        _a_x: f64,
        _a_y: f64,
        _b_x: f64,
        _b_y: f64,
    ) -> bool {
        false
    }

    fn contains_triangle(
        &self,
        _min_x: f64,
        _max_x: f64,
        _min_y: f64,
        _max_y: f64,
        _a_x: f64,
        _a_y: f64,
        _b_x: f64,
        _b_y: f64,
        _c_x: f64,
        _c_y: f64,
    ) -> bool {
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
        if ab && self.intersects_line(min_x, max_x, min_y, max_y, a_x, a_y, b_x, b_y) {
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

        let mut relation = WithinRelation::Disjoint;
        // An edge crossing an edge that belongs to the shape means it cannot be
        // within; crossing only edges that do not belong to it is a candidate.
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

        // Finally, the line may be wholly inside the triangle.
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
