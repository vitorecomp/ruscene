//! The output algebra of an FST, Lucene's `org.apache.lucene.util.fst.Outputs`.
//!
//! An FST maps a key to an output value that accumulates along the path from the
//! root. Shared arcs store only the part of an output common to every key below
//! them, so the algebra needs [`common`](Outputs::common),
//! [`subtract`](Outputs::subtract) and [`add`](Outputs::add) alongside
//! serialization. [`ByteSequenceOutputs`] and [`PositiveIntOutputs`] are the two
//! outputs Lucene uses for term dictionaries and weighted dictionaries.

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};
use crate::util::BytesRef;

use std::sync::Arc;

/// The algebra of FST output values.
pub trait Outputs<O>: Send + Sync {
    /// The longest prefix shared by `a` and `b`.
    fn common(&self, a: &O, b: &O) -> O;

    /// `output` with the shared prefix `inc` removed.
    ///
    /// `inc` is expected to be a prefix of `output`, as produced by
    /// [`common`](Self::common).
    fn subtract(&self, output: &O, inc: &O) -> O;

    /// Concatenates `prefix` and `output`.
    fn add(&self, prefix: &O, output: &O) -> O;

    /// Serializes an arc output.
    fn write(&self, output: &O, out: &mut dyn DataOutput) -> Result<()>;

    /// Serializes a final output; defaults to [`write`](Self::write).
    fn write_final_output(&self, output: &O, out: &mut dyn DataOutput) -> Result<()> {
        self.write(output, out)
    }

    /// Deserializes an arc output.
    fn read(&self, input: &mut dyn DataInput) -> Result<O>;

    /// Skips an arc output.
    fn skip_output(&self, input: &mut dyn DataInput) -> Result<()> {
        self.read(input).map(|_| ())
    }

    /// Deserializes a final output; defaults to [`read`](Self::read).
    fn read_final_output(&self, input: &mut dyn DataInput) -> Result<O> {
        self.read(input)
    }

    /// Skips a final output.
    fn skip_final_output(&self, input: &mut dyn DataInput) -> Result<()> {
        self.skip_output(input)
    }

    /// The identity output: the empty sequence, or weight zero.
    fn get_no_output(&self) -> O;

    /// A human readable rendering of `output`, for debugging.
    fn output_to_string(&self, output: &O) -> String;

    /// Combines two outputs added for the same key.
    ///
    /// Only [`PositiveIntOutputs`] defines this; the default reports the
    /// operation as unsupported.
    fn merge(&self, _first: &O, _second: &O) -> Result<O> {
        Err(Error::Other(
            "this outputs type does not support merge".to_string(),
        ))
    }
}

/// An output that is a byte sequence; the empty sequence is "no output".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ByteSequenceOutputs;

/// A sanity bound on a serialized output length, so a corrupt length cannot
/// trigger a huge allocation before the bytes are read. FST outputs are tiny.
const MAX_OUTPUT_BYTES: i32 = 1 << 24;

impl ByteSequenceOutputs {
    /// Creates the outputs algebra.
    pub fn new() -> Self {
        ByteSequenceOutputs
    }
}

impl Outputs<BytesRef> for ByteSequenceOutputs {
    fn common(&self, a: &BytesRef, b: &BytesRef) -> BytesRef {
        let a = a.as_slice();
        let b = b.as_slice();
        let mut len = 0;
        while len < a.len() && len < b.len() && a[len] == b[len] {
            len += 1;
        }
        BytesRef::from_slice(&a[..len])
    }

    fn subtract(&self, output: &BytesRef, inc: &BytesRef) -> BytesRef {
        let output = output.as_slice();
        let inc = inc.as_slice();
        debug_assert!(
            output.starts_with(inc),
            "the shared prefix must be a prefix of the output"
        );
        BytesRef::from_slice(&output[inc.len().min(output.len())..])
    }

    fn add(&self, prefix: &BytesRef, output: &BytesRef) -> BytesRef {
        let mut bytes = Vec::with_capacity(prefix.len() + output.len());
        bytes.extend_from_slice(prefix.as_slice());
        bytes.extend_from_slice(output.as_slice());
        BytesRef::from(bytes)
    }

    fn write(&self, output: &BytesRef, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vint(output.len() as i32)?;
        out.write_bytes(output.as_slice())
    }

    fn read(&self, input: &mut dyn DataInput) -> Result<BytesRef> {
        let length = input.read_vint()?;
        if !(0..=MAX_OUTPUT_BYTES).contains(&length) {
            return Err(Error::corrupt(format!(
                "implausible output length: {length}"
            )));
        }
        let mut bytes = vec![0u8; length as usize];
        input.read_bytes(&mut bytes)?;
        Ok(BytesRef::from(bytes))
    }

