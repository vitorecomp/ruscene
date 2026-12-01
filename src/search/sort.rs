//! Sorting search results, Lucene's `Sort` and `SortField`.
//!
//! A [`Sort`] is an ordered list of [`SortField`]s. Documents are compared
//! field by field; when every field ties, the lower document id comes first, as
//! in Lucene. A missing numeric sort value defaults to `0` — Lucene's numeric
//! comparator default — so such documents interleave with real zeros; missing
//! sorted and sorted-set values still sort before any present value. A numeric
//! field reads its value from the numeric doc values when present, and otherwise
//! from the minimum point of a single-dimension points field. Fields may be
//! numeric, sorted, sorted-set, or sorted-numeric doc values; a sorted-set or
//! sorted-numeric field compares each document's greatest (or least) value.

use std::cmp::Ordering;

use crate::index::IndexReader;

use super::{IndexSearcher, ScoreDoc};

/// Precomputed numeric sort column: field name plus its per-document sort values.
pub type NumericSortColumn = (String, Vec<Option<i64>>);

/// One key in a [`Sort`].
///
/// [`PartialEq`] and [`Eq`] are implemented by hand rather than derived so the
/// [`Distance`](SortField::Distance) variant's `f64` centre can be compared
/// bitwise, keeping the type totally ordered.
#[derive(Clone, Debug)]
pub enum SortField {
    /// Sort by relevance score, highest first.
    Score,
    /// Sort by document id, ascending.
    Doc,
    /// Sort by a numeric doc values field.
    Numeric {
        /// The field name.
        field: String,
        /// Whether the order is descending.
        reverse: bool,
    },
    /// Sort by a sorted doc values field.
    Sorted {
        /// The field name.
        field: String,
        /// Whether the order is descending.
        reverse: bool,
    },
    /// Sort by a sorted-set doc values field.
    SortedSet {
        /// The field name.
        field: String,
        /// Whether to compare each document's greatest value (`true`) or its
        /// least value (`false`).
        max: bool,
        /// Whether the order is descending.
        reverse: bool,
    },
    /// Sort by a sorted-numeric doc values field.
    ///
    /// Lucene's `SortedNumericSortField`: a document with several numeric
    /// values sorts by its greatest (`max`) or least value.
    SortedNumeric {
        /// The field name.
        field: String,
        /// Whether to compare each document's greatest value (`true`) or its
        /// least value (`false`).
        max: bool,
        /// Whether the order is descending.
        reverse: bool,
    },
    /// Sort by distance from a fixed point, Lucene's `LatLonPointSortField`
    /// and `XYPointSortField`.
    ///
    /// The field must hold location doc values (see
    /// [`lat_lon_doc_values_field`](crate::document::lat_lon_doc_values::lat_lon_doc_values_field)
    /// or [`xy_doc_values_field`](crate::document::xy_doc_values::xy_doc_values_field)).
    /// A document with several locations sorts by its closest one, and one
    /// without any sorts last.
    Distance {
        /// The field name.
        field: String,
        /// The point distances are measured from.
        origin: DistanceOrigin,
        /// Whether the far documents come first.
        reverse: bool,
    },
}

/// The origin a [`SortField::Distance`] measures from.
///
/// Lucene splits this over two classes, `LatLonPointSortField` and
/// `XYPointSortField`, because their distance calculations differ: spherical on
/// the Earth's surface for one, euclidean in the field's own units for the
/// other.
#[derive(Clone, Copy, Debug)]
pub enum DistanceOrigin {
    /// A latitude/longitude point, measured by spherical distance in meters.
    LatLon {
        /// The latitude of the centre.
        latitude: f64,
        /// The longitude of the centre.
        longitude: f64,
    },
    /// A cartesian point, measured by euclidean distance in the field's units.
    Xy {
        /// The x of the centre.
        x: f32,
        /// The y of the centre.
        y: f32,
    },
}

