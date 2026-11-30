//! A native FST-backed terms dictionary, the ruscene analogue of Lucene's
//! block-tree terms format (`.tim`/`.tmd`/`.tip`).
//!
//! It is **not** byte-compatible with Lucene. The design mirrors Lucene's three
//! roles:
//!
//! * `.tim` — the term blocks. Terms are sorted by raw UTF-8 byte order and cut
//!   into blocks; within a block the terms are front-coded against the block's
//!   longest common prefix, and each term carries its postings [`TermInfo`].
//! * `.tmd` — per-field metadata: term count, the smallest/largest term, and the
//!   first block's offset.
//! * `.tip` — a per-field [`Fst`] mapping each block's **last term** (a unique,
//!   strictly increasing key) to that block's offset.
//!
//! Keying the FST on each block's last term — rather than on a shared block
//! prefix as Lucene does — keeps the keys unique without floor blocks: the block
//! that can contain a probe `t` is exactly the first block whose last term is
//! `>= t`, which is a single [`FstEnum::seek_ceil`] call.
//!
//! [`FstEnum::seek_ceil`]: crate::util::fst::FstEnum::seek_ceil

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::store::{ByteArrayDataInput, ByteArrayDataOutput, DataInput, DataOutput, IndexInput};
use crate::util::BytesRef;
use crate::util::IntsRef;
use crate::util::fst::{ByteSequenceOutputs, Fst, FstCompiler, FstEnum};

use super::postings::TermInfo;

/// Codec name written into each terms file header.
pub const TERMS_CODEC: &str = "RusceneTerms";

/// On-disk version of the terms dictionary layout.
pub const TERMS_VERSION: i32 = 1;

/// The most terms one block holds, bounding the scan a seek may perform.
const BLOCK_MAX_TERMS: usize = 24;

/// The terms of one field, ready to be written.
#[derive(Clone, Debug)]
pub struct FieldTerms {
    /// The field's number.
    pub field_number: i32,
    /// Terms mapped to their postings info, in ascending byte order.
    pub terms: BTreeMap<String, TermInfo>,
}

/// The three payloads the writer produces (framing excluded).
#[derive(Clone, Debug)]
pub struct TermsFiles {
    /// The `.tim` block payload.
    pub tim: Vec<u8>,
    /// The `.tmd` metadata payload.
    pub tmd: Vec<u8>,
    /// The `.tip` FST payload.
    pub tip: Vec<u8>,
}

/// What [`TermsWriter`] records per field while building.
struct FieldMeta {
    field_number: i32,
    num_terms: u64,
    min_term: Vec<u8>,
    max_term: Vec<u8>,
    first_block_fp: u64,
}

/// Builds a native terms dictionary from sorted per-field terms.
#[derive(Default)]
pub struct TermsWriter {
    fields: Vec<FieldTerms>,
}

impl TermsWriter {
    /// Creates an empty writer.
    pub fn new() -> Self {
        TermsWriter::default()
    }

    /// Adds a field's terms. Fields are written in ascending field-number order.
    pub fn add_field(&mut self, field: FieldTerms) {
        self.fields.push(field);
    }

    /// Builds the `.tim`, `.tmd`, and `.tip` payloads.
    pub fn write(&self) -> Result<TermsFiles> {
        let mut fields: Vec<&FieldTerms> = self.fields.iter().collect();
        fields.sort_by_key(|field| field.field_number);

        let mut tim = ByteArrayDataOutput::new();
        let mut tip = ByteArrayDataOutput::new();
        let mut metas: Vec<FieldMeta> = Vec::with_capacity(fields.len());

        tip.write_vint(fields.len() as i32)?;
        for field in fields {
            let (meta, fst_bytes) = write_field(field, &mut tim)?;
            tip.write_vint(field.field_number)?;
            tip.write_vint(fst_bytes.len() as i32)?;
            tip.write_bytes(&fst_bytes)?;
            metas.push(meta);
        }

        let mut tmd = ByteArrayDataOutput::new();
        tmd.write_vint(metas.len() as i32)?;
        for meta in &metas {
            tmd.write_vint(meta.field_number)?;
            tmd.write_vlong(meta.num_terms as i64)?;
            tmd.write_string(&String::from_utf8_lossy(&meta.min_term))?;
            tmd.write_string(&String::from_utf8_lossy(&meta.max_term))?;
            tmd.write_vlong(meta.first_block_fp as i64)?;
        }

        Ok(TermsFiles {
            tim: tim.into_bytes(),
            tmd: tmd.into_bytes(),
            tip: tip.into_bytes(),
        })
    }
}

