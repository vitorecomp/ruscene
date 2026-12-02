//! The Lucene90 stored fields format, `Lucene90StoredFieldsFormat`.
//!
//! Stored fields are the original `(name, value)` pairs a document was indexed
//! with, kept verbatim so they can be returned at search time. Lucene's default
//! `Lucene104Codec` stores them with `Lucene90StoredFieldsFormat` in
//! `BEST_SPEED` mode, i.e. `Lucene90CompressingStoredFieldsFormat` with an
//! `LZ4WithPresetDictCompressionMode`. This module writes and reads that exact
//! byte layout (version `1`):
//!
//! ```text
//! .fdt --> IndexHeader, Chunk*, Footer
//! .fdx --> IndexHeader, docs DirectMonotonic, startPointers DirectMonotonic, Footer
//! .fdm --> IndexHeader, chunkSize, index table, chunk counts, Footer
//! ```
//!
//! Documents are buffered and flushed in chunks. A chunk's header records its
//! first document, its document count and two integer arrays (the per-document
//! stored-field counts and byte lengths); the documents' serialized fields
//! follow, compressed with LZ4 against a preset dictionary. The `.fdx` index
//! maps documents to chunk start pointers through two
//! [`DirectMonotonicWriter`](crate::util::monotonic::DirectMonotonicWriter)
//! sequences, and `.fdm` carries that index's metadata plus the chunk counts.
//!
//! Values are modelled as `(String, String)` pairs like
//! [`crate::index::SegmentData`]; every stored value is written as Lucene's
//! `STRING` field type.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::store::{ByteArrayDataOutput, DataInput, DataOutput};
use crate::util::lz4::{self, HashTable};
use crate::util::monotonic::{DirectMonotonicMeta, DirectMonotonicReader, DirectMonotonicWriter};

/// Codec name written into the fields (`.fdt`) header (`formatName`).
pub const STORED_FIELDS_FORMAT_NAME: &str = "Lucene90StoredFieldsFastData";

/// Codec name written into the metadata (`.fdm`) header (`INDEX_CODEC_NAME` +
/// `"Meta"`).
pub const STORED_FIELDS_META_CODEC: &str = "Lucene90FieldsIndexMeta";

/// Codec name written into the index (`.fdx`) header (`INDEX_CODEC_NAME` +
/// `"Idx"`).
pub const STORED_FIELDS_INDEX_CODEC: &str = "Lucene90FieldsIndexIdx";

/// On-disk version of the fields and metadata files (`VERSION_CURRENT`).
pub const STORED_FIELDS_VERSION: i32 = 1;

/// On-disk version of the fields index file (`FieldsIndexWriter.VERSION_CURRENT`).
pub const STORED_FIELDS_INDEX_VERSION: i32 = 0;

/// The fields index records one entry per `2^10` chunks (`blockShift`).
const BLOCK_SHIFT: u32 = 10;

/// The minimum byte size of a chunk (`BEST_SPEED_BLOCK_LENGTH`, 10 x 8kB).
const CHUNK_SIZE: usize = 10 * 8 * 1024;

/// The maximum number of documents per chunk (`maxDocsPerChunk`).
const MAX_DOCS_PER_CHUNK: usize = 1024;

/// Stored field type byte: a UTF-8 string (`STRING`).
const STRING: u8 = 0x00;
/// Stored field type byte: a byte array (`BYTE_ARR`).
const BYTE_ARR: u8 = 0x01;

/// Bits reserved for the field type in the `infoAndBits` header.
const TYPE_BITS: i32 = 3;
/// Mask selecting the field type from `infoAndBits`.
const TYPE_MASK: i64 = (1 << TYPE_BITS) - 1;

/// Block size of the packed integer arrays in a chunk header.
const INTS_BLOCK_SIZE: usize = 128;
/// `INTS_BLOCK_SIZE - 1`, the number of values that must follow a full block.
const INTS_BLOCK_SIZE_MINUS_ONE: usize = INTS_BLOCK_SIZE - 1;

