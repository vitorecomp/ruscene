//! The [`Directory`] abstraction and its IO primitives.
//!
//! Mirrors Lucene's `org.apache.lucene.store` package: a [`Directory`] is a flat
//! namespace of named byte streams, and [`IndexInput`]/[`IndexOutput`] read and
//! write those streams using Lucene's wire encodings (little-endian fixed width
//! integers, 7-bit variable length integers and zig-zag encoded signed values;
//! codec headers and footers are the exception, written big-endian).

pub mod byte_array_data;
pub mod checksum;
pub mod data_input;
pub mod data_output;
pub mod directory;
pub mod fs_directory;
pub mod index_input;
pub mod index_output;
pub mod io_context;
pub mod lock;
pub mod ram_directory;

pub use byte_array_data::{ByteArrayDataInput, ByteArrayDataOutput};
pub use checksum::{ChecksumIndexInput, ChecksumIndexOutput};
pub use data_input::DataInput;
pub use data_output::DataOutput;
pub use directory::Directory;
pub use fs_directory::FsDirectory;
pub use index_input::IndexInput;
pub use index_output::IndexOutput;
pub use io_context::IOContext;
pub use lock::{FsLock, Lock, NoLock};
pub use ram_directory::RamDirectory;