/// Writes one field's blocks into `tim` and returns its metadata plus its
/// serialized FST.
fn write_field(field: &FieldTerms, tim: &mut ByteArrayDataOutput) -> Result<(FieldMeta, Vec<u8>)> {
    let entries: Vec<(&str, TermInfo)> = field
        .terms
        .iter()
        .map(|(term, info)| (term.as_str(), *info))
        .collect();

    let mut compiler = FstCompiler::new(Arc::new(ByteSequenceOutputs::new()));
    let mut first_block_fp: Option<u64> = None;

    for chunk in blocks(&entries) {
        let prefix = common_prefix(&chunk);
        let fp = tim.len() as u64;
        if first_block_fp.is_none() {
            first_block_fp = Some(fp);
        }

        let mut block = ByteArrayDataOutput::new();
        block.write_vint(prefix.len() as i32)?;
        block.write_bytes(&prefix)?;
        block.write_vint(chunk.len() as i32)?;
        for (term, info) in &chunk {
            let suffix = &term.as_bytes()[prefix.len()..];
            block.write_vint(suffix.len() as i32)?;
            block.write_bytes(suffix)?;
            block.write_vint(info.doc_freq)?;
            block.write_vlong(info.offset as i64)?;
            block.write_vint(info.length)?;
        }
        tim.write_bytes(&block.into_bytes())?;

        let last_term = chunk.last().expect("a block is never empty").0;
        compiler.add(&byte_key(last_term.as_bytes()), encode_fp(fp))?;
    }

    let fst = compiler.compile()?;
    let mut fst_bytes = ByteArrayDataOutput::new();
    fst.write_to(&mut fst_bytes)?;

    let meta = FieldMeta {
        field_number: field.field_number,
        num_terms: entries.len() as u64,
        min_term: entries
            .first()
            .map_or_else(Vec::new, |(t, _)| t.as_bytes().to_vec()),
        max_term: entries
            .last()
            .map_or_else(Vec::new, |(t, _)| t.as_bytes().to_vec()),
        first_block_fp: first_block_fp.unwrap_or(0),
    };
    Ok((meta, fst_bytes.into_bytes()))
}