/// The bytes of the three stored fields files, framed with a codec header.
///
/// Each vector contains the index header followed by the file body; the caller
/// appends the footer through [`super::codec_util::write_footer`].
pub struct StoredFieldsFiles {
    /// The `.fdt` fields file.
    pub fdt: Vec<u8>,
    /// The `.fdx` fields index file.
    pub fdx: Vec<u8>,
    /// The `.fdm` fields metadata file.
    pub fdm: Vec<u8>,
}

/// Buffers documents into chunks and writes each chunk to `.fdt`.
struct ChunkWriter {
    fdt: ByteArrayDataOutput,
    hash_table: HashTable,
    buffered: ByteArrayDataOutput,
    counts: Vec<i32>,
    ends: Vec<i32>,
    doc_base: i32,
    num_docs_per_chunk: Vec<i64>,
    chunk_pointers: Vec<i64>,
    num_chunks: i64,
    num_dirty_chunks: i64,
    num_dirty_docs: i64,
}

impl ChunkWriter {
    /// Serializes one document's fields into the buffer and records its size.
    fn add_document(
        &mut self,
        document: &[(String, String)],
        name_to_number: &BTreeMap<&str, i32>,
    ) -> Result<()> {
        for (name, value) in document {
            let number = *name_to_number.get(name.as_str()).ok_or_else(|| {
                Error::illegal_argument(format!("stored field \"{name}\" has no field info"))
            })?;
            let info_and_bits = ((number as i64) << TYPE_BITS) | STRING as i64;
            self.buffered.write_vlong(info_and_bits)?;
            self.buffered.write_string(value)?;
        }
        self.counts.push(document.len() as i32);
        self.ends.push(self.buffered.len() as i32);
        if self.buffered.len() >= CHUNK_SIZE || self.counts.len() >= MAX_DOCS_PER_CHUNK {
            self.flush(false)?;
        }
        Ok(())
    }

    /// Writes the buffered documents as one chunk.
    fn flush(&mut self, force: bool) -> Result<()> {
        let num_buffered = self.counts.len();
        self.num_chunks += 1;
        if force {
            self.num_dirty_chunks += 1;
            self.num_dirty_docs += num_buffered as i64;
        }
        self.num_docs_per_chunk.push(num_buffered as i64);
        self.chunk_pointers.push(self.fdt.len() as i64);

        // Turn the end offsets into per-document lengths.
        let mut lengths: Vec<i32> = Vec::with_capacity(num_buffered);
        let mut previous = 0i32;
        for &end in &self.ends {
            lengths.push(end - previous);
            previous = end;
        }

        let capacity = self.buffered.len();
        let sliced = capacity >= 2 * CHUNK_SIZE;
        let dirty_bit = if force { 2 } else { 0 };
        let sliced_bit = if sliced { 1 } else { 0 };
        self.fdt.write_vint(self.doc_base)?;
        self.fdt
            .write_vint(((num_buffered as i32) << 2) | dirty_bit | sliced_bit)?;
        save_ints(&mut self.fdt, &self.counts)?;
        save_ints(&mut self.fdt, &lengths)?;

        compress_chunk(
            self.buffered.as_slice(),
            &mut self.fdt,
            &mut self.hash_table,
        )?;

        self.doc_base += num_buffered as i32;
        self.counts.clear();
        self.ends.clear();
        self.buffered.reset();
        Ok(())
    }
}

