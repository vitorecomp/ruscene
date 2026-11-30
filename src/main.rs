//! A small tour of the storage layer.
//!
//! Run with `cargo run`. For a full indexing round trip see
//! `examples/index_roundtrip.rs`, which builds an index with [`IndexWriter`]
//! and reads it back with [`IndexReader`]. This demo exercises a lower layer: a
//! [`Directory`] plus the Lucene-compatible [`DataInput`]/[`DataOutput`]
//! encodings.
//!
//! [`IndexWriter`]: ruscene::index::IndexWriter
//! [`IndexReader`]: ruscene::index::IndexReader

use ruscene::Result;
use ruscene::store::{Directory, IOContext, RamDirectory};

fn main() -> Result<()> {
    let directory = RamDirectory::new();

    {
        let mut output = directory.create_output("demo.bin", IOContext::DEFAULT)?;
        output.write_int(0x0102_0304)?;
        output.write_string("Ruscene")?;
        output.close()?;
    }

    let mut input = directory.open_input("demo.bin", IOContext::DEFAULT)?;
    let magic = input.read_int()?;
    let name = input.read_string()?;

    println!(
        "read {name:?} with magic {magic:#010x} from a {} byte file",
        directory.file_length("demo.bin")?
    );
    println!("files in directory: {:?}", directory.list_all()?);

    Ok(())
}
