//! A cartesian bounding box, Lucene's `XYRectangle`.

use crate::error::{Error, Result};

use super::component_2d::Component2D;
use super::geometry::{Geometry, XYGeometry};
use super::rectangle_2d::Rectangle2D;
use super::xy_encoding_utils::check_val;

/// A cartesian rectangle, Lucene's `XYRectangle`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XYRectangle {
    /// Minimum x.
    pub min_x: f32,
    /// Maximum x.
    pub max_x: f32,
    /// Minimum y.
    pub min_y: f32,
    /// Maximum y.
    pub max_y: f32,
}

impl XYRectangle {
    /// Builds a bounding box from finite coordinates, Lucene's
    /// `XYRectangle(float, float, float, float)`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when `min_x > max_x`, when
    /// `min_y > max_y`, or when a coordinate is not finite.
    pub fn new(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Result<XYRectangle> {
        if min_x > max_x {
            return Err(Error::illegal_argument(format!(
                "minX must be lower than maxX, got {min_x} > {max_x}"
            )));
        }
        if min_y > max_y {
            return Err(Error::illegal_argument(format!(
                "minY must be lower than maxY, got {min_y} > {max_y}"
            )));
        }
        Ok(XYRectangle {
            min_x: check_val(min_x)?,
            max_x: check_val(max_x)?,
            min_y: check_val(min_y)?,
            max_y: check_val(max_y)?,
        })
    }

    /// The bounding box for a circle, Lucene's `XYRectangle.fromPointDistance`.
    ///
    /// The box is rounded up by one representable value to absorb numerical
    /// error (LUCENE-9243).
    ///
    /// # Errors
    ///
    /// Returns [`Error::IllegalArgument`] when a coordinate is not finite or the
    /// radius is negative or not finite.
    pub fn from_point_distance(x: f32, y: f32, radius: f32) -> Result<XYRectangle> {
        check_val(x)?;
        check_val(y)?;
        if radius < 0.0 {
            return Err(Error::illegal_argument(format!(
                "radius must be bigger than 0, got {radius}"
            )));
        }
        if !radius.is_finite() {
            return Err(Error::illegal_argument(format!(
                "radius must be finite, got {radius}"
            )));
        }
        let distance_box = next_up(radius);
        let min_x = (-f32::MAX).max(x - distance_box);
        let max_x = f32::MAX.min(x + distance_box);
        let min_y = (-f32::MAX).max(y - distance_box);
        let max_y = f32::MAX.min(y + distance_box);
        XYRectangle::new(min_x, max_x, min_y, max_y)
    }
}

/// The next representable `f32` above `value`, Java's `Math.nextUp(float)`.
fn next_up(value: f32) -> f32 {
    if value.is_nan() || value == f32::INFINITY {
        return value;
    }
    if value == 0.0 {
        return f32::from_bits(1);
    }
    let bits = value.to_bits();
    if value > 0.0 {
        f32::from_bits(bits + 1)
    } else {
        // Negative floats store the magnitude, so stepping up means stepping the
        // bits down.
        f32::from_bits(bits - 1)
    }
}

impl Geometry for XYRectangle {
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>> {
        Ok(Box::new(Rectangle2D::from_xy_rectangle(*self)))
    }
}

impl XYGeometry for XYRectangle {}

impl std::fmt::Display for XYRectangle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "XYRectangle(x={} TO {} y={} TO {})",
            self.min_x, self.max_x, self.min_y, self.max_y
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bounds_are_checked() {
        assert!(XYRectangle::new(0.0, 1.0, 0.0, 1.0).is_ok());
        assert!(XYRectangle::new(2.0, 1.0, 0.0, 1.0).is_err());
        assert!(XYRectangle::new(0.0, 1.0, 2.0, 1.0).is_err());
        assert!(XYRectangle::new(f32::NAN, 1.0, 0.0, 1.0).is_err());
    }

    #[test]
    fn a_circle_becomes_a_box() {
        let box_ = XYRectangle::from_point_distance(0.0, 0.0, 1.0).unwrap();
        assert!(box_.min_x < -1.0 && box_.max_x > 1.0);
        assert!(XYRectangle::from_point_distance(0.0, 0.0, -1.0).is_err());
    }
}