/// Writes `documents` as Lucene's `.fdt` / `.fdx` / `.fdm` trio.
///
/// `fields` lists the segment's fields as `(number, name)` pairs, used to encode
/// each stored value's field number; it must contain every stored field name.
///
/// # Errors
///
/// Returns [`Error::illegal_argument`] if a stored field name is unknown.
pub fn write_all(
    id: &[u8],
    documents: &[Vec<(String, String)>],
    fields: &[(i32, &str)],
) -> Result<StoredFieldsFiles> {
    let name_to_number: BTreeMap<&str, i32> = fields
        .iter()
        .map(|&(number, name)| (name, number))
        .collect();

    let mut fdt = ByteArrayDataOutput::new();
    let mut fdx = ByteArrayDataOutput::new();
    let mut fdm = ByteArrayDataOutput::new();
    super::codec_util::write_index_header(
        &mut fdt,
        STORED_FIELDS_FORMAT_NAME,
        STORED_FIELDS_VERSION,
        id,
        "",
    )?;
    super::codec_util::write_index_header(
        &mut fdx,
        STORED_FIELDS_INDEX_CODEC,
        STORED_FIELDS_INDEX_VERSION,
        id,
        "",
    )?;
    super::codec_util::write_index_header(
        &mut fdm,
        STORED_FIELDS_META_CODEC,
        STORED_FIELDS_VERSION,
        id,
        "",
    )?;
    fdm.write_vint(CHUNK_SIZE as i32)?;

    let mut writer = ChunkWriter {
        fdt,
        // LZ4's hash table is reused for every chunk, exactly as Lucene's
        // compressor is; stale entries are validated against the current buffer,
        // and reusing them is observable in the compressed bytes.
        hash_table: HashTable::new(),
        buffered: ByteArrayDataOutput::new(),
        counts: Vec::new(),
        ends: Vec::new(),
        doc_base: 0,
        num_docs_per_chunk: Vec::new(),
        chunk_pointers: Vec::new(),
        num_chunks: 0,
        num_dirty_chunks: 0,
        num_dirty_docs: 0,
    };

    for document in documents {
        writer.add_document(document, &name_to_number)?;
    }
    if !writer.counts.is_empty() {
        writer.flush(true)?;
    }

    // The fields index: two monotonic sequences over the `chunks + 1` markers.
    let chunk_count = writer.num_chunks + 1;
    let max_pointer = writer.fdt.len() as i64;
    let mut docs = DirectMonotonicWriter::new(chunk_count as u64, BLOCK_SHIFT)?;
    let mut doc = 0i64;
    docs.add(0)?;
    for &num_docs in &writer.num_docs_per_chunk {
        doc += num_docs;
        docs.add(doc)?;
    }
    let mut file_pointers = DirectMonotonicWriter::new(chunk_count as u64, BLOCK_SHIFT)?;
    for &pointer in &writer.chunk_pointers {
        file_pointers.add(pointer)?;
    }
    file_pointers.add(max_pointer)?;

    fdm.write_int(documents.len() as i32)?;
    fdm.write_int(BLOCK_SHIFT as i32)?;
    fdm.write_int(chunk_count as i32)?;
    fdm.write_long(fdx.len() as i64)?;
    let (docs_meta, docs_data) = docs.finish()?;
    fdm.write_bytes(&docs_meta)?;
    fdx.write_bytes(&docs_data)?;
    fdm.write_long(fdx.len() as i64)?;
    let (pointers_meta, pointers_data) = file_pointers.finish()?;
    fdm.write_bytes(&pointers_meta)?;
    fdx.write_bytes(&pointers_data)?;
    fdm.write_long(fdx.len() as i64)?;
    fdm.write_long(max_pointer)?;
    fdm.write_vlong(writer.num_chunks)?;
    fdm.write_vlong(writer.num_dirty_chunks)?;
    fdm.write_vlong(writer.num_dirty_docs)?;

    Ok(StoredFieldsFiles {
        fdt: writer.fdt.into_bytes(),
        fdx: fdx.into_bytes(),
        fdm: fdm.into_bytes(),
    })
}

/// Writes one per-document integer array, `StoredFieldsInts.saveInts`.
///
/// A single value is a bare vInt; longer arrays carry a bit-width byte followed
/// by the packed values.
fn save_ints(out: &mut dyn DataOutput, values: &[i32]) -> Result<()> {
    if values.len() == 1 {
        out.write_vint(values[0])?;
    } else {
        write_ints(values, out)?;
    }
    Ok(())
}

