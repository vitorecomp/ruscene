# ruscene

Ruscene is a Rust implementation of [Apache Lucene](https://lucene.apache.org/).
It mirrors Lucene's package layout so the Rust and Java sources can be read side
by side, while taking advantage of Rust's type system, error handling and
performance.

The crate is organised the same way as Lucene's core:

| Module | Lucene package | Contents |
|--------|----------------|----------|
| `util` | `o.a.l.util` | value types, numeric primitives, FSTs, automata, BKD, packing |
| `store` | `o.a.l.store` | the `Directory` abstraction and its IO primitives |
| `analysis` | `o.a.l.analysis` | tokenizers, filters and analyzers (incl. Snowball, phonetics) |
| `document` | `o.a.l.document` | the in-memory document/field model and field queries |
| `facet` | `o.a.l.facet` | facet fields and counts over a result set |
| `geo` | `o.a.l.geo` | geometry, coordinate encoding and shape parsing |
| `codecs` | `o.a.l.codecs` | on-disk file formats and their codec framing |
| `index` | `o.a.l.index` | index writing and reading |
| `search` | `o.a.l.search` | queries, scoring, sorting, highlighting and ranked results |
| `suggest` | `o.a.l.search.suggest` | weighted-completion suggesters built on FSTs |

## Documentation

The API documentation is available with `cargo doc` and is also hosted at

-> <https://nobuffer.dev/links/ruscene-docs>

## Example

A simple storage round trip:

```rust
use ruscene::store::{DataInput, DataOutput, Directory, IOContext, RamDirectory};
use ruscene::Result;

fn main() -> Result<()> {
    let directory = RamDirectory::new();

    {
        let mut output = directory.create_output("demo.bin", IOContext::DEFAULT)?;
        output.write_int(0x0102_0304)?;
        output.write_string("Ruscene")?;
        output.close()?;
    }

    let mut input = directory.open_input("demo.bin", IOContext::DEFAULT)?;
    println!("magic {:#010x}, name {:?}", input.read_int()?, input.read_string()?);
    Ok(())
}
```

A runnable version lives in `cargo run --example store_roundtrip`, which also
shows the `util::packed` bit-packing and the checksum framing working together.

A full indexing round trip lives in `cargo run --example index_roundtrip`:
documents are analyzed and written to an inverted index by `IndexWriter`, then
read back through `IndexReader` (stored fields, postings and term lookup).

Queries and ranking are shown in `cargo run --example search`: the same index is
searched with `TermQuery`, `PhraseQuery` and `BooleanQuery`, with hits ranked by
`BM25Similarity` through `IndexSearcher`.

Run `cargo run --example` with no argument to list all 28 examples, each of
which demonstrates one area of the port.

## Benchmarks

`cargo bench` runs the dependency-free `index_search` harness: it builds a
deterministic corpus, indexes it, then times the read path (term, phrase and
boolean queries), reporting throughput and mean latency.

```console
$ cargo bench
ruscene benchmarks: 50000 documents, 2000 queries per search

index: add_document             50000 ops in   0.352s  = 142045 ops/s  (7.04µs/op)
index: commit                   50000 ops in   0.043s  = 1162790 ops/s  (860ns/op)
search: term                     2000 ops in   1.764s  = 1133 ops/s  (882.342µs/op)
search: phrase                   2000 ops in   4.324s  = 462 ops/s  (2.161729ms/op)
search: boolean                  2000 ops in   4.290s  = 466 ops/s  (2.145239ms/op)
```

The corpus size and the number of timed queries are configurable with
`RUSCENE_BENCH_DOCS` and `RUSCENE_BENCH_QUERIES`.

## Lucene integration

Ruscene is validated against Lucene itself. Each ported area has an oracle: a
small Java program under `tools/` that runs the reference Lucene implementation
and prints a canonical trace, plus a matching `*_oracle` example under
`examples/` that produces the same trace from ruscene. Running both and diffing
the output pins behaviour to Lucene, release by release.

For example:

```console
$ cargo run --example doc_values_query_oracle -- --generate > ruscene.txt
$ tools/document/java_oracle.sh DocValuesQueryOracle > lucene.txt
$ diff ruscene.txt lucene.txt
```

The analysis, phonetics, suggesters, geo and document areas all have oracles in
`tools/`.

### On-disk formats

The codec *framing* follows Lucene: every file is wrapped in a versioned header
and a CRC32 footer by `codecs::codec_util`, and the compound-file container is
Lucene-shaped. The `codecs::Codec` abstraction is the extension point for the
per-segment formats, and the first concrete codec, `codecs::Lucene104Codec`, is
registered under Lucene's own name.

Eleven formats are ported to Lucene's exact byte layout and covered by
byte-for-byte tests that compare a real commit's files against the documented
layout:

- live docs (`.liv`, `Lucene90LiveDocs`): the live/deleted bitmap with its
  base-36 generation suffix;
- norms (`.nvd`/`.nvm`, `Lucene90NormsData`/`Lucene90NormsMetadata`): the
  dense/sparse metadata entries, the `IndexedDISI` doc-set encoding in
  `codecs::indexed_disi`, and the minimal-width value blocks;
- doc values (`.dvd`/`.dvm`/`.dvp`,
  `Lucene90DocValuesData`/`Lucene90DocValuesMetadata`/`Lucene90DocValuesDISI`):
  all five value types (numeric, binary, sorted, sorted set, sorted numeric),
  the GCD/table/block numeric encodings with their jump tables, the LZ4 term
  dictionary (`codecs::lucene90_doc_values`, built on `util::lz4`), the
  monotonic address tables and the sparse presence `IndexedDISI` in `.dvp`;
- stored fields (`.fdt`/`.fdx`/`.fdm`,
  `Lucene90StoredFieldsFastData`/`Lucene90FieldsIndexIdx`/`Lucene90FieldsIndexMeta`):
  chunked documents compressed with LZ4 against a preset dictionary
  (`codecs::lucene90_stored_fields`, built on `util::lz4`), the packed
  per-document integer arrays, and the two `DirectMonotonic` chunk indexes;
- term vectors (`.tvd`/`.tvx`/`.tvm`,
  `Lucene90TermVectorsData`/`Lucene90TermVectorsIndexIdx`/`Lucene90TermVectorsIndexMeta`):
  chunked documents with their distinct field numbers, per-field flags and
  packed term metadata, the LZ4-compressed term suffixes
  (`codecs::lucene90_term_vectors`, built on `util::lz4` and
  `util::block_packed`), and the monotonic chunk index;
- field infos (`.fnm`, `Lucene94FieldInfos`): one entry per field, in field
  number order, carrying its flags, index options, doc values type and
  generation, its codec attributes, and the structured point and vector
  descriptions;
- points (`.kdd`/`.kdi`/`.kdm`,
  `Lucene90PointsFormatData`/`Index`/`Meta`): the BKD tree in `util::bkd`, with
  its leaf common-prefix and cardinality compression, prefix-coded packed
  index, the `DocIdsWriter` doc-id encodings, and the per-field metadata that
  records the tree shape and absolute file pointers;
- postings (`.doc`/`.pos`/`.pay`/`.psm`,
  `Lucene104PostingsWriter{Doc,Pos,Pay,Meta}`): the packed 256-document blocks
  with their competitive impacts, `ForUtil`/`PForUtil` doc and frequency
  encodings, the level-1 and level-0 skip records (which the streaming reader
  follows to `advance` across whole blocks), the packed positions, and the
  payload lengths/bytes that full position blocks keep in `.pay` (with the
  trailing partial block interleaved into `.pos`);
- term dictionary (`.tim`/`.tip`/`.tmd`,
  `BlockTreeTermsDict`/`BlockTreeTermsIndex`/`BlockTreeTermsMeta`): the
  Lucene103 block tree, with its shared-prefix blocks, the `.tip` trie and its
  floor splits, the run-length-coded term statistics, the LZ4 and
  `LowercaseAsciiCompression` suffix blobs, and each term's postings term state
  (byte pointers into `.doc`/`.pos`/`.pay`);
- segment info (`.si`, `Lucene90SegmentInfo`): the writer version and minimum
  contributing version, the document count, the compound and block flags, the
  diagnostics and codec attributes, and the file set;
- commit point (`segments_N`, codec `segments`, format version 11): the commit
  Lucene version, index-created major, version, name counter, the minimum
  segment version, and one entry per segment (name, id, codec, deletion
  generation and count, the field-infos and doc-values generations, and the
  per-commit id), plus the commit user data.

Both segment-level files are read back by Lucene 10.6's own
`SegmentInfos.readLatestCommit`, so a ruscene commit's metadata is
interchangeable with Lucene's; their byte-for-byte tests pin the payload to
goldens taken from `tools/index/SegmentInfoOracle.java`.

## Testing

```console
$ cargo test
```

The suite covers every module and each oracle, and the CI workflow
(`.github/workflows/ci.yml`) enforces `cargo fmt --check`, `cargo clippy -D
warnings` and `cargo test`.

## Contribution

All contributions are welcome. Organising the issues for a smoother on-ramp is
still on the list, so feel free to propose features through issues and pull
requests. The initial focus is the Lucene core, so merges are prioritised with
that in mind.

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE).