impl PartialEq for DistanceOrigin {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                DistanceOrigin::LatLon {
                    latitude: a,
                    longitude: b,
                },
                DistanceOrigin::LatLon {
                    latitude: c,
                    longitude: d,
                },
            ) => a.to_bits() == c.to_bits() && b.to_bits() == d.to_bits(),
            (DistanceOrigin::Xy { x: a, y: b }, DistanceOrigin::Xy { x: c, y: d }) => {
                a.to_bits() == c.to_bits() && b.to_bits() == d.to_bits()
            }
            _ => false,
        }
    }
}

impl Eq for DistanceOrigin {}

impl PartialEq for SortField {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (SortField::Score, SortField::Score) | (SortField::Doc, SortField::Doc) => true,
            (
                SortField::Numeric {
                    field: a,
                    reverse: ar,
                },
                SortField::Numeric {
                    field: b,
                    reverse: br,
                },
            )
            | (
                SortField::Sorted {
                    field: a,
                    reverse: ar,
                },
                SortField::Sorted {
                    field: b,
                    reverse: br,
                },
            ) => a == b && ar == br,
            (
                SortField::SortedSet {
                    field: a,
                    max: am,
                    reverse: ar,
                },
                SortField::SortedSet {
                    field: b,
                    max: bm,
                    reverse: br,
                },
            )
            | (
                SortField::SortedNumeric {
                    field: a,
                    max: am,
                    reverse: ar,
                },
                SortField::SortedNumeric {
                    field: b,
                    max: bm,
                    reverse: br,
                },
            ) => a == b && am == bm && ar == br,
            (
                SortField::Distance {
                    field: a,
                    origin: ao,
                    reverse: ar,
                },
                SortField::Distance {
                    field: b,
                    origin: bo,
                    reverse: br,
                },
            ) => a == b && ao == bo && ar == br,
            _ => false,
        }
    }
}

impl Eq for SortField {}

impl SortField {
    /// Sorts by relevance score.
    pub fn score() -> Self {
        SortField::Score
    }

    /// Sorts by document id.
    pub fn doc() -> Self {
        SortField::Doc
    }

    /// Sorts ascending by a numeric doc values field.
    pub fn numeric(field: impl Into<String>) -> Self {
        SortField::Numeric {
            field: field.into(),
            reverse: false,
        }
    }

    /// Sorts ascending by a sorted doc values field.
    pub fn sorted(field: impl Into<String>) -> Self {
        SortField::Sorted {
            field: field.into(),
            reverse: false,
        }
    }

    /// Sorts ascending by each document's greatest sorted-set value.
    pub fn sorted_set(field: impl Into<String>) -> Self {
        SortField::SortedSet {
            field: field.into(),
            max: true,
            reverse: false,
        }
    }

    /// Sorts ascending by each document's greatest sorted-numeric value.
    pub fn sorted_numeric(field: impl Into<String>) -> Self {
        SortField::SortedNumeric {
            field: field.into(),
            max: true,
            reverse: false,
        }
    }

    /// Sorts ascending by distance from a latitude/longitude point, Lucene's
    /// `LatLonDocValuesField.newDistanceSort`.
    pub fn distance(field: impl Into<String>, latitude: f64, longitude: f64) -> Self {
        SortField::Distance {
            field: field.into(),
            origin: DistanceOrigin::LatLon {
                latitude,
                longitude,
            },
            reverse: false,
        }
    }

    /// Sorts ascending by distance from a cartesian point, Lucene's
    /// `XYDocValuesField.newDistanceSort`.
    pub fn xy_distance(field: impl Into<String>, x: f32, y: f32) -> Self {
        SortField::Distance {
            field: field.into(),
            origin: DistanceOrigin::Xy { x, y },
            reverse: false,
        }
    }

    /// Reverses this field's order.
    pub fn reversed(mut self) -> Self {
        match &mut self {
            SortField::Numeric { reverse, .. }
            | SortField::Sorted { reverse, .. }
            | SortField::SortedSet { reverse, .. }
            | SortField::SortedNumeric { reverse, .. }
            | SortField::Distance { reverse, .. } => {
                *reverse = !*reverse;
            }
            SortField::Score | SortField::Doc => {}
        }
        self
    }