/// Writes `values`, all-equal or packed at 8/16/32 bits (`StoredFieldsInts`).
fn write_ints(values: &[i32], out: &mut dyn DataOutput) -> Result<()> {
    let all_equal = values.iter().all(|value| *value == values[0]);
    if all_equal {
        out.write_byte(0)?;
        out.write_vint(values[0])?;
        return Ok(());
    }

    let mut max: u64 = 0;
    for &value in values {
        max |= value as u32 as u64;
    }
    if max <= 0xff {
        out.write_byte(8)?;
        write_ints8(values, out)
    } else if max <= 0xffff {
        out.write_byte(16)?;
        write_ints16(values, out)
    } else {
        out.write_byte(32)?;
        write_ints32(values, out)
    }
}

fn write_ints8(values: &[i32], out: &mut dyn DataOutput) -> Result<()> {
    let count = values.len();
    let mut k = 0;
    while k + INTS_BLOCK_SIZE_MINUS_ONE < count {
        let step = k;
        for i in 0..16 {
            let l = (values[step + i] as u64) << 56
                | (values[step + 16 + i] as u64) << 48
                | (values[step + 32 + i] as u64) << 40
                | (values[step + 48 + i] as u64) << 32
                | (values[step + 64 + i] as u64) << 24
                | (values[step + 80 + i] as u64) << 16
                | (values[step + 96 + i] as u64) << 8
                | (values[step + 112 + i] as u64);
            out.write_long(l as i64)?;
        }
        k += INTS_BLOCK_SIZE;
    }
    while k < count {
        out.write_byte(values[k] as u8)?;
        k += 1;
    }
    Ok(())
}

fn write_ints16(values: &[i32], out: &mut dyn DataOutput) -> Result<()> {
    let count = values.len();
    let mut k = 0;
    while k + INTS_BLOCK_SIZE_MINUS_ONE < count {
        let step = k;
        for i in 0..32 {
            let l = (values[step + i] as u64) << 48
                | (values[step + 32 + i] as u64) << 32
                | (values[step + 64 + i] as u64) << 16
                | (values[step + 96 + i] as u64);
            out.write_long(l as i64)?;
        }
        k += INTS_BLOCK_SIZE;
    }
    while k < count {
        out.write_short(values[k] as i16)?;
        k += 1;
    }
    Ok(())
}

fn write_ints32(values: &[i32], out: &mut dyn DataOutput) -> Result<()> {
    let count = values.len();
    let mut k = 0;
    while k + INTS_BLOCK_SIZE_MINUS_ONE < count {
        let step = k;
        for i in 0..64 {
            let l = (values[step + i] as u64) << 32 | (values[step + 64 + i] as u64);
            out.write_long(l as i64)?;
        }
        k += INTS_BLOCK_SIZE;
    }
    while k < count {
        out.write_int(values[k])?;
        k += 1;
    }
    Ok(())
}

/// Compresses one chunk, slicing it when it is at least twice `CHUNK_SIZE`.
fn compress_chunk(
    input: &[u8],
    out: &mut ByteArrayDataOutput,
    hash_table: &mut HashTable,
) -> Result<()> {
    let capacity = input.len();
    if capacity >= 2 * CHUNK_SIZE {
        let mut compressed = 0;
        while compressed < capacity {
            let l = CHUNK_SIZE.min(capacity - compressed);
            compress_slice(&input[compressed..compressed + l], out, hash_table)?;
            compressed += CHUNK_SIZE;
        }
    } else {
        compress_slice(input, out, hash_table)?;
    }
    Ok(())
}

/// Compresses one `LZ4WithPresetDictCompressionMode` unit: a dictionary
/// followed by up to ten sub blocks sharing it.
fn compress_slice(
    input: &[u8],
    out: &mut ByteArrayDataOutput,
    hash_table: &mut HashTable,
) -> Result<()> {
    let len = input.len();
    let dict_length = lz4::MAX_DISTANCE.min(len / 20);
    let block_length = (len - dict_length).div_ceil(10);
    out.write_vint(dict_length as i32)?;
    out.write_vint(block_length as i32)?;

    let mut buffer = vec![0u8; dict_length + block_length];
    let mut compressed: Vec<u8> = Vec::new();

    // The dictionary itself.
    buffer[..dict_length].copy_from_slice(&input[..dict_length]);
    let mut block = ByteArrayDataOutput::new();
    lz4::compress_with_dictionary(&buffer, 0, 0, dict_length, &mut block, hash_table)?;
    let bytes = block.into_bytes();
    out.write_vint(bytes.len() as i32)?;
    compressed.extend_from_slice(&bytes);

    // The sub blocks, each compressed against the dictionary.
    let mut start = dict_length;
    while start < len {
        let l = block_length.min(len - start);
        buffer[dict_length..dict_length + l].copy_from_slice(&input[start..start + l]);
        let mut block = ByteArrayDataOutput::new();
        lz4::compress_with_dictionary(&buffer, 0, dict_length, l, &mut block, hash_table)?;
        let bytes = block.into_bytes();
        out.write_vint(bytes.len() as i32)?;
        compressed.extend_from_slice(&bytes);
        start += block_length;
    }

    out.write_bytes(&compressed)?;
    Ok(())
}

