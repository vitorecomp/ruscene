//! Index a few documents with `IndexWriter` and read them back with
//! `IndexReader`.
//!
//! Run with `cargo run --example index_roundtrip`.

use ruscene::Result;
use ruscene::document::{Document, Field};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::store::RamDirectory;

fn main() -> Result<()> {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let corpus = [
        ("First post", "the quick brown fox"),
        ("Second post", "the lazy dog sleeps"),
        ("Third post", "quick quick fox"),
    ];
    for (title, body) in corpus {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::stored("title", title));
        writer.add_document(document)?;
    }
    writer.commit()?;
    writer.close()?;

    let reader = IndexReader::open(Box::new(directory))?;
    println!(
        "indexed {} documents in {} segment(s)",
        reader.num_docs(),
        reader.num_segments()
    );
    for doc_id in 0..reader.num_docs() {
        println!("  doc {doc_id}: {:?}", reader.stored_field(doc_id, "title"));
    }
    println!(
        "docs containing \"fox\":   {:?}",
        reader.postings("body", "fox")?
    );
    println!(
        "docs containing \"quick\": {:?}",
        reader.postings("body", "quick")?
    );

    Ok(())
}
