//! Rust side of the interchange probe: opens an index with ruscene and reads a little of it.
//!
//! The index holds the probe's 1,000 documents, written by `MakeIndex.java` or by
//! `write_index.rs`. The program prints what it read, or the error that stopped it.
//!
//! Usage: `read_index <directory>`

use ruscene::Result;
use ruscene::index::IndexReader;
use ruscene::store::FsDirectory;

fn run(path: &str) -> Result<()> {
    let directory = FsDirectory::open(path)?;
    let reader = IndexReader::open(Box::new(directory))?;
    let fox = reader.postings("body", "fox")?;
    println!(
        "documents={} segments={} body:fox={} title[0]={:?}",
        reader.num_docs(),
        reader.num_segments(),
        fox.len(),
        reader.stored_field(0, "title"),
    );
    if reader.num_docs() != 1000 || fox.len() != 1000 {
        eprintln!("unexpected content: the probe index holds 1,000 documents that all contain fox");
        std::process::exit(1);
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: read_index <directory>");
        std::process::exit(2);
    }
    if let Err(error) = run(&args[1]) {
        eprintln!("ERROR: {error}");
        std::process::exit(1);
    }
}