/// A cursor over a byte slice, implementing [`DataInput`].
struct SliceReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> SliceReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        SliceReader { bytes, pos: 0 }
    }
}

impl DataInput for SliceReader<'_> {
    fn read_byte(&mut self) -> Result<u8> {
        let byte = *self
            .bytes
            .get(self.pos)
            .ok_or_else(|| Error::corrupt("stored fields ended early"))?;
        self.pos += 1;
        Ok(byte)
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<()> {
        let end = self.pos + buf.len();
        let bytes = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| Error::corrupt("stored fields ended early"))?;
        buf.copy_from_slice(bytes);
        self.pos = end;
        Ok(())
    }
}

/// Reads a per-document integer array written by [`save_ints`].
fn read_ints(input: &mut dyn DataInput, count: usize) -> Result<Vec<i32>> {
    if count == 1 {
        return Ok(vec![input.read_vint()?]);
    }
    let bpv = input.read_byte()?;
    let mut values = vec![0i32; count];
    match bpv {
        0 => {
            let value = input.read_vint()?;
            values.fill(value);
        }
        8 => read_ints8(input, &mut values)?,
        16 => read_ints16(input, &mut values)?,
        32 => read_ints32(input, &mut values)?,
        _ => {
            return Err(Error::corrupt(format!(
                "unsupported number of bits per value: {bpv}"
            )));
        }
    }
    Ok(values)
}

fn read_ints8(input: &mut dyn DataInput, values: &mut [i32]) -> Result<()> {
    let count = values.len();
    let mut k = 0;
    while k + INTS_BLOCK_SIZE_MINUS_ONE < count {
        let step = k;
        let mut longs = [0i64; 16];
        input.read_longs(&mut longs)?;
        for i in 0..16 {
            let l = longs[i] as u64;
            values[step + i] = ((l >> 56) & 0xFF) as i32;
            values[step + 16 + i] = ((l >> 48) & 0xFF) as i32;
            values[step + 32 + i] = ((l >> 40) & 0xFF) as i32;
            values[step + 48 + i] = ((l >> 32) & 0xFF) as i32;
            values[step + 64 + i] = ((l >> 24) & 0xFF) as i32;
            values[step + 80 + i] = ((l >> 16) & 0xFF) as i32;
            values[step + 96 + i] = ((l >> 8) & 0xFF) as i32;
            values[step + 112 + i] = (l & 0xFF) as i32;
        }
        k += INTS_BLOCK_SIZE;
    }
    while k < count {
        values[k] = input.read_byte()? as i32;
        k += 1;
    }
    Ok(())
}

fn read_ints16(input: &mut dyn DataInput, values: &mut [i32]) -> Result<()> {
    let count = values.len();
    let mut k = 0;
    while k + INTS_BLOCK_SIZE_MINUS_ONE < count {
        let step = k;
        let mut longs = [0i64; 32];
        input.read_longs(&mut longs)?;
        for i in 0..32 {
            let l = longs[i] as u64;
            values[step + i] = ((l >> 48) & 0xFFFF) as i32;
            values[step + 32 + i] = ((l >> 32) & 0xFFFF) as i32;
            values[step + 64 + i] = ((l >> 16) & 0xFFFF) as i32;
            values[step + 96 + i] = (l & 0xFFFF) as i32;
        }
        k += INTS_BLOCK_SIZE;
    }
    while k < count {
        values[k] = input.read_short()? as u16 as i32;
        k += 1;
    }
    Ok(())
}

