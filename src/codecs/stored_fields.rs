//! The stored fields file format.
//!
//! A ruscene-native layout: every document's stored `(name, value)` pairs are
//! written back to back, and the whole file is loaded when a segment reader
//! opens it. A doc-id-indexed layout (`fdx`/`fdt` in Lucene) can replace this
//! later without changing the reader API.

use crate::error::{Error, Result};
use crate::store::{DataInput, DataOutput};

/// Codec name written into a stored fields file header.
pub const STORED_FIELDS_CODEC: &str = "RusceneStoredFields";

/// On-disk version of the stored fields layout.
pub const STORED_FIELDS_VERSION: i32 = 1;

/// Writes the stored fields payload (framing excluded).
pub fn write(out: &mut dyn DataOutput, documents: &[Vec<(String, String)>]) -> Result<()> {
    out.write_vint(documents.len() as i32)?;
    for document in documents {
        out.write_vint(document.len() as i32)?;
        for (name, value) in document {
            out.write_string(name)?;
            out.write_string(value)?;
        }
    }
    Ok(())
}

/// Reads a stored fields payload written by [`write()`].
pub fn read(input: &mut dyn DataInput) -> Result<Vec<Vec<(String, String)>>> {
    let doc_count = input.read_vint()?;
    if doc_count < 0 {
        return Err(Error::corrupt(format!("negative doc count: {doc_count}")));
    }

    let mut documents = Vec::with_capacity(doc_count as usize);
    for _ in 0..doc_count {
        let field_count = input.read_vint()?;
        if field_count < 0 {
            return Err(Error::corrupt(format!(
                "negative field count: {field_count}"
            )));
        }
        let mut fields = Vec::with_capacity(field_count as usize);
        for _ in 0..field_count {
            let name = input.read_string()?;
            let value = input.read_string()?;
            fields.push((name, value));
        }
        documents.push(fields);
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use crate::store::{ByteArrayDataInput, ByteArrayDataOutput};

    use super::*;

    #[test]
    fn roundtrip_preserves_documents() {
        let documents = vec![
            vec![
                ("title".to_string(), "Ruscene".to_string()),
                ("body".to_string(), "a port".to_string()),
            ],
            vec![("title".to_string(), "Lucene".to_string())],
            vec![],
        ];

        let mut out = ByteArrayDataOutput::new();
        write(&mut out, &documents).unwrap();

        let mut input = ByteArrayDataInput::new(out.into_bytes());
        assert_eq!(read(&mut input).unwrap(), documents);
    }
}
