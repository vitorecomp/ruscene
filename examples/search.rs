//! Index a few documents and rank them with queries.
//!
//! Run with `cargo run --example search`.

use ruscene::Result;
use ruscene::document::{Document, Field};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{BooleanQuery, IndexSearcher, Occur, PhraseQuery, TermQuery};
use ruscene::store::RamDirectory;

fn main() -> Result<()> {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let corpus = [
        ("Doc A", "the quick brown fox jumps"),
        ("Doc B", "the lazy dog sleeps all day"),
        ("Doc C", "quick quick quick fox fox"),
    ];
    for (title, body) in corpus {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::stored("title", title));
        writer.add_document(document)?;
    }
    writer.commit()?;
    writer.close()?;

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory))?);

    let fox = searcher.search(&TermQuery::new("body", "fox"), 10)?;
    println!("body:fox -> {} hit(s)", fox.total_hits);
    for hit in &fox.score_docs {
        let title = searcher.reader().stored_field(hit.doc, "title").unwrap();
        println!("  {title} (score {:.3})", hit.score);
    }

    let phrase = PhraseQuery::new("body", vec!["brown".to_string(), "fox".to_string()]);
    println!("\n\"brown fox\" -> {} hit(s)", searcher.count(&phrase)?);

    let query = BooleanQuery::new()
        .with(Occur::Must, Box::new(TermQuery::new("body", "fox")))
        .with(Occur::MustNot, Box::new(TermQuery::new("body", "quick")));
    println!(
        "\nfox AND NOT quick -> {:?}",
        searcher.search(&query, 10)?.doc_ids()
    );

    Ok(())
}