fn read_ints32(input: &mut dyn DataInput, values: &mut [i32]) -> Result<()> {
    let count = values.len();
    let mut k = 0;
    while k + INTS_BLOCK_SIZE_MINUS_ONE < count {
        let step = k;
        let mut longs = [0i64; 64];
        input.read_longs(&mut longs)?;
        for i in 0..64 {
            let l = longs[i] as u64;
            values[step + i] = (l >> 32) as i32;
            values[step + 64 + i] = l as i32;
        }
        k += INTS_BLOCK_SIZE;
    }
    while k < count {
        values[k] = input.read_int()?;
        k += 1;
    }
    Ok(())
}

/// Decompresses a whole chunk, undoing the slicing the compressor applied.
fn decompress_chunk(input: &[u8], original_length: usize, chunk_size: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(original_length);
    if original_length == 0 {
        return Ok(out);
    }
    let mut reader = SliceReader::new(input);
    if original_length >= 2 * chunk_size {
        let mut remaining = original_length;
        while remaining > 0 {
            let l = chunk_size.min(remaining);
            decompress_unit(&mut reader, l, &mut out)?;
            remaining -= l;
        }
    } else {
        decompress_unit(&mut reader, original_length, &mut out)?;
    }
    Ok(out)
}

/// Decompresses one `LZ4WithPresetDictCompressionMode` unit `original_length`
/// bytes long, appending them to `out`.
fn decompress_unit(
    input: &mut dyn DataInput,
    original_length: usize,
    out: &mut Vec<u8>,
) -> Result<()> {
    let dict_length = input.read_vint()? as usize;
    let block_length = input.read_vint()? as usize;
    input.read_vint()?; // compressed length of the dictionary, unused

    let mut total = dict_length;
    let mut num_blocks = 0;
    while total < original_length {
        input.read_vint()?;
        total += block_length;
        num_blocks += 1;
    }

    let mut buffer = vec![0u8; dict_length + block_length];
    lz4::decompress(input, dict_length, &mut buffer, 0)?;
    out.extend_from_slice(&buffer[..dict_length]);

    let mut produced = dict_length;
    for _ in 0..num_blocks {
        let bytes_to_decompress = block_length.min(original_length - produced);
        lz4::decompress(input, bytes_to_decompress, &mut buffer, dict_length)?;
        out.extend_from_slice(&buffer[dict_length..dict_length + bytes_to_decompress]);
        produced += bytes_to_decompress;
    }
    Ok(())
}

/// The number of monotonic metadata blocks for `num_values` values.
fn num_blocks(num_values: u64, block_shift: u32) -> usize {
    if num_values == 0 {
        0
    } else {
        (((num_values - 1) >> block_shift) + 1) as usize
    }
}

