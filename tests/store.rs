//! End-to-end tests for the `store` layer, exercised through the public API.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use ruscene::store::{
    ChecksumIndexInput, ChecksumIndexOutput, DataInput, DataOutput, Directory, FsDirectory,
    IOContext, IndexOutput, RamDirectory,
};
use ruscene::util::packed::{PackedIntsReader, PackedIntsWriter};

fn temp_directory() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("ruscene-it-{}-{sequence}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path
}

/// Runs the same encoding checks against any [`Directory`] implementation.
fn assert_roundtrip(directory: &dyn Directory) {
    let name = "segment.bin";
    {
        let mut output = directory.create_output(name, IOContext::FLUSH).unwrap();
        output.write_short(-2).unwrap();
        output.write_vint(1_000_000).unwrap();
        output.write_zlong(-42).unwrap();
        output.write_string("héllo wörld").unwrap();
        output.close().unwrap();
    }

    assert!(directory.file_exists(name));
    assert_eq!(directory.file_length(name).unwrap(), 2 + 3 + 1 + 14);

    let mut input = directory.open_input(name, IOContext::READ_ONCE).unwrap();
    assert_eq!(input.read_short().unwrap(), -2);
    assert_eq!(input.read_vint().unwrap(), 1_000_000);
    assert_eq!(input.read_zlong().unwrap(), -42);
    assert_eq!(input.read_string().unwrap(), "héllo wörld");
}

#[test]
fn ram_directory_roundtrip() {
    assert_roundtrip(&RamDirectory::new());
}

#[test]
fn fs_directory_roundtrip() {
    let root = temp_directory();
    let directory = FsDirectory::open(&root).unwrap();
    assert_roundtrip(&directory);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn checksummed_file_verifies() {
    let directory = RamDirectory::new();
    {
        let mut output = ChecksumIndexOutput::new(
            directory
                .create_output("crc.bin", IOContext::DEFAULT)
                .unwrap(),
        );
        output.write_vlong(123_456_789).unwrap();
        output.write_string("payload").unwrap();
        output.write_checksum().unwrap();
        output.close().unwrap();
    }

    let mut input =
        ChecksumIndexInput::new(directory.open_input("crc.bin", IOContext::DEFAULT).unwrap());
    assert_eq!(input.read_vlong().unwrap(), 123_456_789);
    assert_eq!(input.read_string().unwrap(), "payload");
    input.verify_checksum().unwrap();
}

#[test]
fn directories_can_be_used_as_trait_objects() {
    let directories: Vec<Box<dyn Directory>> = vec![
        Box::new(RamDirectory::new()),
        Box::new(FsDirectory::open(temp_directory()).unwrap()),
    ];
    for directory in directories {
        directory.create_output("f", IOContext::DEFAULT).unwrap();
        assert_eq!(directory.list_all().unwrap(), vec!["f".to_string()]);
        directory.delete_file("f").unwrap();
    }
}

#[test]
fn packed_ints_survive_a_store_roundtrip() {
    let directory = RamDirectory::new();
    let values: Vec<u64> = (0..64).map(|i| (i * 3) % 100).collect();

    {
        let mut output = directory
            .create_output("packed", IOContext::DEFAULT)
            .unwrap();
        let mut writer = PackedIntsWriter::new(7);
        for &value in &values {
            writer.add(value);
        }
        let payload = writer.into_bytes();
        output.write_vint(payload.len() as i32).unwrap();
        output.write_bytes(&payload).unwrap();
        output.close().unwrap();
    }

    let mut input = directory.open_input("packed", IOContext::DEFAULT).unwrap();
    let length = input.read_vint().unwrap() as usize;
    let mut payload = vec![0u8; length];
    input.read_bytes(&mut payload).unwrap();

    let reader = PackedIntsReader::new(&payload, 7, values.len());
    for (i, &expected) in values.iter().enumerate() {
        assert_eq!(reader.get(i), expected);
    }
}

#[test]
fn locks_are_exclusive_per_directory() {
    let directory = RamDirectory::new();
    let lock = directory.obtain_lock("write.lock").unwrap();
    lock.ensure_valid().unwrap();
    assert!(directory.obtain_lock("write.lock").is_err());
    lock.close().unwrap();
    // Released, so a new lock can be taken.
    let second = directory.obtain_lock("write.lock").unwrap();
    assert!(second.ensure_valid().is_ok());
}

#[test]
fn fs_locks_create_and_remove_a_lock_file() {
    let root = temp_directory();
    let directory = FsDirectory::open(&root).unwrap();
    let lock = directory.obtain_lock("write.lock").unwrap();
    assert!(root.join("write.lock").is_file());
    assert!(directory.obtain_lock("write.lock").is_err());

    lock.close().unwrap();
    assert!(!root.join("write.lock").exists());
    assert!(directory.obtain_lock("write.lock").is_ok());
    drop(directory);
    fs::remove_dir_all(&root).unwrap();
}
