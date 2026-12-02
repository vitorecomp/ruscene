//! Rust side of the interchange probe: writes the probe's 1,000 documents with ruscene.
//!
//! `MakeIndex.java` writes the same documents with Lucene 10.6.0. Keep the two in step.
//!
//! Usage: `write_index <directory> <basic|rich> <cfs|nocfs>`

use ruscene::Result;
use ruscene::document::{Document, Field};
use ruscene::index::{IndexWriter, IndexWriterConfig};
use ruscene::store::FsDirectory;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("usage: write_index <directory> <basic|rich> <cfs|nocfs>");
        std::process::exit(2);
    }
    let rich = args[2] != "basic";
    let compound = args[3] == "cfs";

    let directory = FsDirectory::open(&args[1])?;
    let config = IndexWriterConfig::default().with_use_compound_file(compound);
    let mut writer = IndexWriter::create(config, Box::new(directory))?;

    for i in 0..1000i64 {
        let mut document = Document::new();
        let body = format!("the quick brown fox number {i} jumps over lazy dog {}", i % 7);
        document.add(Field::text("body", body));
        document.add(Field::string("tag", format!("tag{}", i % 5)));
        document.add(Field::stored("title", format!("Post {i}")));
        if rich {
            document.add(Field::numeric("n", i));
            document.add(Field::long_point("p", i));
            document.add(Field::sorted("s", format!("s{}", i % 13)));
        }
        writer.add_document(document)?;
    }
    writer.commit()?;
    writer.close()?;
    Ok(())
}
