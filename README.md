# ruscene

Ruscene is a Rust implementation of the lucene lib,
the focus is to maintain all the capabilities of the
original lib with the adition of the Rust features, 
and also improving the performance

The main focus will be given in the indexation process
allow the generation of the files in the same format
of the original lucene lib, meaning the that will be possible
to used it along any query interface that use lucene in its core
such as elastic search of soilrs

## Documentation

All the documetation is avaible with rust-doc and its also hosted in
my personal website on the page

-> nobuffer.dev/links/ruscene-docs

## Bench marks

The main point of making this implmentation in rust is to allow a better performance and also a better usage of resources. To make this assertation is follow benchmarks where developed and the oringinal libs as well of this one
is tested

## Example

This a simple code example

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

## Lucene integration

To integrategrate both the libs the example is give on the examples folder
where the

## Contribution

All the contribution is welcome, i dint't have time yet to organaze the issues 
for a better integration with the commnunity, feel free to help, and propose
funcionalities

The main intial focus is the lucene core. So I will give priority for the merges with that in mind.
