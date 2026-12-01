//! The kinds of names Beider–Morse is tuned for.

/// The kind of names an encoder is tuned for, Commons Codec's `NameType`.
///
/// [`Generic`](NameType::Generic) suits ordinary words and most family names;
/// the other two are tuned for Ashkenazi and Sephardic Jewish family names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NameType {
    /// Ashkenazi family names.
    Ashkenazi,
    /// Generic names and words.
    Generic,
    /// Sephardic family names.
    Sephardic,
}

impl NameType {
    /// Every name type, in Commons Codec's declaration order.
    pub const ALL: [NameType; 3] = [NameType::Ashkenazi, NameType::Generic, NameType::Sephardic];

    /// The short name used in resource file names, Commons Codec's `getName`.
    pub const fn short_name(self) -> &'static str {
        match self {
            NameType::Ashkenazi => "ash",
            NameType::Generic => "gen",
            NameType::Sephardic => "sep",
        }
    }
}
