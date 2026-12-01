//! The geometry base types, Lucene's `Geometry`, `LatLonGeometry` and
//! `XYGeometry`.
//!
//! Every shape knows how to describe itself to the points layer as a
//! [`Component2D`]. The `create` helpers combine several shapes into a single
//! component, which is how a polygon's holes are presented.

use crate::error::{Error, Result};

use super::component_2d::Component2D;
use super::component_tree;

/// A geometry that can describe itself to the points layer, Lucene's `Geometry`.
pub trait Geometry {
    /// The component for this geometry, Lucene's `Geometry.toComponent2D`.
    fn to_component_2d(&self) -> Result<Box<dyn Component2D>>;
}

/// A geometry in latitude/longitude degrees, Lucene's `LatLonGeometry`.
pub trait LatLonGeometry: Geometry {}

/// A geometry in cartesian coordinates, Lucene's `XYGeometry`.
pub trait XYGeometry: Geometry {}

/// Combines lat/lon geometries into a single component, Lucene's
/// `LatLonGeometry.create`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when no geometry is given.
pub fn lat_lon_geometry(geometries: &[&dyn LatLonGeometry]) -> Result<Box<dyn Component2D>> {
    if geometries.is_empty() {
        return Err(Error::illegal_argument("geometries must not be empty"));
    }
    if geometries.len() == 1 {
        return geometries[0].to_component_2d();
    }
    let mut components = Vec::with_capacity(geometries.len());
    for geometry in geometries {
        components.push(geometry.to_component_2d()?);
    }
    Ok(component_tree::create(components))
}

/// Combines cartesian geometries into a single component, Lucene's
/// `XYGeometry.create`.
///
/// # Errors
///
/// Returns [`Error::IllegalArgument`] when no geometry is given.
pub fn xy_geometry(geometries: &[&dyn XYGeometry]) -> Result<Box<dyn Component2D>> {
    if geometries.is_empty() {
        return Err(Error::illegal_argument("geometries must not be empty"));
    }
    if geometries.len() == 1 {
        return geometries[0].to_component_2d();
    }
    let mut components = Vec::with_capacity(geometries.len());
    for geometry in geometries {
        components.push(geometry.to_component_2d()?);
    }
    Ok(component_tree::create(components))
}
