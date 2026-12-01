//! The kinds of rule tables Beider–Morse can apply.

/// The kind of rule table to apply, Commons Codec's `RuleType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RuleType {
    /// Approximate rules, which yield the most phonetic interpretations.
    Approx,
    /// Exact rules, which yield the fewest phonetic interpretations.
    Exact,
    /// The first-stage pronunciation rules. Internal to the engine, which
    /// always applies them and never lets a caller select them.
    Rules,
}

impl RuleType {
    /// Every rule type, in Commons Codec's declaration order.
    pub const ALL: [RuleType; 3] = [RuleType::Approx, RuleType::Exact, RuleType::Rules];

    /// The short name used in resource file names, Commons Codec's `getName`.
    pub const fn short_name(self) -> &'static str {
        match self {
            RuleType::Approx => "approx",
            RuleType::Exact => "exact",
            RuleType::Rules => "rules",
        }
    }
}
