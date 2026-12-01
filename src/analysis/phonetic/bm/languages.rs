//! Language codes and sets of languages, Commons Codec's `Languages`.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::name_type::NameType;
use super::resources::resource;

/// The name used for "no particular language", Commons Codec's `Languages.ANY`.
pub const ANY: &str = "any";

/// A set of language codes, Commons Codec's `Languages.LanguageSet`.
///
/// The empty set and the set of all languages are distinct from an enumerated
/// set, and merging or restricting them has its own rules, so all three are
/// represented explicitly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanguageSet {
    /// No languages at all.
    None,
    /// Any and all languages.
    Any,
    /// Some languages, explicitly enumerated.
    Some(BTreeSet<String>),
}

impl LanguageSet {
    /// Builds a set from `langs`, yielding the empty set when it is empty,
    /// Commons Codec's `LanguageSet.from`.
    pub fn from_languages(langs: impl IntoIterator<Item = String>) -> LanguageSet {
        let set: BTreeSet<String> = langs.into_iter().collect();
        if set.is_empty() {
            LanguageSet::None
        } else {
            LanguageSet::Some(set)
        }
    }

    /// The set holding just `language`.
    pub fn of(language: &str) -> LanguageSet {
        LanguageSet::from_languages([language.to_string()])
    }

    /// Whether `language` is in the set.
    pub fn contains(&self, language: &str) -> bool {
        match self {
            LanguageSet::None => false,
            LanguageSet::Any => true,
            LanguageSet::Some(set) => set.contains(language),
        }
    }

    /// One language from the set, or `None` when the set is empty or holds every
    /// language, Commons Codec's `getAny`.
    pub fn get_any(&self) -> Option<&str> {
        match self {
            LanguageSet::Some(set) => set.iter().next().map(String::as_str),
            LanguageSet::None | LanguageSet::Any => None,
        }
    }

    /// Whether the set holds no languages.
    pub fn is_empty(&self) -> bool {
        match self {
            LanguageSet::None => true,
            LanguageSet::Any | LanguageSet::Some(_) => false,
        }
    }

    /// Whether the set holds exactly one language.
    pub fn is_singleton(&self) -> bool {
        matches!(self, LanguageSet::Some(set) if set.len() == 1)
    }

    /// The union of two sets, Commons Codec's `LanguageSet.merge`.
    ///
    /// Merging with [`Any`](LanguageSet::Any) yields the other set, as Commons
    /// Codec does, rather than the universe.
    pub fn merge(&self, other: &LanguageSet) -> LanguageSet {
        match (self, other) {
            (LanguageSet::None, other) => other.clone(),
            (LanguageSet::Any, other) => other.clone(),
            (other, LanguageSet::None) => other.clone(),
            (other, LanguageSet::Any) => other.clone(),
            (LanguageSet::Some(left), LanguageSet::Some(right)) => {
                LanguageSet::from_languages(left.union(right).cloned())
            }
        }
    }

    /// The intersection of two sets, Commons Codec's
    /// `LanguageSet.restrictTo`.
    pub fn restrict_to(&self, other: &LanguageSet) -> LanguageSet {
        match (self, other) {
            (LanguageSet::None, _) => LanguageSet::None,
            (_, LanguageSet::None) => LanguageSet::None,
            (LanguageSet::Any, other) => other.clone(),
            (other, LanguageSet::Any) => other.clone(),
            (LanguageSet::Some(left), LanguageSet::Some(right)) => {
                LanguageSet::from_languages(left.intersection(right).cloned())
            }
        }
    }
}

/// The languages Beider–Morse knows for one name type, Commons Codec's
/// `Languages`.
#[derive(Debug)]
pub struct Languages {
    languages: BTreeSet<String>,
}

impl Languages {
    /// The languages of `name_type`, loaded once from its resource.
    pub fn get_instance(name_type: NameType) -> &'static Languages {
        static ASH: OnceLock<Languages> = OnceLock::new();
        static GEN: OnceLock<Languages> = OnceLock::new();
        static SEP: OnceLock<Languages> = OnceLock::new();
        let (cell, type_) = match name_type {
            NameType::Ashkenazi => (&ASH, NameType::Ashkenazi),
            NameType::Generic => (&GEN, NameType::Generic),
            NameType::Sephardic => (&SEP, NameType::Sephardic),
        };
        cell.get_or_init(|| Languages::from_resource(type_))
    }

    /// Loads the language list for `name_type` from its resource.
    fn from_resource(name_type: NameType) -> Languages {
        let name = format!("{}_languages.txt", name_type.short_name());
        let text =
            resource(&name).unwrap_or_else(|| panic!("missing Beider-Morse resource {name}"));
        Languages::parse(text)
    }

    /// Parses a language list, Commons Codec's `Languages.getInstance(String)`.
    fn parse(text: &str) -> Languages {
        let mut languages = BTreeSet::new();
        let mut in_extended_comment = false;
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if in_extended_comment {
                if line.ends_with("*/") {
                    in_extended_comment = false;
                }
            } else if line.starts_with("/*") {
                in_extended_comment = true;
            } else if !line.is_empty() {
                languages.insert(line.to_string());
            }
        }
        Languages { languages }
    }

    /// Every supported language, Commons Codec's `getLanguages`.
    pub fn languages(&self) -> &BTreeSet<String> {
        &self.languages
    }
}