/// Reads the stored fields written by [`write_all`].
///
/// The `.fdt` chunk pointers and `.fdx` offsets are absolute file pointers, so
/// the arguments are the whole files (headers included); only the `.fdm` index
/// header is skipped. `fields` maps field numbers back to names.
///
/// # Errors
///
/// Returns [`Error::corrupt`] if the metadata or a chunk is malformed, and
/// [`Error::illegal_argument`] if a field number is unknown.
pub fn read(
    fdt: &[u8],
    fdx: &[u8],
    fdm: &[u8],
    fields: &[(i32, &str)],
) -> Result<Vec<Vec<(String, String)>>> {
    let name_by_number: BTreeMap<i32, &str> = fields
        .iter()
        .map(|&(number, name)| (number, name))
        .collect();

    let header = super::codec_util::index_header_length(STORED_FIELDS_META_CODEC, "") as usize;
    let mut meta = SliceReader::new(fdm.get(header..).unwrap_or(&[]));
    let chunk_size = meta.read_vint()? as usize;
    let num_docs = meta.read_int()?;
    let block_shift = meta.read_int()? as u32;
    let chunk_count = meta.read_int()? as u64;
    if num_docs < 0 || chunk_count == 0 {
        return Err(Error::corrupt("invalid stored fields metadata"));
    }

    let off1 = meta.read_long()? as usize;
    let meta_len = num_blocks(chunk_count, block_shift) * 21;
    let docs_meta = fdm
        .get(meta.pos + header..meta.pos + header + meta_len)
        .ok_or_else(|| Error::corrupt("truncated stored fields metadata"))?;
    meta.pos += meta_len;
    let off2 = meta.read_long()? as usize;
    let pointers_meta = fdm
        .get(meta.pos + header..meta.pos + header + meta_len)
        .ok_or_else(|| Error::corrupt("truncated stored fields metadata"))?;
    meta.pos += meta_len;
    let off3 = meta.read_long()? as usize;
    let max_pointer = meta.read_long()? as usize;
    let _ = max_pointer;

    let docs_meta = DirectMonotonicMeta::load(docs_meta, chunk_count, block_shift)?;
    let pointers_meta = DirectMonotonicMeta::load(pointers_meta, chunk_count, block_shift)?;
    let docs = DirectMonotonicReader::new(
        docs_meta,
        fdx.get(off1..off2)
            .ok_or_else(|| Error::corrupt("stored fields index out of range"))?,
    )?;
    let pointers = DirectMonotonicReader::new(
        pointers_meta,
        fdx.get(off2..off3)
            .ok_or_else(|| Error::corrupt("stored fields index out of range"))?,
    )?;

    let mut documents = Vec::with_capacity(num_docs as usize);
    // The current chunk's decoded state, reloaded only when the document crosses
    // a chunk boundary.
    let mut loaded_chunk = i64::MIN;
    let mut doc_base = 0i32;
    let mut counts: Vec<i32> = Vec::new();
    let mut ends: Vec<i32> = Vec::new();
    let mut data: Vec<u8> = Vec::new();

    for document in 0..num_docs {
        let found = docs.binary_search(0, chunk_count, document as i64)?;
        let chunk = if found >= 0 { found } else { -found - 2 };
        if chunk != loaded_chunk {
            load_chunk(
                fdt,
                &pointers,
                chunk,
                chunk_size,
                &mut doc_base,
                &mut counts,
                &mut ends,
                &mut data,
            )?;
            loaded_chunk = chunk;
        }

        let local = (document - doc_base) as usize;
        let field_count = counts
            .get(local)
            .copied()
            .ok_or_else(|| Error::corrupt("stored fields chunk is missing a document"))?
            as usize;
        if field_count == 0 {
            documents.push(Vec::new());
            continue;
        }
        let start: usize = ends[..local].iter().map(|&l| l as usize).sum();
        let end = start + ends[local] as usize;
        let doc_bytes = data
            .get(start..end)
            .ok_or_else(|| Error::corrupt("stored fields document out of range"))?;
        documents.push(read_document(doc_bytes, field_count, &name_by_number)?);
    }

    Ok(documents)
}

/// Parses one chunk's header and decompresses its documents into `data`.
#[allow(clippy::too_many_arguments)]
fn load_chunk(
    fdt: &[u8],
    pointers: &DirectMonotonicReader<'_>,
    chunk: i64,
    chunk_size: usize,
    doc_base: &mut i32,
    counts: &mut Vec<i32>,
    ends: &mut Vec<i32>,
    data: &mut Vec<u8>,
) -> Result<()> {
    let start = pointers.get(chunk as u64) as usize;
    let mut input = SliceReader::new(
        fdt.get(start..)
            .ok_or_else(|| Error::corrupt("stored fields chunk out of range"))?,
    );
    *doc_base = input.read_vint()?;
    let code = input.read_vint()?;
    let count = (code >> 2) as usize;

    *counts = read_ints(&mut input, count)?;
    *ends = read_ints(&mut input, count)?;

    let header_length = input.pos;
    let next = pointers.get(chunk as u64 + 1) as usize;
    let compressed = fdt
        .get(start + header_length..next)
        .ok_or_else(|| Error::corrupt("stored fields chunk out of range"))?;
    let total: usize = ends.iter().map(|&l| l as usize).sum();
    *data = decompress_chunk(compressed, total, chunk_size)?;
    Ok(())
}

