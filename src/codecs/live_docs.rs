//! The live docs file format.
//!
//! A segment's live docs are a bit set, one bit per document, marking which
//! documents are still live (not deleted). This ruscene-native layout stores the
//! document count followed by the bit set, least-significant bit first.

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

/// Codec name written into a live docs file header.
pub const LIVE_DOCS_CODEC: &str = "RusceneLiveDocs";

/// On-disk version of the live docs layout.
pub const LIVE_DOCS_VERSION: i32 = 1;

/// Writes the live docs payload (framing excluded).
pub fn write(out: &mut dyn DataOutput, live: &[bool]) -> Result<()> {
    out.write_vint(live.len() as i32)?;

    let mut byte = 0u8;
    let mut bits = 0u8;
    for &alive in live {
        if alive {
            byte |= 1 << bits;
        }
        bits += 1;
        if bits == 8 {
            out.write_byte(byte)?;
            byte = 0;
            bits = 0;
        }
    }
    if bits > 0 {
        out.write_byte(byte)?;
    }
    Ok(())
}

/// Reads a live docs payload written by [`write()`].
pub fn read(input: &mut dyn DataInput) -> Result<Vec<bool>> {
    let count = input.read_vint()?;
    if count < 0 {
        return Err(Error::corrupt(format!("negative live docs count: {count}")));
    }

    let mut live = Vec::with_capacity(count as usize);
    let mut byte = 0u8;
    for index in 0..count as usize {
        if index % 8 == 0 {
            byte = input.read_byte()?;
        }
        live.push(byte & (1 << (index % 8)) != 0);
    }
    Ok(live)
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    #[test]
    fn roundtrip_preserves_bits() {
        for count in 0..20usize {
            let live: Vec<bool> = (0..count).map(|index| index % 3 != 0).collect();
            let mut out = ByteArrayDataOutput::new();
            write(&mut out, &live).unwrap();

            let mut input = ByteArrayDataInput::new(out.into_bytes());
            assert_eq!(read(&mut input).unwrap(), live);
        }
    }

    #[test]
    fn packs_eight_documents_per_byte() {
        let live = vec![true; 8];
        let mut out = ByteArrayDataOutput::new();
        write(&mut out, &live).unwrap();
        // one vint for the count, then one byte of flags.
        assert_eq!(out.len(), 1 + 1);
    }
}