    /// Compares two scored documents, ignoring the overall tie-break.
    ///
    /// Numeric values come from the precomputed `keys` column when supplied and
    /// from the reader otherwise; every other field ignores `keys`.
    fn compare(
        &self,
        searcher: &IndexSearcher,
        keys: Option<&[NumericSortColumn]>,
        a: &ScoreDoc,
        b: &ScoreDoc,
    ) -> Ordering {
        match self {
            SortField::Score => b.score.total_cmp(&a.score),
            SortField::Doc => a.doc.cmp(&b.doc),
            SortField::Numeric { field, reverse } => {
                let value_of = |doc: i32| -> Option<i64> {
                    if let Some(keys) = keys {
                        keys.iter()
                            .find(|(name, _)| name.as_str() == field.as_str())
                            .and_then(|(_, values)| values.get(doc as usize).copied().flatten())
                    } else {
                        searcher.reader().numeric_sort_value(doc, field)
                    }
                };
                // Lucene's numeric comparator defaults a missing value to 0.
                let ordering = value_of(a.doc)
                    .unwrap_or(0)
                    .cmp(&value_of(b.doc).unwrap_or(0));
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
            SortField::Sorted { field, reverse } => {
                let a_value = searcher.reader().sorted_doc_value(a.doc, field);
                let b_value = searcher.reader().sorted_doc_value(b.doc, field);
                let ordering = compare_options(a_value, b_value);
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
            SortField::SortedSet {
                field,
                max,
                reverse,
            } => {
                let reader = searcher.reader();
                let value_of = |doc: i32| -> Option<&str> {
                    let values = reader.sorted_set_doc_values(doc, field);
                    if *max {
                        values.into_iter().max()
                    } else {
                        values.into_iter().min()
                    }
                };
                let ordering = compare_options(value_of(a.doc), value_of(b.doc));
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
            SortField::SortedNumeric {
                field,
                max,
                reverse,
            } => {
                let reader = searcher.reader();
                let value_of = |doc: i32| -> Option<i64> {
                    let values = reader.sorted_numeric_doc_values(doc, field);
                    if *max {
                        values.into_iter().max()
                    } else {
                        values.into_iter().min()
                    }
                };
                // Lucene's numeric comparator defaults a missing value to 0.
                let ordering = value_of(a.doc)
                    .unwrap_or(0)
                    .cmp(&value_of(b.doc).unwrap_or(0));
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
            SortField::Distance {
                field,
                origin,
                reverse,
            } => {
                let reader = searcher.reader();
                // A document without a location is treated as infinitely far,
                // Lucene's missing value, so it sorts last.
                let value_of = |doc: i32| -> f64 {
                    let distance = match origin {
                        DistanceOrigin::LatLon {
                            latitude,
                            longitude,
                        } => crate::document::lat_lon_doc_values::closest_distance(
                            reader, doc, field, *latitude, *longitude,
                        ),
                        DistanceOrigin::Xy { x, y } => {
                            crate::document::xy_doc_values::closest_distance(
                                reader, doc, field, *x, *y,
                            )
                        }
                    };
                    distance.unwrap_or(f64::INFINITY)
                };
                let ordering = value_of(a.doc).total_cmp(&value_of(b.doc));
                if *reverse {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
        }
    }
}

/// An ordered list of sort keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sort {
    fields: Vec<SortField>,
}

impl Default for Sort {
    fn default() -> Self {
        Sort::score()
    }
}

impl Sort {
    /// Sorts by relevance score.
    pub fn score() -> Self {
        Sort {
            fields: vec![SortField::Score],
        }
    }

    /// Sorts by a numeric doc values field.
    pub fn by_numeric(field: impl Into<String>) -> Self {
        Sort {
            fields: vec![SortField::numeric(field)],
        }
    }

    /// Sorts by a sorted doc values field.
    pub fn by_sorted(field: impl Into<String>) -> Self {
        Sort {
            fields: vec![SortField::sorted(field)],
        }
    }

    /// Sorts by a sorted-set doc values field.
    pub fn by_sorted_set(field: impl Into<String>) -> Self {
        Sort {
            fields: vec![SortField::sorted_set(field)],
        }
    }

    /// Sorts by a sorted-numeric doc values field.
    pub fn by_sorted_numeric(field: impl Into<String>) -> Self {
        Sort {
            fields: vec![SortField::sorted_numeric(field)],
        }
    }

    /// Sorts by distance from a latitude/longitude point, Lucene's
    /// `LatLonDocValuesField.newDistanceSort`.
    pub fn by_distance(field: impl Into<String>, latitude: f64, longitude: f64) -> Self {
        Sort {
            fields: vec![SortField::distance(field, latitude, longitude)],
        }
    }

    /// Sorts by distance from a cartesian point, Lucene's
    /// `XYDocValuesField.newDistanceSort`.
    pub fn by_xy_distance(field: impl Into<String>, x: f32, y: f32) -> Self {
        Sort {
            fields: vec![SortField::xy_distance(field, x, y)],
        }
    }

    /// Builds a sort from an explicit field list.
    pub fn with_fields(fields: Vec<SortField>) -> Self {
        Sort { fields }
    }

    /// Appends a field, returning the sort for chaining.
    pub fn then(mut self, field: SortField) -> Self {
        self.fields.push(field);
        self
    }

    /// Reverses every field.
    pub fn reversed(self) -> Self {
        Sort {
            fields: self.fields.into_iter().map(SortField::reversed).collect(),
        }
    }

    /// The fields making up this sort.
    pub fn fields(&self) -> &[SortField] {
        &self.fields
    }

    /// Compares two scored documents, with document id as the final tie-break.
    pub fn compare(&self, searcher: &IndexSearcher, a: &ScoreDoc, b: &ScoreDoc) -> Ordering {
        self.compare_inner(searcher, None, a, b)
    }

    /// Precomputes the numeric sort columns for `reader`, in field order.
    ///
    /// Each entry pairs a [`SortField::Numeric`] field's name with its dense
    /// [`numeric_sort_values`](IndexReader::numeric_sort_values) column. Drivers
    /// pass the result to
    /// [`compare_precomputed`](Sort::compare_precomputed) so a comparison avoids
    /// a per-document reader lookup.
    pub fn precompute_numeric(&self, reader: &IndexReader) -> Vec<NumericSortColumn> {
        self.fields
            .iter()
            .filter_map(|field| match field {
                SortField::Numeric { field, .. } => {
                    Some((field.clone(), reader.numeric_sort_values(field)))
                }
                _ => None,
            })
            .collect()
    }

    /// Compares two scored documents, resolving numeric values from precomputed
    /// `keys` instead of the reader.
    ///
    /// Behaves exactly like [`compare`](Sort::compare), including the final
    /// document id tie-break.
    pub fn compare_precomputed(
        &self,
        searcher: &IndexSearcher,
        keys: &[NumericSortColumn],
        a: &ScoreDoc,
        b: &ScoreDoc,
    ) -> Ordering {
        self.compare_inner(searcher, Some(keys), a, b)
    }

    /// Shared comparison used by [`compare`](Sort::compare) and
    /// [`compare_precomputed`](Sort::compare_precomputed).
    ///
    /// When `keys` is present, numeric fields resolve their value from it; when
    /// absent, they fall back to the reader.
    fn compare_inner(
        &self,
        searcher: &IndexSearcher,
        keys: Option<&[NumericSortColumn]>,
        a: &ScoreDoc,
        b: &ScoreDoc,
    ) -> Ordering {
        for field in &self.fields {
            let ordering = field.compare(searcher, keys, a, b);
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        a.doc.cmp(&b.doc)
    }
}

/// Compares two optional values, ordering `None` before any `Some`.
fn compare_options<T: Ord>(a: Option<T>, b: Option<T>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.cmp(&b),
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_values_sort_first() {
        assert_eq!(compare_options(None::<i64>, Some(1)), Ordering::Less);
        assert_eq!(compare_options(Some(1), None::<i64>), Ordering::Greater);
        assert_eq!(compare_options(Some(1), Some(2)), Ordering::Less);
        assert_eq!(compare_options(None::<i64>, None), Ordering::Equal);
    }

    #[test]
    fn reversed_flips_direction() {
        let field = SortField::numeric("price").reversed();
        match field {
            SortField::Numeric { reverse, .. } => assert!(reverse),
            _ => panic!("expected numeric field"),
        }
    }
}
