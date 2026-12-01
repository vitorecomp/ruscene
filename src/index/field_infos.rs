//! The set of field descriptors for a segment, Lucene's `FieldInfos`.
//!
//! [`FieldNumbers`] owns the global mapping from field name to field number;
//! [`FieldInfos`] is the immutable, per-segment collection of
//! [`FieldInfo`] lookups. The on-disk layout is Lucene's
//! `Lucene94FieldInfosFormat` (`.fnm`): a count of fields followed by each
//! entry, framed by [`crate::codecs::codec_util`].

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

use super::FieldInfo;

/// Codec name written into every field-infos file header.
///
/// Lucene's `Lucene94FieldInfosFormat.CODEC_NAME`.
pub const FIELD_INFOS_CODEC: &str = "Lucene94FieldInfos";

/// On-disk version of the field-infos layout.
///
/// Lucene's `Lucene94FieldInfosFormat.FORMAT_CURRENT`, which adds the
/// `docValuesSkipIndex` byte over the original Lucene 9.0 layout.
pub const FIELD_INFOS_VERSION: i32 = 2;

/// Assigns field names to the small, stable field numbers used across a whole
/// index.
///
/// Numbers are handed out sequentially starting at `0` and reused for the same
/// name, so every segment refers to a field by the same number.
#[derive(Clone, Debug, Default)]
pub struct FieldNumbers {
    by_name: BTreeMap<String, i32>,
    by_number: Vec<String>,
}

impl FieldNumbers {
    /// Creates an empty mapping.
    pub fn new() -> Self {
        FieldNumbers::default()
    }

    /// Returns the number for `name`, assigning the next one if needed.
    pub fn add_or_get(&mut self, name: &str) -> i32 {
        if let Some(&number) = self.by_name.get(name) {
            return number;
        }
        let number = self.by_number.len() as i32;
        self.by_number.push(name.to_string());
        self.by_name.insert(name.to_string(), number);
        number
    }

    /// Returns the number already assigned to `name`, if any.
    pub fn number(&self, name: &str) -> Option<i32> {
        self.by_name.get(name).copied()
    }

    /// Returns the name registered for `number`, if any.
    pub fn name(&self, number: i32) -> Option<&str> {
        usize::try_from(number)
            .ok()
            .and_then(|number| self.by_number.get(number))
            .map(String::as_str)
    }

    /// The number of distinct field names registered.
    pub fn size(&self) -> usize {
        self.by_number.len()
    }
}

/// An immutable, name- and number-indexed collection of [`FieldInfo`]s.
#[derive(Clone, Debug, Default)]
pub struct FieldInfos {
    /// Sorted by field number; position `i` holds the `i`th info.
    infos: Vec<FieldInfo>,
    by_name: BTreeMap<String, usize>,
    /// Maps a field number to its position in `infos`.
    by_number: Vec<Option<usize>>,
}

impl FieldInfos {
    /// Builds field infos from `infos`, validating names and numbers.
    ///
    /// The infos may be given in any order; they are sorted by field number.
    pub fn new(mut infos: Vec<FieldInfo>) -> Result<Self> {
        infos.sort_by_key(FieldInfo::number);
        let mut by_name = BTreeMap::new();
        let mut max_number = -1i32;
        for (position, info) in infos.iter().enumerate() {
            if info.number() < 0 {
                return Err(Error::illegal_argument(format!(
                    "field \"{}\" has a negative number {}",
                    info.name(),
                    info.number()
                )));
            }
            if by_name.insert(info.name().to_string(), position).is_some() {
                return Err(Error::illegal_argument(format!(
                    "duplicate field name \"{}\"",
                    info.name()
                )));
            }
            max_number = max_number.max(info.number());
        }

        let mut by_number = vec![None; (max_number + 1) as usize];
        for (position, info) in infos.iter().enumerate() {
            let slot = &mut by_number[info.number() as usize];
            if slot.is_some() {
                return Err(Error::illegal_argument(format!(
                    "duplicate field number {}",
                    info.number()
                )));
            }
            *slot = Some(position);
        }

        Ok(FieldInfos {
            infos,
            by_name,
            by_number,
        })
    }

    /// Creates an empty collection.
    pub fn empty() -> Self {
        FieldInfos::default()
    }

    /// The number of fields.
    pub fn size(&self) -> usize {
        self.infos.len()
    }

    /// Whether there are no fields.
    pub fn is_empty(&self) -> bool {
        self.infos.is_empty()
    }

    /// All field infos, sorted by field number.
    pub fn as_slice(&self) -> &[FieldInfo] {
        &self.infos
    }

    /// Looks up a field by name.
    pub fn field_info(&self, name: &str) -> Option<&FieldInfo> {
        self.by_name
            .get(name)
            .map(|&position| &self.infos[position])
    }

    /// Looks up a field by number.
    pub fn field_info_by_number(&self, number: i32) -> Option<&FieldInfo> {
        usize::try_from(number)
            .ok()
            .and_then(|number| self.by_number.get(number))
            .and_then(Option::as_ref)
            .map(|&position| &self.infos[position])
    }

    /// Writes every field info, framing excluded.
    pub fn write(&self, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vint(self.infos.len() as i32)?;
        for info in &self.infos {
            info.write(out)?;
        }
        Ok(())
    }

