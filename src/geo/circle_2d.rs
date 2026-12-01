//! A circle as a geometry component, Lucene's `Circle2D`.
//!
//! The spatial logic is delegated to a [`DistanceCalculator`]: cartesian
//! distance for [`XYCircle`], haversine distance for [`Circle`].

#![allow(clippy::too_many_arguments)]

use crate::error::Result;
use crate::index::Relation;
use crate::util::sloppy_math::haversin_sort_key;

use super::circle::{Circle, XYCircle};
use super::component_2d::{
    Component2D, WithinRelation, contains_point, disjoint, point_in_triangle, within,
};
use super::geo_utils::{MAX_LON_INCL, MIN_LON_INCL, distance_query_sort_key, relate};
use super::rectangle::Rectangle;
use super::xy_rectangle::XYRectangle;

/// The distance logic behind a [`Circle2D`].
trait DistanceCalculator: Send + Sync {
    /// Whether the point lies within the circle.
    fn contains(&self, x: f64, y: f64) -> bool;
    /// Whether the segment `a`-`b` passes within the circle's radius.
    fn intersects_line(&self, a_x: f64, a_y: f64, b_x: f64, b_y: f64) -> bool;
    /// How the circle relates to the box.
    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation;
    /// Whether the box misses the circle's bounding box.
    fn disjoint(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> bool;
    /// Whether the box contains the circle's bounding box.
    fn within(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> bool;
    /// The minimum x of the circle's bounding box.
    fn min_x(&self) -> f64;
    /// The maximum x of the circle's bounding box.
    fn max_x(&self) -> f64;
    /// The minimum y of the circle's bounding box.
    fn min_y(&self) -> f64;
    /// The maximum y of the circle's bounding box.
    fn max_y(&self) -> f64;
    /// The centre's x.
    fn x(&self) -> f64;
    /// The centre's y.
    fn y(&self) -> f64;
}

/// A circle as a [`Component2D`], Lucene's `Circle2D`.
pub struct Circle2D {
    calculator: Box<dyn DistanceCalculator>,
}

impl Circle2D {
    fn new(calculator: Box<dyn DistanceCalculator>) -> Circle2D {
        Circle2D { calculator }
    }

    /// Builds a component from a cartesian circle, Lucene's
    /// `Circle2D.create(XYCircle)`.
    ///
    /// # Errors
    ///
    /// Propagates any error from building the circle's bounding box.
    pub fn from_xy_circle(circle: &XYCircle) -> Result<Circle2D> {
        Ok(Circle2D::new(Box::new(CartesianDistance::new(
            circle.x(),
            circle.y(),
            circle.radius(),
        )?)))
    }

    /// Builds a component from a lat/lon circle, Lucene's
    /// `Circle2D.create(Circle)`.
    ///
    /// # Errors
    ///
    /// Propagates any error from building the circle's bounding box.
    pub fn from_circle(circle: &Circle) -> Result<Circle2D> {
        Ok(Circle2D::new(Box::new(HaversinDistance::new(
            circle.lon(),
            circle.lat(),
            circle.radius(),
        )?)))
    }
}

/// Whether the circle centred at `center_x`/`center_y` meets the segment
/// `a`-`b`, Lucene's `Circle2D.intersectsLine`.
fn circle_intersects_line(
    center_x: f64,
    center_y: f64,
    a_x: f64,
    a_y: f64,
    b_x: f64,
    b_y: f64,
    calculator: &dyn DistanceCalculator,
) -> bool {
    // The closest point to the line, from
    // https://stackoverflow.com/questions/3120357/get-closest-point-to-a-line.
    let vector_apx = center_x - a_x;
    let vector_apy = center_y - a_y;

    let vector_abx = b_x - a_x;
    let vector_aby = b_y - a_y;

    let magnitude_ab = vector_abx * vector_abx + vector_aby * vector_aby;
    let dot_product = vector_apx * vector_abx + vector_apy * vector_aby;

    let distance = dot_product / magnitude_ab;

    if distance < 0.0 || distance > 1.0 {
        return false;
    }

    let p_x = a_x + vector_abx * distance;
    let p_y = a_y + vector_aby * distance;

    let min_x = a_x.min(b_x);
    let min_y = a_y.min(b_y);
    let max_x = a_x.max(b_x);
    let max_y = a_y.max(b_y);

    if p_x >= min_x && p_x <= max_x && p_y >= min_y && p_y <= max_y {
        return calculator.contains(p_x, p_y);
    }
    false
}

impl Component2D for Circle2D {
    fn min_x(&self) -> f64 {
        self.calculator.min_x()
    }

    fn max_x(&self) -> f64 {
        self.calculator.max_x()
    }

    fn min_y(&self) -> f64 {
        self.calculator.min_y()
    }

    fn max_y(&self) -> f64 {
        self.calculator.max_y()
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        self.calculator.contains(x, y)
    }

    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation {
        if self.calculator.disjoint(min_x, max_x, min_y, max_y) {
            return Relation::CellOutsideQuery;
        }
        if self.calculator.within(min_x, max_x, min_y, max_y) {
            return Relation::CellCrossesQuery;
        }
        self.calculator.relate(min_x, max_x, min_y, max_y)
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
        if self.calculator.disjoint(min_x, max_x, min_y, max_y) {
            return false;
        }
        self.contains(a_x, a_y)
            || self.contains(b_x, b_y)
            || self.calculator.intersects_line(a_x, a_y, b_x, b_y)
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
        if self.calculator.disjoint(min_x, max_x, min_y, max_y) {
            return false;
        }
        self.contains(a_x, a_y)
            || self.contains(b_x, b_y)
            || self.contains(c_x, c_y)
            || point_in_triangle(
                min_x,
                max_x,
                min_y,
                max_y,
                self.calculator.x(),
                self.calculator.y(),
                a_x,
                a_y,
                b_x,
                b_y,
                c_x,
                c_y,
            )
            || self.calculator.intersects_line(a_x, a_y, b_x, b_y)
            || self.calculator.intersects_line(b_x, b_y, c_x, c_y)
            || self.calculator.intersects_line(c_x, c_y, a_x, a_y)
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
        if self.calculator.disjoint(min_x, max_x, min_y, max_y) {
            return false;
        }
        self.contains(a_x, a_y) && self.contains(b_x, b_y)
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
        if self.calculator.disjoint(min_x, max_x, min_y, max_y) {
            return false;
        }
        self.contains(a_x, a_y) && self.contains(b_x, b_y) && self.contains(c_x, c_y)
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
        if self.calculator.disjoint(min_x, max_x, min_y, max_y) {
            return WithinRelation::Disjoint;
        }
        // A point inside the circle means the shape cannot be within it.
        if self.contains(a_x, a_y) || self.contains(b_x, b_y) {
            return WithinRelation::NotWithin;
        }
        if ab && self.calculator.intersects_line(a_x, a_y, b_x, b_y) {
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
        if self.calculator.disjoint(min_x, max_x, min_y, max_y) {
            return WithinRelation::Disjoint;
        }

        // A point inside the circle means the shape cannot be within it.
        if self.contains(a_x, a_y) || self.contains(b_x, b_y) || self.contains(c_x, c_y) {
            return WithinRelation::NotWithin;
        }

        // Only edges owned by the original polygon matter.
        if ab && self.calculator.intersects_line(a_x, a_y, b_x, b_y) {
            return WithinRelation::NotWithin;
        }
        if bc && self.calculator.intersects_line(b_x, b_y, c_x, c_y) {
            return WithinRelation::NotWithin;
        }
        if ca && self.calculator.intersects_line(c_x, c_y, a_x, a_y) {
            return WithinRelation::NotWithin;
        }

        // A centre inside the triangle makes the circle a candidate; it must be
        // inside for the circle to be one of the triangle's points.
        if point_in_triangle(
            min_x,
            max_x,
            min_y,
            max_y,
            self.calculator.x(),
            self.calculator.y(),
            a_x,
            a_y,
            b_x,
            b_y,
            c_x,
            c_y,
        ) {
            return WithinRelation::Candidate;
        }
        WithinRelation::Disjoint
    }
}

/// The distance logic for cartesian circles.
struct CartesianDistance {
    center_x: f64,
    center_y: f64,
    radius_squared: f64,
    rectangle: XYRectangle,
}

impl CartesianDistance {
    fn new(center_x: f32, center_y: f32, radius: f32) -> Result<CartesianDistance> {
        Ok(CartesianDistance {
            center_x: f64::from(center_x),
            center_y: f64::from(center_y),
            rectangle: XYRectangle::from_point_distance(center_x, center_y, radius)?,
            // The product is taken in double precision.
            radius_squared: f64::from(radius) * f64::from(radius),
        })
    }
}

impl DistanceCalculator for CartesianDistance {
    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation {
        if contains_point(self.center_x, self.center_y, min_x, max_x, min_y, max_y) {
            if self.contains(min_x, min_y)
                && self.contains(max_x, min_y)
                && self.contains(max_x, max_y)
                && self.contains(min_x, max_y)
            {
                // Fully enclosed: everything under this subtree matches.
                return Relation::CellInsideQuery;
            }
        } else {
            // The circle is not fully inside, so compute the closest distance.
            let mut sum_of_squared_diffs = 0.0_f64;
            if self.center_x < min_x {
                let diff = min_x - self.center_x;
                sum_of_squared_diffs += diff * diff;
            } else if self.center_x > max_x {
                let diff = max_x - self.center_x;
                sum_of_squared_diffs += diff * diff;
            }
            if self.center_y < min_y {
                let diff = min_y - self.center_y;
                sum_of_squared_diffs += diff * diff;
            } else if self.center_y > max_y {
                let diff = max_y - self.center_y;
                sum_of_squared_diffs += diff * diff;
            }
            if sum_of_squared_diffs > self.radius_squared {
                return Relation::CellOutsideQuery;
            }
        }
        Relation::CellCrossesQuery
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        if contains_point(
            x,
            y,
            f64::from(self.rectangle.min_x),
            f64::from(self.rectangle.max_x),
            f64::from(self.rectangle.min_y),
            f64::from(self.rectangle.max_y),
        ) {
            let diff_x = x - self.center_x;
            let diff_y = y - self.center_y;
            return diff_x * diff_x + diff_y * diff_y <= self.radius_squared;
        }
        false
    }

    fn intersects_line(&self, a_x: f64, a_y: f64, b_x: f64, b_y: f64) -> bool {
        circle_intersects_line(self.center_x, self.center_y, a_x, a_y, b_x, b_y, self)
    }

    fn disjoint(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> bool {
        disjoint(
            f64::from(self.rectangle.min_x),
            f64::from(self.rectangle.max_x),
            f64::from(self.rectangle.min_y),
            f64::from(self.rectangle.max_y),
            min_x,
            max_x,
            min_y,
            max_y,
        )
    }

    fn within(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> bool {
        within(
            f64::from(self.rectangle.min_x),
            f64::from(self.rectangle.max_x),
            f64::from(self.rectangle.min_y),
            f64::from(self.rectangle.max_y),
            min_x,
            max_x,
            min_y,
            max_y,
        )
    }

    fn min_x(&self) -> f64 {
        f64::from(self.rectangle.min_x)
    }

    fn max_x(&self) -> f64 {
        f64::from(self.rectangle.max_x)
    }

    fn min_y(&self) -> f64 {
        f64::from(self.rectangle.min_y)
    }

    fn max_y(&self) -> f64 {
        f64::from(self.rectangle.max_y)
    }

    fn x(&self) -> f64 {
        self.center_x
    }

    fn y(&self) -> f64 {
        self.center_y
    }
}

/// The distance logic for lat/lon circles.
struct HaversinDistance {
    center_lat: f64,
    center_lon: f64,
    sort_key: f64,
    axis_lat: f64,
    rectangle: Rectangle,
    crosses_dateline: bool,
}

impl HaversinDistance {
    fn new(center_lon: f64, center_lat: f64, radius: f64) -> Result<HaversinDistance> {
        let rectangle = Rectangle::from_point_distance(center_lat, center_lon, radius)?;
        Ok(HaversinDistance {
            center_lat,
            center_lon,
            sort_key: distance_query_sort_key(radius),
            axis_lat: Rectangle::axis_lat(center_lat, radius),
            crosses_dateline: rectangle.min_lon > rectangle.max_lon,
            rectangle,
        })
    }
}

impl DistanceCalculator for HaversinDistance {
    fn relate(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Relation {
        // Longitude is X, latitude is Y.
        relate(
            min_y,
            max_y,
            min_x,
            max_x,
            self.center_lat,
            self.center_lon,
            self.sort_key,
            self.axis_lat,
        )
        .expect("a BKD cell does not cross the dateline")
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        if self.crosses_dateline {
            if contains_point(
                x,
                y,
                self.rectangle.min_lon,
                MAX_LON_INCL,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
            ) || contains_point(
                x,
                y,
                MIN_LON_INCL,
                self.rectangle.max_lon,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
            ) {
                return haversin_sort_key(y, x, self.center_lat, self.center_lon) <= self.sort_key;
            }
        } else if contains_point(
            x,
            y,
            self.rectangle.min_lon,
            self.rectangle.max_lon,
            self.rectangle.min_lat,
            self.rectangle.max_lat,
        ) {
            return haversin_sort_key(y, x, self.center_lat, self.center_lon) <= self.sort_key;
        }
        false
    }

    fn intersects_line(&self, a_x: f64, a_y: f64, b_x: f64, b_y: f64) -> bool {
        if circle_intersects_line(self.center_lon, self.center_lat, a_x, a_y, b_x, b_y, self) {
            return true;
        }
        if self.crosses_dateline {
            let shifted_center_lon = if self.center_lon > 0.0 {
                self.center_lon - 360.0
            } else {
                self.center_lon + 360.0
            };
            return circle_intersects_line(
                shifted_center_lon,
                self.center_lat,
                a_x,
                a_y,
                b_x,
                b_y,
                self,
            );
        }
        false
    }

    fn disjoint(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> bool {
        if self.crosses_dateline {
            disjoint(
                self.rectangle.min_lon,
                MAX_LON_INCL,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
                min_x,
                max_x,
                min_y,
                max_y,
            ) && disjoint(
                MIN_LON_INCL,
                self.rectangle.max_lon,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
                min_x,
                max_x,
                min_y,
                max_y,
            )
        } else {
            disjoint(
                self.rectangle.min_lon,
                self.rectangle.max_lon,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
                min_x,
                max_x,
                min_y,
                max_y,
            )
        }
    }

    fn within(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> bool {
        if self.crosses_dateline {
            within(
                self.rectangle.min_lon,
                MAX_LON_INCL,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
                min_x,
                max_x,
                min_y,
                max_y,
            ) || within(
                MIN_LON_INCL,
                self.rectangle.max_lon,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
                min_x,
                max_x,
                min_y,
                max_y,
            )
        } else {
            within(
                self.rectangle.min_lon,
                self.rectangle.max_lon,
                self.rectangle.min_lat,
                self.rectangle.max_lat,
                min_x,
                max_x,
                min_y,
                max_y,
            )
        }
    }

    fn min_x(&self) -> f64 {
        if self.crosses_dateline {
            // A `Component2D` cannot be a box that crosses the dateline.
            return MIN_LON_INCL;
        }
        self.rectangle.min_lon
    }

    fn max_x(&self) -> f64 {
        if self.crosses_dateline {
            return MAX_LON_INCL;
        }
        self.rectangle.max_lon
    }

    fn min_y(&self) -> f64 {
        self.rectangle.min_lat
    }

    fn max_y(&self) -> f64 {
        self.rectangle.max_lat
    }

    fn x(&self) -> f64 {
        self.center_lon
    }

    fn y(&self) -> f64 {
        self.center_lat
    }
}
