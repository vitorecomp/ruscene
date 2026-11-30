//! The norms file format.
//!
//! Norms are a one-byte length factor per document per field, used for scoring.
//! This ruscene-native layout stores, for every field that has norms, one byte
//! per document in the segment.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

/// Codec name written into a norms file header.
pub const NORMS_CODEC: &str = "RusceneNorms";

/// On-disk version of the norms layout.
pub const NORMS_VERSION: i32 = 1;

/// Writes the norms payload (framing excluded).
pub fn write(out: &mut dyn DataOutput, norms: &BTreeMap<i32, Vec<u8>>) -> Result<()> {
    out.write_vint(norms.len() as i32)?;
    for (field_number, bytes) in norms {
        out.write_vint(*field_number)?;
        out.write_vint(bytes.len() as i32)?;
        out.write_bytes(bytes)?;
    }
    Ok(())
}

/// Reads a norms payload written by [`write()`].
pub fn read(input: &mut dyn DataInput) -> Result<BTreeMap<i32, Vec<u8>>> {
    let field_count = input.read_vint()?;
    if field_count < 0 {
        return Err(Error::corrupt(format!(
            "negative field count: {field_count}"
        )));
    }

    let mut norms = BTreeMap::new();
    for _ in 0..field_count {
        let field_number = input.read_vint()?;
        let length = input.read_vint()?;
        if length < 0 {
            return Err(Error::corrupt(format!("negative norms length: {length}")));
        }
        let mut bytes = vec![0u8; length as usize];
        input.read_bytes(&mut bytes)?;
        norms.insert(field_number, bytes);
    }
    Ok(norms)
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    #[test]
    fn roundtrip_preserves_norms() {
        let mut norms = BTreeMap::new();
        norms.insert(0, vec![1u8, 2, 3]);
        norms.insert(2, vec![250u8, 255]);

        let mut out = ByteArrayDataOutput::new();
        write(&mut out, &norms).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(read(&mut input).unwrap(), norms);
    }
}