    /// Reads field infos written by [`FieldInfos::write`].
    pub fn read(input: &mut dyn DataInput) -> Result<FieldInfos> {
        let count = input.read_vint()?;
        if count < 0 {
            return Err(Error::corrupt(format!("negative field count: {count}")));
        }
        let mut infos = Vec::with_capacity(count as usize);
        for _ in 0..count {
            infos.push(FieldInfo::read(input)?);
        }
        FieldInfos::new(infos)
    }
}

/// A builder that assigns field numbers as infos are added.
///
/// Mirrors `FieldInfos.Builder`: it keeps the global [`FieldNumbers`] mapping in
/// sync and produces a [`FieldInfos`] once every field has been contributed.
#[derive(Debug, Default)]
pub struct FieldInfosBuilder {
    numbers: FieldNumbers,
    infos: Vec<FieldInfo>,
}

impl FieldInfosBuilder {
    /// Creates an empty builder.
    pub fn new() -> Self {
        FieldInfosBuilder::default()
    }

    /// Creates a builder sharing `numbers` with the rest of the index.
    pub fn with_numbers(numbers: FieldNumbers) -> Self {
        FieldInfosBuilder {
            numbers,
            infos: Vec::new(),
        }
    }

    /// The global field-number mapping, for handing to the next segment.
    pub fn field_numbers(&self) -> &FieldNumbers {
        &self.numbers
    }

    /// Registers a schema under `name`, returning the info so callers can refine
    /// it before [`FieldInfosBuilder::build`].
    ///
    /// If `name` was seen before, its existing number is reused.
    pub fn add_or_get(
        &mut self,
        name: &str,
        index_options: super::IndexOptions,
    ) -> Result<&mut FieldInfo> {
        if let Some(number) = self.numbers.number(name) {
            let position = self
                .infos
                .iter()
                .position(|info| info.number() == number)
                .expect("field number registered without info");
            return Ok(&mut self.infos[position]);
        }
        let number = self.numbers.add_or_get(name);
        self.infos.push(FieldInfo::new(name, number, index_options));
        Ok(self.infos.last_mut().expect("just pushed"))
    }

    /// Adds an already-constructed info.
    pub fn add(&mut self, info: FieldInfo) -> Result<()> {
        info.check_consistency()?;
        self.numbers.add_or_get(info.name());
        self.infos.push(info);
        Ok(())
    }

    /// Finalizes the collection.
    pub fn build(self) -> Result<FieldInfos> {
        FieldInfos::new(self.infos)
    }
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::super::{DocValuesType, IndexOptions};
    use super::*;

    #[test]
    fn field_numbers_are_stable_and_reused() {
        let mut numbers = FieldNumbers::new();
        assert_eq!(numbers.add_or_get("a"), 0);
        assert_eq!(numbers.add_or_get("b"), 1);
        assert_eq!(numbers.add_or_get("a"), 0);
        assert_eq!(numbers.number("b"), Some(1));
        assert_eq!(numbers.name(1), Some("b"));
        assert_eq!(numbers.name(-1), None);
        assert_eq!(numbers.size(), 2);
    }

    #[test]
    fn builder_shares_numbers_across_calls() {
        let mut builder = FieldInfosBuilder::new();
        builder
            .add_or_get("title", IndexOptions::Docs)
            .unwrap()
            .set_doc_values_type(DocValuesType::Sorted)
            .unwrap();
        builder
            .add_or_get("title", IndexOptions::Docs)
            .unwrap()
            .set_store_term_vectors()
            .unwrap();

        let infos = builder.build().unwrap();
        assert_eq!(infos.size(), 1);
        let title = infos.field_info("title").unwrap();
        assert_eq!(title.number(), 0);
        assert_eq!(title.doc_values_type(), DocValuesType::Sorted);
        assert!(title.has_term_vectors());
    }

    #[test]
    fn lookups_work_by_name_and_number() {
        let infos = FieldInfos::new(vec![
            FieldInfo::new("b", 1, IndexOptions::Docs),
            FieldInfo::new("a", 0, IndexOptions::Docs),
        ])
        .unwrap();

        assert_eq!(infos.as_slice()[0].name(), "a");
        assert_eq!(infos.field_info("b").unwrap().number(), 1);
        assert_eq!(infos.field_info_by_number(0).unwrap().name(), "a");
        assert!(infos.field_info("missing").is_none());
        assert!(infos.field_info_by_number(9).is_none());
    }

    #[test]
    fn duplicate_names_and_numbers_are_rejected() {
        assert!(
            FieldInfos::new(vec![
                FieldInfo::new("a", 0, IndexOptions::Docs),
                FieldInfo::new("a", 1, IndexOptions::Docs),
            ])
            .is_err()
        );
        assert!(
            FieldInfos::new(vec![
                FieldInfo::new("a", 0, IndexOptions::Docs),
                FieldInfo::new("b", 0, IndexOptions::Docs),
            ])
            .is_err()
        );
    }

    #[test]
    fn roundtrip_preserves_infos() {
        let mut first = FieldInfo::new("title", 0, IndexOptions::DocsAndFreqsAndPositions);
        first.set_doc_values_type(DocValuesType::Sorted).unwrap();
        first.put_attribute("k", "v");
        let second = FieldInfo::new("count", 1, IndexOptions::Docs);

        let infos = FieldInfos::new(vec![first, second]).unwrap();

        let mut out = ByteArrayDataOutput::new();
        infos.write(&mut out).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        let read = FieldInfos::read(&mut input).unwrap();
        assert_eq!(read.size(), 2);
        assert_eq!(read.as_slice(), infos.as_slice());
    }
}