    fn skip_output(&self, input: &mut dyn DataInput) -> Result<()> {
        let length = input.read_vint()?;
        if !(0..=MAX_OUTPUT_BYTES).contains(&length) {
            return Err(Error::corrupt(format!(
                "implausible output length: {length}"
            )));
        }
        input.skip_bytes(length as u64)
    }

    fn get_no_output(&self) -> BytesRef {
        BytesRef::new()
    }

    fn output_to_string(&self, output: &BytesRef) -> String {
        output.utf8_to_string_lossy()
    }
}

/// An output that is a non-negative weight, summed along a path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PositiveIntOutputs;

impl PositiveIntOutputs {
    /// Creates the outputs algebra.
    pub fn new() -> Self {
        PositiveIntOutputs
    }
}

impl Outputs<i64> for PositiveIntOutputs {
    fn common(&self, a: &i64, b: &i64) -> i64 {
        (*a).min(*b)
    }

    fn subtract(&self, output: &i64, inc: &i64) -> i64 {
        output - inc
    }

    fn add(&self, prefix: &i64, output: &i64) -> i64 {
        prefix + output
    }

    fn write(&self, output: &i64, out: &mut dyn DataOutput) -> Result<()> {
        out.write_vlong(*output)
    }

    fn read(&self, input: &mut dyn DataInput) -> Result<i64> {
        input.read_vlong()
    }

    fn get_no_output(&self) -> i64 {
        0
    }

    fn output_to_string(&self, output: &i64) -> String {
        output.to_string()
    }

    fn merge(&self, first: &i64, second: &i64) -> Result<i64> {
        Ok(first + second)
    }
}

/// Two outputs carried together, Lucene's `PairOutputs.Pair`.
///
/// The FST treats the pair as one value, but each component keeps its own
/// algebra: the analyzing suggesters store a weight and a surface form in one
/// arc, so a lookup can rank by weight while still recovering the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pair<A, B> {
    /// The first component.
    pub output1: A,
    /// The second component.
    pub output2: B,
}

/// The algebra of a pair of outputs, Lucene's `PairOutputs`.
///
/// Every operation is applied componentwise, so the pair behaves exactly like
/// its two parts with no interaction between them.
pub struct PairOutputs<A, B> {
    outputs1: Arc<dyn Outputs<A>>,
    outputs2: Arc<dyn Outputs<B>>,
}

impl<A, B> PairOutputs<A, B> {
    /// Creates the pair algebra from the two component algebras.
    pub fn new(outputs1: Arc<dyn Outputs<A>>, outputs2: Arc<dyn Outputs<B>>) -> Self {
        PairOutputs { outputs1, outputs2 }
    }

    /// Builds a pair value.
    pub fn new_pair(&self, output1: A, output2: B) -> Pair<A, B> {
        Pair { output1, output2 }
    }
}