/// Splits sorted entries into blocks: each block shares a first byte (so it has
/// a non-empty common prefix) and holds at most [`BLOCK_MAX_TERMS`] terms.
fn blocks<'a>(entries: &'a [(&'a str, TermInfo)]) -> Vec<Vec<(&'a str, TermInfo)>> {
    let mut result = Vec::new();
    let mut current: Vec<(&str, TermInfo)> = Vec::new();
    let mut first_byte: Option<u8> = None;

    for &(term, info) in entries {
        let byte = term.as_bytes().first().copied();
        let starts_new =
            !current.is_empty() && (current.len() == BLOCK_MAX_TERMS || byte != first_byte);
        if starts_new {
            result.push(std::mem::take(&mut current));
            first_byte = None;
        }
        if first_byte.is_none() {
            first_byte = byte;
        }
        current.push((term, info));
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

/// The longest common prefix of a block's terms, as bytes.
fn common_prefix(chunk: &[(&str, TermInfo)]) -> Vec<u8> {
    let Some((first, _)) = chunk.first() else {
        return Vec::new();
    };
    let mut prefix = first.as_bytes().to_vec();
    for (term, _) in &chunk[1..] {
        let bytes = term.as_bytes();
        let shared = prefix
            .iter()
            .zip(bytes)
            .take_while(|(left, right)| left == right)
            .count();
        prefix.truncate(shared);
    }
    prefix
}

/// A byte string as an FST key (each byte is one label).
fn byte_key(bytes: &[u8]) -> IntsRef {
    IntsRef::new(bytes.iter().map(|&byte| i32::from(byte)).collect())
}

/// Encodes a block offset as an FST output: eight little-endian bytes.
fn encode_fp(fp: u64) -> BytesRef {
    BytesRef::from_slice(&fp.to_le_bytes())
}

/// Decodes a block offset written by [`encode_fp`].
fn decode_fp(output: &BytesRef) -> Result<u64> {
    let bytes = output.as_slice();
    let array: [u8; 8] = bytes
        .try_into()
        .map_err(|_| Error::corrupt("terms FST output is not an 8-byte offset"))?;
    Ok(u64::from_le_bytes(array))
}

/// Loads a terms dictionary written by [`TermsWriter`].
pub struct TermsDictReader {
    tim: Vec<u8>,
    fields: BTreeMap<i32, (FieldMetaOwned, Fst<BytesRef>)>,
}

/// The reader's owned copy of a field's metadata.
struct FieldMetaOwned {
    num_terms: u64,
    min_term: String,
    max_term: String,
    #[allow(dead_code)]
    first_block_fp: u64,
}

impl TermsDictReader {
    /// Loads the three payloads produced by [`TermsWriter::write`].
    pub fn open(tim: Vec<u8>, tmd: &[u8], tip: &[u8]) -> Result<TermsDictReader> {
        let mut tmd_input = ByteArrayDataInput::from_slice(tmd);
        let field_count = tmd_input.read_vint()?;
        if field_count < 0 {
            return Err(Error::corrupt("negative terms field count"));
        }
        let mut metas = BTreeMap::new();
        for _ in 0..field_count {
            let field_number = tmd_input.read_vint()?;
            let num_terms = tmd_input.read_vlong()? as u64;
            let min_term = tmd_input.read_string()?;
            let max_term = tmd_input.read_string()?;
            let first_block_fp = tmd_input.read_vlong()? as u64;
            metas.insert(
                field_number,
                FieldMetaOwned {
                    num_terms,
                    min_term,
                    max_term,
                    first_block_fp,
                },
            );
        }

        let mut tip_input = ByteArrayDataInput::from_slice(tip);
        let tip_field_count = tip_input.read_vint()?;
        if tip_field_count != field_count {
            return Err(Error::corrupt("terms .tmd and .tip field counts differ"));
        }
        let mut fields = BTreeMap::new();
        for _ in 0..tip_field_count {
            let field_number = tip_input.read_vint()?;
            let tip_len = tip_input.read_vint()?;
            if tip_len < 0 || tip_len as usize > tip_input.remaining() {
                return Err(Error::corrupt("implausible terms FST length"));
            }
            let mut fst_bytes = vec![0u8; tip_len as usize];
            tip_input.read_bytes(&mut fst_bytes)?;
            let mut fst_input = ByteArrayDataInput::new(fst_bytes);
            let fst = Fst::read_from(&mut fst_input, Arc::new(ByteSequenceOutputs::new()))?;
            let meta = metas
                .remove(&field_number)
                .ok_or_else(|| Error::corrupt("terms FST has no matching metadata"))?;
            fields.insert(field_number, (meta, fst));
        }

        Ok(TermsDictReader { tim, fields })
    }

    /// The number of terms indexed for `field_number`.
    pub fn num_terms(&self, field_number: i32) -> Option<u64> {
        self.fields
            .get(&field_number)
            .map(|(meta, _)| meta.num_terms)
    }

    /// The smallest and largest terms of `field_number`.
    pub fn term_range(&self, field_number: i32) -> Option<(&str, &str)> {
        self.fields
            .get(&field_number)
            .map(|(meta, _)| (meta.min_term.as_str(), meta.max_term.as_str()))
    }

    /// Looks up a single term's dictionary entry, or `None` when it is absent.
    pub fn term_info(&self, field_number: i32, term: &str) -> Option<TermInfo> {
        let mut iter = self.terms_enum(field_number)?;
        match iter.seek_ceil(term) {
            Ok(Some((found, info))) if found.as_str() == term => Some(info),
            _ => None,
        }
    }

    /// Opens a cursor over `field_number`'s terms, or `None` if it is absent.
    pub fn terms_enum(&self, field_number: i32) -> Option<TermsEnum<'_>> {
        let (_, fst) = self.fields.get(&field_number)?;
        Some(TermsEnum {
            reader: self,
            blocks: FstEnum::new(fst),
            current: Vec::new(),
            index: 0,
        })
    }

    /// Reads and decodes the block at `fp`.
    fn read_block(&self, fp: u64) -> Result<Vec<(String, TermInfo)>> {
        let mut input = ByteArrayDataInput::from_slice(&self.tim);
        input.seek(fp)?;
        let prefix_len = input.read_vint()?;
        if prefix_len < 0 || prefix_len as usize > input.remaining() {
            return Err(Error::corrupt("implausible block prefix length"));
        }
        let mut prefix = vec![0u8; prefix_len as usize];
        input.read_bytes(&mut prefix)?;
        let num_terms = input.read_vint()?;
        // Each term needs at least a suffix-length vint, a doc-freq vint, an
        // offset vlong and a length vint, so a count above the remaining byte
        // count cannot be honest — bound the reservation before allocating.
        if num_terms < 0 || num_terms as usize > input.remaining() {
            return Err(Error::corrupt("implausible block term count"));
        }
        let mut terms = Vec::with_capacity(num_terms as usize);
        for _ in 0..num_terms {
            let suffix_len = input.read_vint()?;
            if suffix_len < 0 || suffix_len as usize > input.remaining() {
                return Err(Error::corrupt("implausible block suffix length"));
            }
            let mut bytes = prefix.clone();
            let mut suffix = vec![0u8; suffix_len as usize];
            input.read_bytes(&mut suffix)?;
            bytes.extend_from_slice(&suffix);
            let term = String::from_utf8(bytes)
                .map_err(|_| Error::corrupt("block term is not valid UTF-8"))?;
            let doc_freq = input.read_vint()?;
            let offset = input.read_vlong()? as u64;
            let length = input.read_vint()?;
            terms.push((
                term,
                TermInfo {
                    doc_freq,
                    offset,
                    length,
                },
            ));
        }
        Ok(terms)
    }
}

/// A sorted cursor over one field's terms.
pub struct TermsEnum<'a> {
    reader: &'a TermsDictReader,
    blocks: FstEnum<'a, BytesRef>,
    current: Vec<(String, TermInfo)>,
    index: usize,
}

impl TermsEnum<'_> {
    /// Advances to the next term, or `None` at the end.
    ///
    /// Named `next` after Lucene's `TermsEnum.next`; it cannot implement
    /// [`Iterator`], which cannot return a [`Result`].
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Option<(String, TermInfo)>> {
        loop {
            if let Some(entry) = self.current.get(self.index) {
                let entry = entry.clone();
                self.index += 1;
                return Ok(Some(entry));
            }
            match self.blocks.next()? {
                Some((_key, output)) => {
                    self.current = self.reader.read_block(decode_fp(&output)?)?;
                    self.index = 0;
                }
                None => return Ok(None),
            }
        }
    }

    /// Advances to the first term greater than or equal to `target`.
    pub fn seek_ceil(&mut self, target: &str) -> Result<Option<(String, TermInfo)>> {
        let found = self.blocks.seek_ceil(&byte_key(target.as_bytes()))?;
        let Some((_key, output)) = found else {
            self.current.clear();
            self.index = 0;
            return Ok(None);
        };
        self.current = self.reader.read_block(decode_fp(&output)?)?;
        let start = self
            .current
            .iter()
            .position(|(term, _)| term.as_str() >= target);
        match start {
            Some(index) => {
                let entry = self.current[index].clone();
                self.index = index + 1;
                Ok(Some(entry))
            }
            // Unreachable for writer-produced dictionaries: the FST selects the
            // block whose last term is >= `target`, so that block always holds a
            // term >= `target`. Guard the invariant rather than trust it.
            None => {
                debug_assert!(
                    false,
                    "terms FST selected a block with no term >= the target"
                );
                self.index = self.current.len();
                self.next()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(doc_freq: i32, offset: u64) -> TermInfo {
        TermInfo {
            doc_freq,
            offset,
            length: doc_freq * 2,
        }
    }

    fn sample_terms() -> BTreeMap<String, TermInfo> {
        let mut terms = BTreeMap::new();
        for (i, term) in [
            "a", "ab", "abc", "abd", "b", "ba", "banana", "band", "bandana", "zebra", "éclair",
        ]
        .iter()
        .enumerate()
        {
            terms.insert((*term).to_string(), info(i as i32 + 1, i as u64 * 10));
        }
        terms
    }

    fn build(field_number: i32, terms: BTreeMap<String, TermInfo>) -> TermsDictReader {
        let mut writer = TermsWriter::new();
        writer.add_field(FieldTerms {
            field_number,
            terms: terms.clone(),
        });
        let files = writer.write().unwrap();
        TermsDictReader::open(files.tim, &files.tmd, &files.tip).unwrap()
    }

    #[test]
    fn enumerates_all_terms_in_order() {
        let terms = sample_terms();
        let reader = build(0, terms.clone());
        assert_eq!(reader.num_terms(0), Some(terms.len() as u64));

        let mut iter = reader.terms_enum(0).unwrap();
        let mut seen = Vec::new();
        while let Some((term, _)) = iter.next().unwrap() {
            seen.push(term);
        }
        assert_eq!(seen, terms.keys().cloned().collect::<Vec<_>>());
    }

    #[test]
    fn term_info_round_trips() {
        let terms = sample_terms();
        let reader = build(0, terms.clone());
        let mut iter = reader.terms_enum(0).unwrap();
        while let Some((term, info)) = iter.next().unwrap() {
            assert_eq!(info, terms[&term]);
        }
    }

    #[test]
    fn range_reports_the_extremes() {
        let reader = build(0, sample_terms());
        let (min, max) = reader.term_range(0).unwrap();
        assert_eq!(min, "a");
        assert_eq!(max, "éclair");
    }

    #[test]
    fn seek_ceil_matches_a_btreemap_oracle() {
        let terms = sample_terms();
        let reader = build(0, terms.clone());
        let oracle: Vec<&String> = terms.keys().collect();

        let mut probes: Vec<String> = vec![String::new()];
        for byte in 0u8..=0x7f {
            probes.push(String::from_utf8_lossy(&[byte]).into_owned());
        }
        for probe in [
            "a", "ab", "abc", "abe", "b", "ban", "band", "bandan", "bananaz", "é", "éclair", "z",
            "zz", "aa", "bandana",
        ] {
            probes.push(probe.to_string());
        }

        for probe in &probes {
            let expected = oracle.iter().find(|term| term.as_str() >= probe.as_str());
            let mut iter = reader.terms_enum(0).unwrap();
            let actual = iter.seek_ceil(probe).unwrap().map(|(term, _)| term);
            assert_eq!(
                actual.as_ref(),
                expected.map(|term| &**term),
                "probe {probe:?}"
            );
        }
    }

    #[test]
    fn seek_ceil_then_next_continues_in_order() {
        let terms = sample_terms();
        let reader = build(0, terms.clone());
        let mut iter = reader.terms_enum(0).unwrap();
        let (first, _) = iter.seek_ceil("band").unwrap().unwrap();
        assert_eq!(first, "band");
        let mut rest = vec![first];
        while let Some((term, _)) = iter.next().unwrap() {
            rest.push(term);
        }
        let expected: Vec<String> = terms
            .keys()
            .filter(|term| term.as_str() >= "band")
            .cloned()
            .collect();
        assert_eq!(rest, expected);
    }

    #[test]
    fn missing_field_has_no_enum() {
        let reader = build(0, sample_terms());
        assert!(reader.terms_enum(7).is_none());
        assert_eq!(reader.num_terms(7), None);
    }

    #[test]
    fn multiple_fields_are_isolated() {
        let mut writer = TermsWriter::new();
        writer.add_field(FieldTerms {
            field_number: 1,
            terms: BTreeMap::from([("alpha".to_string(), info(1, 0))]),
        });
        writer.add_field(FieldTerms {
            field_number: 2,
            terms: BTreeMap::from([("beta".to_string(), info(2, 0))]),
        });
        let files = writer.write().unwrap();
        let reader = TermsDictReader::open(files.tim, &files.tmd, &files.tip).unwrap();

        let mut one = reader.terms_enum(1).unwrap();
        assert_eq!(one.next().unwrap().unwrap().0, "alpha");
        assert!(one.next().unwrap().is_none());

        let mut two = reader.terms_enum(2).unwrap();
        assert_eq!(two.next().unwrap().unwrap().0, "beta");
        assert!(two.next().unwrap().is_none());
    }

    #[test]
    fn implausible_lengths_are_rejected_not_allocated() {
        // An implausible .tip FST length must be rejected without allocating it.
        let mut tmd = ByteArrayDataOutput::new();
        tmd.write_vint(1).unwrap();
        tmd.write_vint(0).unwrap();
        tmd.write_vlong(0).unwrap();
        tmd.write_string("").unwrap();
        tmd.write_string("").unwrap();
        tmd.write_vlong(0).unwrap();
        let mut tip = ByteArrayDataOutput::new();
        tip.write_vint(1).unwrap();
        tip.write_vint(0).unwrap();
        tip.write_vint(i32::MAX).unwrap();
        assert!(TermsDictReader::open(Vec::new(), &tmd.into_bytes(), &tip.into_bytes()).is_err());

        // An implausible block prefix length must be rejected on read.
        let mut writer = TermsWriter::new();
        writer.add_field(FieldTerms {
            field_number: 0,
            terms: sample_terms(),
        });
        let files = writer.write().unwrap();
        let mut tim = files.tim.clone();
        // Overwrite the first block's prefix-length vint with `i32::MAX`.
        tim[..5].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x07]);
        let reader = TermsDictReader::open(tim, &files.tmd, &files.tip).unwrap();
        let mut iter = reader.terms_enum(0).unwrap();
        assert!(iter.next().is_err());
    }

    #[test]
    fn empty_dictionary_is_valid() {
        let writer = TermsWriter::new();
        let files = writer.write().unwrap();
        let reader = TermsDictReader::open(files.tim, &files.tmd, &files.tip).unwrap();
        assert!(reader.terms_enum(0).is_none());
    }
}