/// Parses `field_count` stored fields out of a document's bytes.
fn read_document(
    bytes: &[u8],
    field_count: usize,
    name_by_number: &BTreeMap<i32, &str>,
) -> Result<Vec<(String, String)>> {
    let mut input = SliceReader::new(bytes);
    let mut fields = Vec::with_capacity(field_count);
    for _ in 0..field_count {
        let info_and_bits = input.read_vlong()?;
        let number = (info_and_bits >> TYPE_BITS) as i32;
        let type_id = (info_and_bits & TYPE_MASK) as u8;
        let name = name_by_number
            .get(&number)
            .ok_or_else(|| Error::illegal_argument(format!("no field info for number {number}")))?
            .to_string();
        let value = match type_id {
            STRING => input.read_string()?,
            BYTE_ARR => {
                let length = input.read_vint()? as usize;
                let mut raw = vec![0u8; length];
                input.read_bytes(&mut raw)?;
                String::from_utf8_lossy(&raw).into_owned()
            }
            _ => {
                return Err(Error::corrupt(format!(
                    "unsupported stored field type: {type_id}"
                )));
            }
        };
        fields.push((name, value));
    }
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use crate::store::ByteArrayDataInput;
    use crate::util::constants::ID_LENGTH;

    use super::*;

    fn roundtrip(documents: &[Vec<(String, String)>], fields: &[(i32, &str)]) {
        let id = [3u8; ID_LENGTH];
        let files = write_all(&id, documents, fields).unwrap();
        let read_back = read(&files.fdt, &files.fdx, &files.fdm, fields).unwrap();
        assert_eq!(&read_back, documents);
    }

    #[test]
    fn packed_ints_round_trip() {
        let cases: Vec<Vec<i32>> = vec![
            vec![7],
            vec![5, 5, 5, 5],
            vec![0, 1, 2, 3, 200, 255],
            vec![1, 300, 65535, 2],
            vec![1, 100_000, -3, 7],
            (0..300).map(|i| i * 7).collect(),
            (0..128).map(|i| if i == 0 { 1 } else { 0 }).collect(),
        ];
        for values in cases {
            let mut out = ByteArrayDataOutput::new();
            save_ints(&mut out, &values).unwrap();
            let bytes = out.into_bytes();
            let mut input = ByteArrayDataInput::new(bytes);
            assert_eq!(read_ints(&mut input, values.len()).unwrap(), values);
        }
    }

    #[test]
    fn empty_index_round_trips() {
        roundtrip(&[], &[]);
    }

    #[test]
    fn single_document_round_trips() {
        let documents = vec![vec![
            ("title".to_string(), "Ruscene".to_string()),
            ("body".to_string(), "a port".to_string()),
        ]];
        roundtrip(&documents, &[(0, "title"), (1, "body")]);
    }

    #[test]
    fn documents_without_stored_fields_round_trip() {
        let documents = vec![
            vec![],
            vec![("body".to_string(), "hello".to_string())],
            vec![],
        ];
        roundtrip(&documents, &[(0, "body")]);
    }

    #[test]
    fn many_documents_span_multiple_chunks() {
        // `maxDocsPerChunk` is 1024, so 2500 short documents form three chunks.
        let documents: Vec<Vec<(String, String)>> = (0..2500)
            .map(|i| {
                vec![
                    ("title".to_string(), format!("doc {i}")),
                    ("body".to_string(), format!("body number {i}")),
                ]
            })
            .collect();
        roundtrip(&documents, &[(0, "title"), (1, "body")]);
    }

    #[test]
    fn a_large_document_is_sliced_and_round_trips() {
        // More than twice the chunk size forces the compressor to slice.
        let big = "x".repeat(200_000);
        let documents = vec![
            vec![("title".to_string(), "small".to_string())],
            vec![("title".to_string(), big)],
            vec![("title".to_string(), "after".to_string())],
        ];
        roundtrip(&documents, &[(0, "title")]);
    }
}
