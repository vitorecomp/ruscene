//! Writes a small bit-packed array to a checksum-protected file and reads it
//! back, showing how the `store` and `util` layers fit together.
//!
//! Run with `cargo run --example store_roundtrip`.

use ruscene::Result;
use ruscene::store::{
    ChecksumIndexInput, ChecksumIndexOutput, DataInput, DataOutput, Directory, FsDirectory,
    IOContext, IndexOutput,
};
use ruscene::util::packed::{PackedIntsReader, PackedIntsWriter};

fn main() -> Result<()> {
    let root = std::env::temp_dir().join("ruscene-store-roundtrip");
    let directory = FsDirectory::open(&root)?;
    let file = "numbers.bin";

    let values: Vec<u64> = (0..16).collect();
    let bits_per_value = 5;

    {
        let mut output = ChecksumIndexOutput::new(directory.create_output(file, IOContext::FLUSH)?);

        let mut packed = PackedIntsWriter::new(bits_per_value);
        for &value in &values {
            packed.add(value);
        }
        let payload = packed.into_bytes();

        output.write_vint(payload.len() as i32)?;
        output.write_bytes(&payload)?;
        output.write_checksum()?;
        output.close()?;
    }

    println!("wrote {file} ({} bytes)", directory.file_length(file)?);

    let mut input = ChecksumIndexInput::new(directory.open_input(file, IOContext::READ_ONCE)?);
    let payload_len = input.read_vint()? as usize;
    let mut payload = vec![0u8; payload_len];
    input.read_bytes(&mut payload)?;
    input.verify_checksum()?;

    let reader = PackedIntsReader::new(&payload, bits_per_value, values.len());
    let decoded: Vec<u64> = (0..values.len()).map(|i| reader.get(i)).collect();
    assert_eq!(decoded, values);
    println!("verified checksum and decoded {decoded:?}");

    std::fs::remove_dir_all(&root).ok();
    Ok(())
}
