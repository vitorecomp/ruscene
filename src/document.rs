//! The in-memory document and field model.
//!
//! Mirrors Lucene's `org.apache.lucene.document` package.

// The `document` package in Lucene holds a `Document` class, so the obvious
// Rust layout nests `document::document`. Keep the Lucene-parallel name and
// silence clippy's module-inception lint.
pub mod binary_point;
pub mod doc_values_query;
#[allow(clippy::module_inception)]
pub mod document;
pub mod double_point;
pub mod double_range;
pub mod feature_field;
pub mod field;
pub mod field_type;
pub mod float_point;
pub mod float_range;
pub mod inet_address_point;
pub mod int_point;
pub mod int_range;
pub mod lat_lon_doc_values;
pub mod lat_lon_point;
pub mod lat_lon_shape;
pub mod long_point;
pub mod long_range;
pub mod range_doc_values;
pub mod range_field_query;
pub mod shape_doc_values;
pub mod shape_field;
pub mod spatial_query;
pub mod xy_doc_values;
pub mod xy_point;
pub mod xy_shape;

pub use doc_values_query::{
    NumericDocValuesRangeQuery, NumericDocValuesSetQuery, SortedSetDocValuesRangeQuery,
    SortedSetDocValuesSetQuery,
};
pub use document::Document;
pub use feature_field::{FeatureFunction, FeatureQuery};
pub use field::Field;
pub use field_type::FieldType;
pub use lat_lon_doc_values::{LatLonDocValuesBoxQuery, LatLonDocValuesQuery};
pub use range_doc_values::RangeDocValuesQuery;
pub use range_field_query::{QueryType, RangeFieldQuery, RangeKind};
pub use shape_doc_values::{ShapeDocValues, ShapeDocValuesQuery};
pub use shape_field::{DecodedTriangle, QueryRelation, TriangleType};
pub use spatial_query::{LatLonPointQuery, LatLonShapeQuery, XYPointInGeometryQuery, XYShapeQuery};
pub use xy_doc_values::XYDocValuesPointInGeometryQuery;