impl<A, B> Outputs<Pair<A, B>> for PairOutputs<A, B>
where
    A: Clone + Send + Sync,
    B: Clone + Send + Sync,
{
    fn common(&self, a: &Pair<A, B>, b: &Pair<A, B>) -> Pair<A, B> {
        self.new_pair(
            self.outputs1.common(&a.output1, &b.output1),
            self.outputs2.common(&a.output2, &b.output2),
        )
    }

    fn subtract(&self, output: &Pair<A, B>, inc: &Pair<A, B>) -> Pair<A, B> {
        self.new_pair(
            self.outputs1.subtract(&output.output1, &inc.output1),
            self.outputs2.subtract(&output.output2, &inc.output2),
        )
    }

    fn add(&self, prefix: &Pair<A, B>, output: &Pair<A, B>) -> Pair<A, B> {
        self.new_pair(
            self.outputs1.add(&prefix.output1, &output.output1),
            self.outputs2.add(&prefix.output2, &output.output2),
        )
    }

    fn write(&self, output: &Pair<A, B>, out: &mut dyn DataOutput) -> Result<()> {
        self.outputs1.write(&output.output1, out)?;
        self.outputs2.write(&output.output2, out)
    }

    fn read(&self, input: &mut dyn DataInput) -> Result<Pair<A, B>> {
        let output1 = self.outputs1.read(input)?;
        let output2 = self.outputs2.read(input)?;
        Ok(self.new_pair(output1, output2))
    }

    fn skip_output(&self, input: &mut dyn DataInput) -> Result<()> {
        self.outputs1.skip_output(input)?;
        self.outputs2.skip_output(input)
    }

    fn get_no_output(&self) -> Pair<A, B> {
        self.new_pair(self.outputs1.get_no_output(), self.outputs2.get_no_output())
    }

    fn output_to_string(&self, output: &Pair<A, B>) -> String {
        format!(
            "<pair:{},{}>",
            self.outputs1.output_to_string(&output.output1),
            self.outputs2.output_to_string(&output.output2)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};
    use std::sync::Arc;

    #[test]
    fn byte_sequence_prefix_algebra() {
        let outputs = ByteSequenceOutputs::new();
        let a = BytesRef::from("abX");
        let b = BytesRef::from("abY");
        let shared = outputs.common(&a, &b);
        assert_eq!(shared.as_slice(), b"ab");
        assert_eq!(outputs.subtract(&a, &shared).as_slice(), b"X");
        assert_eq!(
            outputs.add(&shared, &BytesRef::from("Y")).as_slice(),
            b"abY"
        );
        // No shared prefix.
        assert!(outputs.common(&a, &BytesRef::from("z")).is_empty());
        // No output is the empty sequence.
        assert!(outputs.get_no_output().is_empty());
    }

    #[test]
    fn byte_sequence_roundtrip() {
        let outputs = ByteSequenceOutputs::new();
        let output = BytesRef::from("term");
        let mut out = ByteArrayDataOutput::new();
        outputs.write(&output, &mut out).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(outputs.read(&mut input).unwrap(), output);

        let mut out = ByteArrayDataOutput::new();
        outputs.write(&output, &mut out).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        outputs.skip_output(&mut input).unwrap();
        assert_eq!(input.remaining(), 0);
    }

    #[test]
    fn positive_int_algebra() {
        let outputs = PositiveIntOutputs::new();
        assert_eq!(outputs.common(&5, &3), 3);
        assert_eq!(outputs.subtract(&5, &3), 2);
        assert_eq!(outputs.add(&3, &2), 5);
        assert_eq!(outputs.get_no_output(), 0);
        assert_eq!(outputs.merge(&4, &6).unwrap(), 10);
    }

    #[test]
    fn implausibly_large_output_length_is_rejected() {
        let outputs = ByteSequenceOutputs::new();
        let mut out = ByteArrayDataOutput::new();
        out.write_vint(MAX_OUTPUT_BYTES + 1).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert!(outputs.read(&mut input).is_err());
    }

    #[test]
    fn positive_int_roundtrip() {
        let outputs = PositiveIntOutputs::new();
        for value in [0i64, 1, 42, 1_000_000, i64::MAX] {
            let mut out = ByteArrayDataOutput::new();
            outputs.write(&value, &mut out).unwrap();
            let mut input = ByteArrayDataInput::new(out.into_bytes());
            assert_eq!(outputs.read(&mut input).unwrap(), value);
        }
    }

    /// The pair algebra the analyzing suggesters build: a weight and a surface.
    fn weight_and_surface() -> PairOutputs<i64, BytesRef> {
        PairOutputs::new(
            Arc::new(PositiveIntOutputs::new()),
            Arc::new(ByteSequenceOutputs::new()),
        )
    }

    #[test]
    fn pair_algebra_is_componentwise() {
        let outputs = weight_and_surface();
        let a = outputs.new_pair(5, BytesRef::from("abX"));
        let b = outputs.new_pair(3, BytesRef::from("abY"));

        assert_eq!(
            outputs.common(&a, &b),
            outputs.new_pair(3, BytesRef::from("ab"))
        );
        assert_eq!(
            outputs.subtract(&a, &outputs.new_pair(3, BytesRef::from("ab"))),
            outputs.new_pair(2, BytesRef::from("X"))
        );
        assert_eq!(
            outputs.add(
                &outputs.new_pair(3, BytesRef::from("ab")),
                &outputs.new_pair(2, BytesRef::from("Y"))
            ),
            outputs.new_pair(5, BytesRef::from("abY"))
        );
        assert_eq!(
            outputs.get_no_output(),
            outputs.new_pair(0, BytesRef::new())
        );
        assert_eq!(outputs.output_to_string(&a), "<pair:5,abX>");
    }

    #[test]
    fn pair_roundtrips_both_components() {
        let outputs = weight_and_surface();
        let output = outputs.new_pair(42, BytesRef::from("surface"));
        let mut out = ByteArrayDataOutput::new();
        outputs.write(&output, &mut out).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(outputs.read(&mut input).unwrap(), output);

        let mut out = ByteArrayDataOutput::new();
        outputs.write(&output, &mut out).unwrap();
        let mut input = ByteArrayDataInput::new(out.into_bytes());
        outputs.skip_output(&mut input).unwrap();
        assert_eq!(input.remaining(), 0);
    }
}
