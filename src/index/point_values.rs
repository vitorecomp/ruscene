//! Numeric point values, Lucene's `PointValues`.
//!
//! Only the [`Relation`] a cell has with a query is modelled so far, because
//! that is what the geometry layer needs: the shapes in [`crate::geo`] describe
//! themselves against a query with it.

/// How a cell relates to a query, Lucene's `PointValues.Relation`.
///
/// The discriminants match Lucene's ordinals, which the encoded predicates in
/// [`crate::geo::geo_encoding_utils`] store as bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Relation {
    /// The cell is fully contained by the query.
    CellInsideQuery = 0,
    /// The cell and the query do not overlap.
    CellOutsideQuery = 1,
    /// The cell partially overlaps the query.
    CellCrossesQuery = 2,
}

impl Relation {
    /// The Lucene ordinal of the relation.
    pub const fn ordinal(self) -> u8 {
        self as u8
    }

    /// The relation with Lucene ordinal `ordinal`, or `None` when there is no
    /// such relation.
    pub const fn from_ordinal(ordinal: u8) -> Option<Relation> {
        match ordinal {
            0 => Some(Relation::CellInsideQuery),
            1 => Some(Relation::CellOutsideQuery),
            2 => Some(Relation::CellCrossesQuery),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinals_match_lucene() {
        assert_eq!(Relation::CellInsideQuery.ordinal(), 0);
        assert_eq!(Relation::CellOutsideQuery.ordinal(), 1);
        assert_eq!(Relation::CellCrossesQuery.ordinal(), 2);
        assert_eq!(Relation::from_ordinal(2), Some(Relation::CellCrossesQuery));
        assert_eq!(Relation::from_ordinal(3), None);
    }
}
