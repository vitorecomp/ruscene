//! End-to-end indexing tests: write documents with an `IndexWriter` and read
//! them back with an `IndexReader`.

use ruscene::codecs::{
    FOOTER_LENGTH, VectorIndexReader, VectorValuesReader, lucene90_stored_fields,
    lucene90_term_vectors, read_footer, read_index_header,
};
use ruscene::document::{Document, Field};
use ruscene::index::{
    DocValuesType, IndexReader, IndexWriter, IndexWriterConfig, OpenMode, VectorEncoding,
    VectorSimilarityFunction,
};
use ruscene::search::{IndexSearcher, MatchAllDocsQuery, TermQuery};
use ruscene::store::{ByteArrayDataInput, Directory, IOContext, RamDirectory};
use ruscene::util::numeric::{
    int_to_sortable_bytes, long_to_sortable_bytes, sortable_bytes_to_double,
    sortable_bytes_to_float,
};

fn add_document(writer: &mut IndexWriter, title: &str, body: &str, tag: Option<&str>) {
    let mut document = Document::new();
    document.add(Field::text("body", body));
    if let Some(tag) = tag {
        document.add(Field::string("tag", tag));
    }
    document.add(Field::stored("title", title));
    writer.add_document(document).unwrap();
}

fn build_index() -> RamDirectory {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(
        &mut writer,
        "First post",
        "the quick brown fox",
        Some("rust"),
    );
    add_document(
        &mut writer,
        "Second post",
        "the lazy dog sleeps",
        Some("rust"),
    );
    add_document(&mut writer, "Third post", "quick quick fox", None);
    writer.commit().unwrap();
    writer.close().unwrap();
    directory
}

#[test]
fn indexes_and_reads_back_documents() {
    let directory = build_index();
    let reader = IndexReader::open(Box::new(directory)).unwrap();

    assert_eq!(reader.num_docs(), 3);
    assert_eq!(reader.num_segments(), 1);

    // Stored fields round-trip verbatim.
    assert_eq!(reader.stored_field(0, "title"), Some("First post"));
    assert_eq!(reader.stored_field(1, "title"), Some("Second post"));
    assert_eq!(reader.stored_field(2, "title"), Some("Third post"));
    assert!(reader.stored_field(0, "missing").is_none());

    // Postings, including the non-tokenized `tag` field.
    assert_eq!(reader.postings("body", "quick").unwrap(), vec![0, 2]);
    assert_eq!(reader.postings("body", "fox").unwrap(), vec![0, 2]);
    assert_eq!(reader.postings("body", "dog").unwrap(), vec![1]);
    assert_eq!(reader.postings("body", "absent").unwrap(), vec![]);
    assert_eq!(reader.postings("tag", "rust").unwrap(), vec![0, 1]);

    // Term frequencies.
    assert_eq!(
        reader.term_frequencies("body", "quick").unwrap(),
        vec![(0, 1), (2, 2)]
    );

    // Norms are the (capped) token count of the indexed field.
    assert_eq!(reader.norms(0, "body"), Some(4));
    assert_eq!(reader.norms(2, "body"), Some(3));
    // `tag` omits norms.
    assert_eq!(reader.norms(0, "tag"), None);
}

#[test]
fn multiple_commits_create_multiple_segments() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    writer.commit().unwrap();

    add_document(&mut writer, "Two", "beta gamma", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 2);
    assert_eq!(reader.num_docs(), 2);

    // Global document ids span both segments.
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![0, 1]);
    assert_eq!(reader.postings("body", "alpha").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "gamma").unwrap(), vec![1]);
    assert_eq!(reader.stored_field(1, "title"), Some("Two"));
}

#[test]
fn empty_index_has_a_commit_and_no_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 0);
    assert_eq!(reader.num_segments(), 0);
}

#[test]
fn force_merge_collapses_segments_preserving_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    writer.commit().unwrap();
    add_document(&mut writer, "Two", "beta gamma", None);
    writer.commit().unwrap();
    add_document(&mut writer, "Three", "gamma delta", None);
    writer.commit().unwrap();

    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
    assert_eq!(reader.num_segments(), 1);
    assert_eq!(reader.num_docs(), 3);
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![0, 1]);
    assert_eq!(reader.postings("body", "delta").unwrap(), vec![2]);
    assert_eq!(reader.stored_field(2, "title"), Some("Three"));
    assert_eq!(reader.norms(0, "body"), Some(2));

    // Only the merged segment and its commit remain.
    let files = directory.list_all().unwrap();
    assert_eq!(
        files
            .iter()
            .filter(|name| name.starts_with("segments_"))
            .count(),
        1
    );
    assert!(files.iter().all(|name| !name.starts_with("_0.")
        && !name.starts_with("_1.")
        && !name.starts_with("_2.")));
}

#[test]
fn force_merge_remaps_field_numbers_by_name() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    // Segment one numbers `body` as 0.
    let mut first = Document::new();
    first.add(Field::text("body", "alpha"));
    writer.add_document(first).unwrap();
    writer.commit().unwrap();

    // Segment two numbers `tag` as 0 and `body` as 1.
    let mut second = Document::new();
    second.add(Field::string("tag", "rust"));
    second.add(Field::text("body", "beta"));
    writer.add_document(second).unwrap();
    writer.commit().unwrap();

    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    assert_eq!(reader.postings("body", "alpha").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![1]);
    assert_eq!(reader.postings("tag", "rust").unwrap(), vec![1]);
}

#[test]
fn delete_documents_hides_matching_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    add_document(&mut writer, "Two", "beta gamma", None);
    add_document(&mut writer, "Three", "gamma delta", None);
    writer.commit().unwrap();

    writer.delete_documents("body", "gamma");
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.max_doc(), 3);
    assert_eq!(reader.num_docs(), 1);
    assert!(!reader.is_deleted(0));
    assert!(reader.is_deleted(1) && reader.is_deleted(2));

    // Deleted documents vanish from postings, stored fields and search.
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "gamma").unwrap(), vec![]);
    assert_eq!(reader.stored_field(1, "title"), None);

    let searcher = IndexSearcher::new(reader);
    assert_eq!(
        searcher.search(&MatchAllDocsQuery, 10).unwrap().doc_ids(),
        vec![0]
    );
    assert_eq!(
        searcher
            .search(&TermQuery::new("body", "beta"), 10)
            .unwrap()
            .doc_ids(),
        vec![0]
    );
}

#[test]
fn delete_all_clears_the_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    add_document(&mut writer, "Two", "beta gamma", None);
    writer.commit().unwrap();

    writer.delete_all();
    writer.commit().unwrap();

    let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
    assert_eq!(reader.num_docs(), 0);
    assert_eq!(reader.num_segments(), 0);

    // Documents added after `delete_all` are committed normally.
    add_document(&mut writer, "Three", "gamma delta", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let reopened = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reopened.num_docs(), 1);
    assert_eq!(reopened.stored_field(0, "title"), Some("Three"));
    assert_eq!(reopened.postings("body", "gamma").unwrap(), vec![0]);
}

#[test]
fn delete_applies_to_uncommitted_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    add_document(&mut writer, "Two", "beta gamma", None);
    writer.delete_documents("body", "alpha");
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 1);
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![1]);
    assert_eq!(reader.stored_field(0, "title"), None);
    assert_eq!(reader.stored_field(1, "title"), Some("Two"));
}

#[test]
fn force_merge_drops_deleted_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    add_document(&mut writer, "Two", "beta gamma", None);
    add_document(&mut writer, "Three", "gamma delta", None);
    writer.commit().unwrap();

    writer.delete_documents("body", "gamma");
    writer.commit().unwrap();
    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    // Deleted documents are compacted away entirely.
    assert_eq!(reader.max_doc(), 1);
    assert_eq!(reader.num_docs(), 1);
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![0]);
    assert_eq!(reader.stored_field(0, "title"), Some("One"));
}

#[test]
fn update_document_replaces_the_previous_version() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    writer.commit().unwrap();

    let mut replacement = Document::new();
    replacement.add(Field::text("body", "alpha gamma"));
    replacement.add(Field::stored("title", "One (updated)"));
    writer.update_document("body", "beta", replacement).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.max_doc(), 2);
    assert_eq!(reader.num_docs(), 1);
    assert!(reader.is_deleted(0));
    assert_eq!(reader.postings("body", "alpha").unwrap(), vec![1]);
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![]);
    assert_eq!(reader.stored_field(1, "title"), Some("One (updated)"));
}

#[test]
fn add_documents_buffers_a_batch() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let terms = ["alpha", "beta", "gamma"];
    let documents = terms.iter().map(|body| {
        let mut document = Document::new();
        document.add(Field::text("body", *body));
        document
    });
    writer.add_documents(documents).unwrap();
    assert_eq!(writer.buffered_documents(), 3);
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 3);
    for (doc, term) in terms.iter().enumerate() {
        assert_eq!(reader.postings("body", term).unwrap(), vec![doc as i32]);
    }
}

#[test]
fn update_documents_replaces_a_group() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "First", "shared alpha", Some("group"));
    add_document(&mut writer, "Second", "shared beta", Some("group"));
    writer.commit().unwrap();

    // Replace both documents tagged `group` with two fresh ones, in one call.
    let replacements = ["one", "two"].iter().map(|title| {
        let mut document = Document::new();
        document.add(Field::string("tag", "group"));
        document.add(Field::stored("title", *title));
        document
    });
    writer
        .update_documents("tag", "group", replacements)
        .unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // The two originals are deleted, the two replacements are live.
    assert_eq!(reader.max_doc(), 4);
    assert_eq!(reader.num_docs(), 2);
    assert!(reader.is_deleted(0));
    assert!(reader.is_deleted(1));
    let mut titles: Vec<&str> = (2..4)
        .map(|doc| reader.stored_field(doc, "title").unwrap())
        .collect();
    titles.sort();
    assert_eq!(titles, vec!["one", "two"]);
}

#[test]
fn delete_documents_only_affects_documents_buffered_before_it() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "Before", "shared alpha", Some("group"));

    // The deletion sees the buffered document...
    writer.delete_documents("tag", "group");
    // ...but not this one, buffered afterwards, even though it matches.
    add_document(&mut writer, "After", "shared beta", Some("group"));

    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.max_doc(), 2);
    assert_eq!(reader.num_docs(), 1);
    assert!(reader.is_deleted(0));
    assert_eq!(reader.stored_field(1, "title"), Some("After"));
}

#[test]
fn term_vectors_are_stored_and_read_back() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut document = Document::new();
    document.add(Field::text_with_vectors("body", "the quick fox fox"));
    document.add(Field::text("title", "ignored"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let vector = reader.term_vector(0, "body").expect("term vector stored");
    assert_eq!(vector.len(), 3);
    let fox = vector
        .terms
        .iter()
        .find(|term| term.term == "fox")
        .expect("fox term");
    assert_eq!(fox.freq, 2);
    assert_eq!(fox.positions, vec![2, 3]);

    // Fields without term vectors have none.
    assert!(reader.term_vector(0, "title").is_none());
}

#[test]
fn force_merge_preserves_term_vectors() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    for (title, body) in [("One", "alpha beta"), ("Two", "beta gamma")] {
        let mut document = Document::new();
        document.add(Field::text_with_vectors("body", body));
        document.add(Field::stored("title", title));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    let first = reader
        .term_vector(0, "body")
        .expect("term vector after merge");
    assert!(first.terms.iter().any(|term| term.term == "alpha"));
    let second = reader
        .term_vector(1, "body")
        .expect("term vector after merge");
    assert!(second.terms.iter().any(|term| term.term == "gamma"));
}

#[test]
fn doc_values_are_stored_and_read_back() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::text("body", "alpha"));
    first.add(Field::numeric("price", 42));
    first.add(Field::sorted("color", "red"));
    first.add(Field::binary("blob", "xyz"));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "beta"));
    second.add(Field::numeric("price", -7));
    second.add(Field::sorted("color", "blue"));
    writer.add_document(second).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.numeric_doc_value(0, "price"), Some(42));
    assert_eq!(reader.numeric_doc_value(1, "price"), Some(-7));
    assert_eq!(reader.sorted_doc_value(0, "color"), Some("red"));
    assert_eq!(reader.sorted_doc_value(1, "color"), Some("blue"));
    assert_eq!(reader.binary_doc_value(0, "blob"), Some(&b"xyz"[..]));
    // The second document has no blob: binary doc values default to empty.
    assert_eq!(reader.binary_doc_value(1, "blob"), Some(&[][..]));

    // Doc values are not part of the inverted index.
    assert_eq!(reader.postings("price", "42").unwrap(), vec![]);
}

#[test]
fn force_merge_preserves_doc_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    for (title, price) in [("One", 10), ("Two", 20)] {
        let mut document = Document::new();
        document.add(Field::text("body", title));
        document.add(Field::stored("title", title));
        document.add(Field::numeric("price", price));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    assert_eq!(reader.numeric_doc_value(0, "price"), Some(10));
    assert_eq!(reader.numeric_doc_value(1, "price"), Some(20));
}

#[test]
fn stop_analyzer_drops_stop_words_when_indexing() {
    use ruscene::analysis::StopAnalyzer;

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::new(StopAnalyzer::english()),
        Box::new(directory.clone()),
    );

    let mut document = Document::new();
    document.add(Field::text("body", "The Quick Brown Fox"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.postings("body", "quick").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "the").unwrap(), vec![]);
    assert_eq!(reader.terms("body"), vec!["brown", "fox", "quick"]);
    assert_eq!(reader.doc_freq("body", "fox"), 1);
    // `seek_ceil` runs off the FST terms dictionary.
    assert_eq!(reader.seek_ceil("body", "e"), Some("fox".to_string()));
    assert_eq!(reader.seek_ceil("body", "quick"), Some("quick".to_string()));
    assert_eq!(reader.seek_ceil("body", "zzz"), None);
}

#[test]
fn merged_postings_enum_matches_the_eager_postings() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for body in ["quick brown fox", "lazy brown dog"] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    let mut document = Document::new();
    document.add(Field::text("body", "brown bear"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 2);

    let expected = reader.postings_detailed("body", "brown").unwrap();
    assert_eq!(
        expected.iter().map(|(doc, _, _)| *doc).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );

    let mut cursor = reader.postings_enum("body", "brown").unwrap().unwrap();
    let mut streamed = Vec::new();
    while let Some(doc) = cursor.next_doc().unwrap() {
        let freq = cursor.freq();
        let mut positions = Vec::new();
        while let Some(position) = cursor.next_position().unwrap() {
            positions.push(position);
        }
        streamed.push((doc, freq, positions));
    }
    assert_eq!(streamed, expected);

    assert!(reader.postings_enum("body", "missing").unwrap().is_none());
}

#[test]
fn open_mode_create_replaces_an_existing_index() {
    let directory = RamDirectory::new();
    {
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        let mut document = Document::new();
        document.add(Field::text("body", "hello world"));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
        writer.close().unwrap();
    }
    {
        let mut writer = IndexWriter::create(
            IndexWriterConfig::default().with_open_mode(OpenMode::Create),
            Box::new(directory.clone()),
        )
        .unwrap();
        // Commit the empty index the writer now holds.
        writer.commit().unwrap();
        writer.close().unwrap();
    }

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 0);
    assert!(reader.terms("body").is_empty());
}

#[test]
fn open_mode_append_requires_an_existing_index() {
    let directory = RamDirectory::new();
    let result = IndexWriter::create(
        IndexWriterConfig::default().with_open_mode(OpenMode::Append),
        Box::new(directory.clone()),
    );
    assert!(result.is_err());

    // The failed create must have released the write lock.
    let writer = IndexWriter::create(
        IndexWriterConfig::default().with_open_mode(OpenMode::CreateOrAppend),
        Box::new(directory.clone()),
    );
    assert!(writer.is_ok());
}

#[test]
fn multi_valued_doc_values_round_trip() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::text("body", "alpha"));
    first.add(Field::sorted_set("tag", "red"));
    first.add(Field::sorted_set("tag", "green"));
    first.add(Field::sorted_set("tag", "red"));
    first.add(Field::sorted_numeric("score", 5));
    first.add(Field::sorted_numeric("score", 1));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "beta"));
    writer.add_document(second).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // Duplicates collapse and values come back sorted.
    assert_eq!(reader.sorted_set_doc_values(0, "tag"), vec!["green", "red"]);
    assert_eq!(reader.sorted_numeric_doc_values(0, "score"), vec![1, 5]);
    // The second document has no values.
    assert!(reader.sorted_set_doc_values(1, "tag").is_empty());
    assert!(reader.sorted_numeric_doc_values(1, "score").is_empty());
}

#[test]
fn rollback_discards_buffered_changes() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha", None);
    writer.commit().unwrap();

    add_document(&mut writer, "Two", "beta", None);
    writer.delete_documents("body", "alpha");
    assert!(writer.has_pending_changes());

    writer.rollback();
    assert!(!writer.has_pending_changes());
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 1);
    assert_eq!(reader.postings("body", "alpha").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "beta").unwrap(), vec![]);
}

#[test]
fn reader_reopen_sees_new_commits() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha", None);
    writer.commit().unwrap();

    let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
    assert_eq!(reader.num_docs(), 1);
    let generation = reader.generation();

    add_document(&mut writer, "Two", "beta", None);
    writer.commit().unwrap();

    let reopened = reader.reopen().unwrap();
    assert_eq!(reopened.num_docs(), 2);
    assert!(reopened.generation() > generation);
    assert!(!reopened.has_deletions());
    // The original reader stays pinned to its commit.
    assert_eq!(reader.num_docs(), 1);

    writer.close().unwrap();
}

#[test]
fn corruption_is_detected_when_opening() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    // Flip a byte inside the stored fields body, leaving the footer intact.
    let name = "_0.fdt";
    let length = directory.file_length(name).unwrap();
    let mut bytes = vec![0u8; length as usize];
    {
        let mut input = directory.open_input(name, IOContext::DEFAULT).unwrap();
        input.read_bytes(&mut bytes).unwrap();
    }
    let last = bytes.len() - 1;
    bytes[last - 20] ^= 0xFF;
    {
        let mut output = directory.create_output(name, IOContext::DEFAULT).unwrap();
        output.write_bytes(&bytes).unwrap();
        output.close().unwrap();
    }

    assert!(IndexReader::open(Box::new(directory)).is_err());
}

#[test]
fn per_field_analyzer_applies_by_field() {
    use ruscene::analysis::{KeywordAnalyzer, PerFieldAnalyzerWrapper, StandardAnalyzer};

    let analyzer = PerFieldAnalyzerWrapper::new(Box::new(StandardAnalyzer::new()))
        .with_field("name", Box::new(KeywordAnalyzer::new()));
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(analyzer)),
        Box::new(directory.clone()),
    );

    let mut document = Document::new();
    document.add(Field::text("name", "Alice Smith"));
    document.add(Field::text("body", "The Quick Fox"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // The keyword-analyzed field keeps its case and spacing.
    assert_eq!(reader.postings("name", "Alice Smith").unwrap(), vec![0]);
    assert_eq!(reader.postings("name", "alice").unwrap(), vec![]);
    // The standard-analyzed field is lowercased and split.
    assert_eq!(reader.postings("body", "quick").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "The Quick Fox").unwrap(), vec![]);
}

#[test]
fn english_analyzer_stems_at_index_time() {
    use ruscene::analysis::EnglishAnalyzer;

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(EnglishAnalyzer::new())),
        Box::new(directory.clone()),
    );

    let mut document = Document::new();
    document.add(Field::text("body", "The dogs were running quickly"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // Stop words are gone and inflections are stemmed to a common root.
    assert_eq!(reader.postings("body", "dog").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "run").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "the").unwrap(), vec![]);
    assert_eq!(reader.postings("body", "dogs").unwrap(), vec![]);

    let searcher = IndexSearcher::new(reader);
    assert_eq!(
        searcher
            .search(&TermQuery::new("body", "run"), 10)
            .unwrap()
            .total_hits,
        1
    );
}

#[test]
fn classic_analyzer_splits_classic_tokens_at_index_time() {
    use ruscene::analysis::ClassicAnalyzer;

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(ClassicAnalyzer::new())),
        Box::new(directory.clone()),
    );

    let mut document = Document::new();
    document.add(Field::text(
        "body",
        "The U.S.A. is AT&T's home; v3.14 shipped.",
    ));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // `U.S.A.` is an acronym: lowercased and stripped of its dots.
    assert_eq!(reader.postings("body", "usa").unwrap(), vec![0]);
    // `AT&T` stays one company token; the possessive splits off.
    assert_eq!(reader.postings("body", "at&t").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "home").unwrap(), vec![0]);
    // `v3.14` is a single number token.
    assert_eq!(reader.postings("body", "v3.14").unwrap(), vec![0]);
    // "The" and "is" are English stop words.
    assert_eq!(reader.postings("body", "the").unwrap(), vec![]);
    assert_eq!(reader.postings("body", "is").unwrap(), vec![]);
}

#[test]
fn synonyms_are_indexed_at_the_same_position() {
    use ruscene::analysis::{FilteringAnalyzer, StandardAnalyzer, SynonymFilter};

    let analyzer = FilteringAnalyzer::new(
        Box::new(StandardAnalyzer::new()),
        Box::new(SynonymFilter::new([("tv", vec!["television"])])),
    );
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(analyzer)),
        Box::new(directory.clone()),
    );
    let mut document = Document::new();
    document.add(Field::text("body", "a tv show"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // Both the original and its synonym are indexed.
    assert_eq!(reader.postings("body", "tv").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "television").unwrap(), vec![0]);

    // Searching the synonym finds the document.
    let searcher = IndexSearcher::new(reader);
    assert_eq!(
        searcher
            .search(&TermQuery::new("body", "television"), 10)
            .unwrap()
            .total_hits,
        1
    );
}

#[test]
fn char_filtering_analyzer_strips_markup() {
    use ruscene::analysis::{CharFilteringAnalyzer, HTMLStripCharFilter, StandardAnalyzer};

    let analyzer = CharFilteringAnalyzer::new(
        Box::new(StandardAnalyzer::new()),
        vec![Box::new(HTMLStripCharFilter::new())],
    );
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::with_boxed_analyzer(Box::new(analyzer)),
        Box::new(directory.clone()),
    );
    let mut document = Document::new();
    document.add(Field::text("body", "<p>Hello <b>World</b></p>"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.postings("body", "hello").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "world").unwrap(), vec![0]);
    // Tag names never become terms.
    assert_eq!(reader.postings("body", "b").unwrap(), vec![]);
}

#[test]
fn compound_files_are_read_transparently() {
    use ruscene::codecs::{compound_entries_file_name, write_compound_file};
    use ruscene::index::read_latest;

    let directory = RamDirectory::new();
    {
        let mut writer =
            IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
        add_document(&mut writer, "One", "quick brown fox", None);
        add_document(&mut writer, "Two", "lazy dog", None);
        writer.commit().unwrap();
        writer.close().unwrap();
    }

    // Bundle every segment's files into a compound and drop the originals. The
    // segment info and any live docs stay outside the compound, as in Lucene.
    let infos = read_latest(&directory).unwrap().unwrap();
    assert!(!infos.segments().is_empty());
    for info in infos.segments() {
        let files: Vec<String> = info
            .files()
            .iter()
            .filter(|file| {
                directory.file_exists(file) && !file.ends_with(".si") && !file.ends_with(".liv")
            })
            .cloned()
            .collect();
        write_compound_file(&directory, info.name(), info.id(), "", &files).unwrap();
        for file in &files {
            directory.delete_file(file).unwrap();
        }
        assert!(directory.file_exists(&compound_entries_file_name(info.name())));
    }

    // The reader transparently serves the compound segments.
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 2);
    assert_eq!(reader.postings("body", "fox").unwrap(), vec![0]);
    let searcher = IndexSearcher::new(reader);
    assert_eq!(
        searcher
            .search(&TermQuery::new("body", "dog"), 10)
            .unwrap()
            .total_hits,
        1
    );
}

#[test]
fn writer_can_pack_segments_into_compound_files() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(
        IndexWriterConfig::default().with_use_compound_file(true),
        Box::new(directory.clone()),
    );
    add_document(&mut writer, "One", "quick brown fox", None);
    add_document(&mut writer, "Two", "lazy dog", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    // The per-field files were packed away; only the compound pair remains.
    let files = directory.list_all().unwrap();
    assert!(files.iter().any(|file| file.ends_with(".cfs")));
    assert!(files.iter().any(|file| file.ends_with(".cfe")));
    assert!(!files.iter().any(|file| file.ends_with(".doc")));
    assert!(!files.iter().any(|file| file.ends_with(".fdt")));

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 2);
    assert_eq!(reader.postings("body", "fox").unwrap(), vec![0]);
    let searcher = IndexSearcher::new(reader);
    assert_eq!(
        searcher
            .search(&TermQuery::new("body", "fox"), 10)
            .unwrap()
            .total_hits,
        1
    );
}

#[test]
fn commit_writes_lucene_postings_and_terms_files() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "quick brown fox", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let files = directory.list_all().unwrap();
    for extension in [".doc", ".pos", ".psm", ".tim", ".tip", ".tmd"] {
        assert!(
            files.iter().any(|name| name.ends_with(extension)),
            "missing {extension} among {files:?}"
        );
    }
    // The ruscene-native postings file is gone.
    assert!(!files.iter().any(|name| name.ends_with(".pst")));

    // And the segment reads back through the new formats.
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.postings("body", "fox").unwrap(), vec![0]);
    assert_eq!(reader.terms("body"), vec!["brown", "fox", "quick"]);
    assert_eq!(reader.doc_freq("body", "fox"), 1);
    assert_eq!(reader.total_term_freq("body", "fox"), 1);
    assert_eq!(
        reader.postings_detailed("body", "fox").unwrap(),
        vec![(0, 1, vec![2])]
    );
}

#[test]
fn compressible_terms_round_trip_through_the_pipeline() {
    // Terms with a shared prefix and long, repetitive suffixes make the
    // block-tree writer compress its suffix blocks (LZ4 / LowercaseAscii); a
    // segment written this way must still read back term-for-term.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for i in 0..400 {
        let mut document = Document::new();
        document.add(Field::string("word", format!("prefix_{i:08}_suffix")));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 400);
    assert_eq!(reader.doc_freq("word", "prefix_00000123_suffix"), 1);
    assert_eq!(
        reader.postings("word", "prefix_00000123_suffix").unwrap(),
        vec![123]
    );
    assert_eq!(reader.terms("word").len(), 400);
}

#[test]
fn commit_user_data_round_trips_across_commits_and_merges() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    writer.put_commit_data("author", "vitor");
    writer.put_commit_data("version", "1");
    add_document(&mut writer, "Doc A", "the quick brown fox", None);
    writer.commit().unwrap();

    // Data survives reading and a later commit.
    writer.put_commit_data("version", "2");
    add_document(&mut writer, "Doc B", "the lazy dog", None);
    writer.commit().unwrap();

    let reader = IndexReader::open(Box::new(directory.clone())).unwrap();
    assert_eq!(
        reader.user_data().get("author").map(String::as_str),
        Some("vitor")
    );
    assert_eq!(
        reader.user_data().get("version").map(String::as_str),
        Some("2")
    );
    drop(reader);

    // A force-merge keeps the user data attached to the new commit.
    writer.force_merge().unwrap();
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 2);
    assert_eq!(
        reader.user_data().get("author").map(String::as_str),
        Some("vitor")
    );
    assert_eq!(
        reader.user_data().get("version").map(String::as_str),
        Some("2")
    );
}

#[test]
fn old_commits_are_pruned_by_the_default_policy() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    for index in 0..3 {
        add_document(
            &mut writer,
            &format!("Doc {index}"),
            "quick brown fox",
            None,
        );
        writer.commit().unwrap();
    }

    let files = directory.list_all().unwrap();
    let commits = files
        .iter()
        .filter(|name| name.starts_with("segments_"))
        .count();
    assert_eq!(commits, 1);

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 3);
}

#[test]
fn merge_policy_triggers_automatic_merges_on_commit() {
    use ruscene::index::TieredMergePolicy;

    let directory = RamDirectory::new();
    let config = IndexWriterConfig::default().with_merge_policy(TieredMergePolicy::new(2));
    let mut writer = IndexWriter::new(config, Box::new(directory.clone()));

    // The first two commits leave two segments; the third tips the budget.
    add_document(&mut writer, "Doc 0", "quick brown fox", None);
    writer.commit().unwrap();
    assert_eq!(
        IndexReader::open(Box::new(directory.clone()))
            .unwrap()
            .num_segments(),
        1
    );

    add_document(&mut writer, "Doc 1", "lazy dog", None);
    writer.commit().unwrap();
    assert_eq!(
        IndexReader::open(Box::new(directory.clone()))
            .unwrap()
            .num_segments(),
        2
    );

    add_document(&mut writer, "Doc 2", "slow brown bear", None);
    writer.commit().unwrap();

    // The policy merged everything into a single segment without losing docs.
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    assert_eq!(reader.num_docs(), 3);
    assert_eq!(reader.postings("body", "fox").unwrap(), vec![0]);
    assert_eq!(reader.postings("body", "brown").unwrap(), vec![0, 2]);
}

#[test]
fn writer_create_takes_an_exclusive_lock() {
    let directory = RamDirectory::new();
    let mut writer =
        IndexWriter::create(IndexWriterConfig::default(), Box::new(directory.clone())).unwrap();
    add_document(&mut writer, "Doc", "quick brown fox", None);
    writer.commit().unwrap();

    // A second writer cannot take the lock while the first still holds it.
    assert!(
        IndexWriter::create(IndexWriterConfig::default(), Box::new(directory.clone())).is_err()
    );

    // Closing the first writer releases the lock.
    writer.close().unwrap();
    let mut second =
        IndexWriter::create(IndexWriterConfig::default(), Box::new(directory.clone())).unwrap();
    add_document(&mut second, "Doc 2", "lazy dog", None);
    second.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 2);
}

#[test]
fn merged_postings_enum_skips_deleted_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Segment 0 holds docs 0 and 1; segment 1 holds doc 2.
    for body in ["brown fox", "brown dog"] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    let mut document = Document::new();
    document.add(Field::text("body", "brown bear"));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();

    // Delete doc 1 (the "brown dog" in segment 0) by its unique term.
    writer.delete_documents("body", "dog");
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 2);
    assert_eq!(reader.num_docs(), 2);

    let expected = reader.postings_detailed("body", "brown").unwrap();
    assert_eq!(
        expected.iter().map(|(doc, _, _)| *doc).collect::<Vec<_>>(),
        vec![0, 2]
    );

    let mut cursor = reader.postings_enum("body", "brown").unwrap().unwrap();
    let mut streamed = Vec::new();
    while let Some(doc) = cursor.next_doc().unwrap() {
        let freq = cursor.freq();
        let mut positions = Vec::new();
        while let Some(position) = cursor.next_position().unwrap() {
            positions.push(position);
        }
        streamed.push((doc, freq, positions));
    }
    assert_eq!(streamed, expected);
}

#[test]
fn merged_postings_enum_advance_matches_the_scan() {
    // Two segments of a doc-only field, so the merged cursor advances through
    // the lazy, skip-list-backed decoder, with deletions skipped in between.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for segment in 0..2 {
        for i in 0..400 {
            let mut document = Document::new();
            document.add(Field::string("tag", "common"));
            document.add(Field::string("uid", format!("s{segment}_{i:04}")));
            writer.add_document(document).unwrap();
        }
        writer.commit().unwrap();
    }
    for i in (0..400).step_by(97) {
        writer.delete_documents("uid", &format!("s0_{i:04}"));
        writer.delete_documents("uid", &format!("s1_{i:04}"));
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let expected: Vec<i32> = reader
        .term_frequencies("tag", "common")
        .unwrap()
        .into_iter()
        .map(|(doc, _)| doc)
        .collect();
    assert!(expected.len() < 800, "some documents should be deleted");

    // A straight scan visits every live document.
    let mut cursor = reader.postings_enum("tag", "common").unwrap().unwrap();
    let mut streamed = Vec::new();
    while let Some(doc) = cursor.next_doc().unwrap() {
        streamed.push(doc);
    }
    assert_eq!(streamed, expected);

    // Advancing to each document in turn, plus past the end.
    let mut cursor = reader.postings_enum("tag", "common").unwrap().unwrap();
    for &doc in &expected {
        assert_eq!(cursor.advance(doc).unwrap(), Some(doc));
    }
    assert_eq!(cursor.advance(1_000_000).unwrap(), None);

    // A fresh cursor can jump straight to a later document.
    let mut cursor = reader.postings_enum("tag", "common").unwrap().unwrap();
    let mid = expected[expected.len() / 2];
    assert_eq!(cursor.advance(mid).unwrap(), Some(mid));

    // Interleaving `advance` with `next_doc` stays in sync.
    let mut cursor = reader.postings_enum("tag", "common").unwrap().unwrap();
    let mut visited = Vec::new();
    for (i, &doc) in expected.iter().enumerate() {
        let got = if i % 3 == 0 {
            cursor.next_doc().unwrap()
        } else {
            cursor.advance(doc).unwrap()
        };
        visited.push(got.unwrap());
    }
    assert_eq!(visited, expected);
}

#[test]
fn points_round_trip_through_the_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [10i32, -5, 100, 42, 7] {
        let mut document = Document::new();
        document.add(Field::text("body", "doc"));
        document.add(Field::int_point("age", value));
        writer.add_document(document).unwrap();
    }
    // A long points field alongside the int one.
    let mut document = Document::new();
    document.add(Field::long_point("stamp", 1_700_000_000_000i64));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let config = reader.points_config("age").unwrap();
    assert_eq!((config.num_dims, config.bytes_per_dim), (1, 4));
    let long_config = reader.points_config("stamp").unwrap();
    assert_eq!((long_config.num_dims, long_config.bytes_per_dim), (1, 8));

    // Docs 0, 1, 3 and 4 hold values 10, -5, 42 and 7 — all inside [-5, 42].
    let min = int_to_sortable_bytes(-5);
    let max = int_to_sortable_bytes(42);
    let mut docs = Vec::new();
    reader.points_intersect("age", &min, &max, &mut |doc, _| {
        docs.push(doc);
        true
    });
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 1, 3, 4]);

    // The full point set enumerates in document order.
    let all = reader.points("age");
    assert_eq!(
        all.iter().map(|(doc, _)| *doc).collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 4]
    );

    // The long field round-trips too.
    let all_stamps = reader.points("stamp");
    assert_eq!(all_stamps.len(), 1);
    assert_eq!(
        all_stamps[0].1,
        long_to_sortable_bytes(1_700_000_000_000i64).to_vec()
    );

    // A field with no points index yields nothing.
    assert!(reader.points("missing").is_empty());
    assert!(reader.points_config("missing").is_none());
}

#[test]
fn multi_dimensional_points_round_trip_through_the_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let locations = [(0.0, 0.0), (45.5, 90.25), (-33.0, 151.0), (89.0, -179.0)];
    for (latitude, longitude) in locations {
        let mut document = Document::new();
        document.add(Field::text("body", "doc"));
        document.add(Field::lat_lon_point("location", latitude, longitude).unwrap());
        writer.add_document(document).unwrap();
    }
    // A cartesian point field, which happens to share the same shape.
    let mut document = Document::new();
    document.add(Field::xy_point("place", 1.5, -2.25).unwrap());
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let config = reader.points_config("location").unwrap();
    assert_eq!((config.num_dims, config.bytes_per_dim), (2, 4));

    // Every point is present, and the packed value is the encoded pair.
    let all = reader.points("location");
    assert_eq!(all.len(), locations.len());
    for ((latitude, longitude), (_, packed)) in locations.iter().zip(&all) {
        let mut expected = Vec::new();
        expected.extend_from_slice(&int_to_sortable_bytes(
            ruscene::geo::encode_latitude(*latitude).unwrap(),
        ));
        expected.extend_from_slice(&int_to_sortable_bytes(
            ruscene::geo::encode_longitude(*longitude).unwrap(),
        ));
        assert_eq!(*packed, expected);
    }

    // A box over both dimensions picks out just the inside points.
    let min = {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&int_to_sortable_bytes(
            ruscene::geo::encode_latitude(40.0).unwrap(),
        ));
        bytes.extend_from_slice(&int_to_sortable_bytes(
            ruscene::geo::encode_longitude(80.0).unwrap(),
        ));
        bytes
    };
    let max = {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&int_to_sortable_bytes(
            ruscene::geo::encode_latitude(50.0).unwrap(),
        ));
        bytes.extend_from_slice(&int_to_sortable_bytes(
            ruscene::geo::encode_longitude(100.0).unwrap(),
        ));
        bytes
    };
    let mut docs = Vec::new();
    reader.points_intersect("location", &min, &max, &mut |doc, _| {
        docs.push(doc);
        true
    });
    assert_eq!(docs, vec![1]);

    // The cartesian field indexed alongside it.
    assert_eq!(reader.points_config("place").unwrap().num_dims, 2);
    assert_eq!(reader.points("place").len(), 1);
}

#[test]
fn shape_fields_round_trip_through_the_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for fields in [
        ruscene::document::lat_lon_shape::point_indexable_fields("shape", 45.0, 90.0).unwrap(),
        ruscene::document::xy_shape::point_indexable_fields("shape", 1.0, 2.0).unwrap(),
    ] {
        let mut document = Document::new();
        document.add(Field::text("body", "shape"));
        for field in fields {
            document.add(field);
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let config = reader.points_config("shape").unwrap();
    assert_eq!((config.num_dims, config.bytes_per_dim), (7, 4));
    assert_eq!(reader.points("shape").len(), 2);
}

#[test]
fn float_points_round_trip_through_the_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let values = [-2.5f32, 0.0, 1.5, 3.5];
    for value in values {
        let mut document = Document::new();
        document.add(Field::float_point("score", value));
        writer.add_document(document).unwrap();
    }
    // A double points field alongside, to exercise the 8-byte float path.
    let mut double_document = Document::new();
    double_document.add(Field::double_point("ratio", 0.125));
    writer.add_document(double_document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let config = reader.points_config("score").unwrap();
    assert_eq!((config.num_dims, config.bytes_per_dim), (1, 4));

    // The packed bytes decode back to the exact float, in document order.
    let points = reader.points("score");
    assert_eq!(points.len(), 4);
    for (doc, packed) in &points {
        assert_eq!(sortable_bytes_to_float(packed), values[*doc as usize]);
    }

    let ratio = reader.points("ratio");
    assert_eq!(ratio.len(), 1);
    assert_eq!(sortable_bytes_to_double(&ratio[0].1), 0.125);
}

#[test]
fn points_survive_a_merge() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [3i32, 1, 4] {
        let mut document = Document::new();
        document.add(Field::int_point("age", value));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    for value in [1i32, 5, 9] {
        let mut document = Document::new();
        document.add(Field::int_point("age", value));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();

    {
        let before = IndexReader::open(Box::new(directory.clone())).unwrap();
        assert_eq!(before.num_segments(), 2);
    }

    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    assert_eq!(reader.num_docs(), 6);

    // Values in [1, 4] after the merge: 3, 1, 4 from the first segment and the
    // 1 from the second.
    let min = int_to_sortable_bytes(1);
    let max = int_to_sortable_bytes(4);
    let mut docs = Vec::new();
    reader.points_intersect("age", &min, &max, &mut |doc, _| {
        docs.push(doc);
        true
    });
    assert_eq!(docs.len(), 4);
}

/// Reads a codec file's payload bytes, stripping the header and CRC footer.
fn read_codec_payload(directory: &RamDirectory, name: &str) -> Vec<u8> {
    let mut input = directory.open_input(name, IOContext::DEFAULT).unwrap();
    read_index_header(&mut *input).unwrap();
    let remaining = input.length() - input.file_pointer() - FOOTER_LENGTH;
    let mut payload = vec![0u8; remaining as usize];
    input.read_bytes(&mut payload).unwrap();
    read_footer(&mut *input).unwrap();
    payload
}

#[test]
fn writes_and_reads_back_vector_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::vector(
        "embedding",
        &[1.0, 2.0, 3.0],
        VectorSimilarityFunction::Cosine,
    ));
    first.add(Field::stored("title", "One"));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::vector(
        "embedding",
        &[-1.5, 0.0, 4.25],
        VectorSimilarityFunction::Cosine,
    ));
    second.add(Field::stored("title", "Two"));
    writer.add_document(second).unwrap();

    writer.commit().unwrap();
    writer.close().unwrap();

    // The flat vector values files are written alongside the segment.
    let files = directory.list_all().unwrap();
    let vec_file = files
        .iter()
        .find(|name| name.ends_with(".vec"))
        .expect("a .vec file was written")
        .clone();
    let vem_file = files
        .iter()
        .find(|name| name.ends_with(".vem"))
        .expect("a .vem file was written")
        .clone();

    let vec_payload = read_codec_payload(&directory, &vec_file);
    let vem_payload = read_codec_payload(&directory, &vem_file);
    let reader = VectorValuesReader::open(&vem_payload, &vec_payload).unwrap();

    let field_number = reader.field_numbers()[0];
    assert_eq!(reader.dims(field_number), Some(3));
    assert_eq!(
        reader.similarity(field_number),
        Some(VectorSimilarityFunction::Cosine)
    );
    assert_eq!(reader.vector(field_number, 0), Some(vec![1.0, 2.0, 3.0]));
    assert_eq!(reader.vector(field_number, 1), Some(vec![-1.5, 0.0, 4.25]));
    assert_eq!(reader.vector(field_number, 2), None);
}

#[test]
fn byte_vector_values_round_trip_and_survive_a_merge() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    // Two commits so a merge has something to combine; the byte samples include
    // the extreme values a signed byte can take.
    for vector in [[-128i8, 0, 127], [1, -2, 3]] {
        let mut document = Document::new();
        document.add(Field::byte_vector(
            "v",
            &vector,
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    assert_eq!(
        IndexReader::open(Box::new(directory.clone()))
            .unwrap()
            .num_segments(),
        2
    );

    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    // The reader hands byte samples back as the exact integer they encode.
    let values = reader.vector_values("v").expect("a vector field");
    assert_eq!(values[0], Some(vec![-128.0, 0.0, 127.0]));
    assert_eq!(values[1], Some(vec![1.0, -2.0, 3.0]));
}

#[test]
fn float16_vector_values_round_trip_and_survive_a_merge() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    // Two commits so a merge has something to combine. The first vector is
    // exactly representable in a half; the second is not, so widening it back
    // must give the nearest half value rather than the original `f32`.
    for vector in [[1.0f32, -2.5, 0.125], [0.1, 2049.0, -3.0]] {
        let mut document = Document::new();
        document.add(Field::float16_vector(
            "v",
            &vector,
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
        writer.commit().unwrap();
    }
    assert_eq!(
        IndexReader::open(Box::new(directory.clone()))
            .unwrap()
            .num_segments(),
        2
    );

    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    // The reader hands half samples back widened to `f32`.
    let values = reader.vector_values("v").expect("a vector field");
    assert_eq!(values[0], Some(vec![1.0, -2.5, 0.125]));
    let second = values[1].clone().expect("a vector");
    // `0.1` is not a half; its two-byte encoding widens to the nearest half.
    assert!((second[0] - 0.1).abs() < 0.0001);
    assert_ne!(f32::to_bits(second[0]), f32::to_bits(0.1));
    // 2049 rounds to the even neighbour 2048.
    assert_eq!(second[1], 2048.0);
    assert_eq!(second[2], -3.0);
}

#[test]
fn vector_values_round_trip_through_the_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::vector(
        "embedding",
        &[1.0, 2.0, 3.0],
        VectorSimilarityFunction::DotProduct,
    ));
    writer.add_document(first).unwrap();

    // A document with no vector for the field leaves a gap.
    let mut second = Document::new();
    second.add(Field::text("body", "no vector here"));
    writer.add_document(second).unwrap();

    let mut third = Document::new();
    third.add(Field::vector(
        "embedding",
        &[-4.0, 0.5, 8.0],
        VectorSimilarityFunction::DotProduct,
    ));
    writer.add_document(third).unwrap();

    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_docs(), 3);

    // The field is registered in the field infos as a vector field.
    let info = reader
        .field_info("embedding")
        .expect("vector field is registered");
    assert_eq!(info.vector_dimensions(), Some(3));
    assert_eq!(
        info.vector_similarity(),
        Some(VectorSimilarityFunction::DotProduct)
    );

    let values = reader
        .vector_values("embedding")
        .expect("embedding is a vector field");
    assert_eq!(values.len(), 3);
    assert_eq!(values[0], Some(vec![1.0, 2.0, 3.0]));
    assert_eq!(values[1], None);
    assert_eq!(values[2], Some(vec![-4.0, 0.5, 8.0]));

    // Non-vector and unknown fields yield no vector values.
    assert_eq!(reader.vector_values("body"), None);
    assert_eq!(reader.vector_values("missing"), None);
}

#[test]
fn vector_values_survive_a_merge() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [1.0f32, 2.0] {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value, value + 1.0],
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    for value in [3.0f32, 4.0] {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value, value + 1.0],
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();

    writer.force_merge().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 1);
    assert_eq!(reader.num_docs(), 4);
    let values = reader.vector_values("v").unwrap();
    assert_eq!(values[0], Some(vec![1.0, 2.0]));
    assert_eq!(values[1], Some(vec![2.0, 3.0]));
    assert_eq!(values[2], Some(vec![3.0, 4.0]));
    assert_eq!(values[3], Some(vec![4.0, 5.0]));
}

#[test]
fn hnsw_graph_is_written_and_survives_a_merge() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Doc 1 has no vector, so the graph only covers docs 0 and 2.
    let mut first = Document::new();
    first.add(Field::vector(
        "v",
        &[1.0, 0.0, 0.0],
        VectorSimilarityFunction::Cosine,
    ));
    writer.add_document(first).unwrap();
    let mut second = Document::new();
    second.add(Field::stored("title", "no vector"));
    writer.add_document(second).unwrap();
    let mut third = Document::new();
    third.add(Field::vector(
        "v",
        &[0.0, 1.0, 0.0],
        VectorSimilarityFunction::Cosine,
    ));
    writer.add_document(third).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let files = directory.list_all().unwrap();
    let vex_file = files
        .iter()
        .find(|name| name.ends_with(".vex"))
        .expect("a .vex file was written")
        .clone();
    let payload = read_codec_payload(&directory, &vex_file);
    let graph = VectorIndexReader::open(&payload).unwrap();

    let field_number = graph.field_numbers()[0];
    assert_eq!(graph.dims(field_number), Some(3));
    assert_eq!(
        graph.similarity(field_number),
        Some(VectorSimilarityFunction::Cosine)
    );
    assert_eq!(graph.docs(field_number), Some(vec![0, 2]));
    let entry = graph.entry_point(field_number).unwrap();
    assert!(entry == 0 || entry == 2);
    for doc in [0, 2] {
        assert!(graph.level(field_number, doc).is_some());
    }

    // A forced merge rebuilds the graph over the merged vectors.
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    writer.force_merge().unwrap();
    writer.close().unwrap();
    let files = directory.list_all().unwrap();
    let vex_file = files
        .iter()
        .find(|name| name.ends_with(".vex"))
        .expect("the merged segment has a .vex file")
        .clone();
    let payload = read_codec_payload(&directory, &vex_file);
    let graph = VectorIndexReader::open(&payload).unwrap();
    let field_number = graph.field_numbers()[0];
    assert_eq!(graph.node_count(field_number), Some(2));
    assert_eq!(graph.docs(field_number), Some(vec![0, 2]));
}

#[test]
fn add_index_merges_another_index() {
    // Two independent source indexes.
    let source_a = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(source_a.clone()));
    add_document(&mut writer, "Alpha", "the quick brown fox", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let source_b = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(source_b.clone()));
    add_document(&mut writer, "Beta", "the lazy dog", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    // Merge both sources into a fresh index, alongside a local document.
    let target = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(target.clone()));
    writer.add_index(&source_a).unwrap();
    writer.add_index(&source_b).unwrap();
    assert!(writer.has_pending_changes());
    add_document(&mut writer, "Gamma", "quick fox", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(target)).unwrap());
    assert_eq!(searcher.reader().num_docs(), 3);

    // Stored fields survive, and a term query reaches the merged documents.
    let mut titles: Vec<String> = (0..3)
        .map(|doc| {
            searcher
                .reader()
                .stored_field(doc, "title")
                .unwrap()
                .to_string()
        })
        .collect();
    titles.sort();
    assert_eq!(titles, vec!["Alpha", "Beta", "Gamma"]);

    let mut hits: Vec<String> = searcher
        .search(&TermQuery::new("body", "fox"), 10)
        .unwrap()
        .score_docs
        .iter()
        .map(|hit| {
            searcher
                .reader()
                .stored_field(hit.doc, "title")
                .unwrap()
                .to_string()
        })
        .collect();
    hits.sort();
    assert_eq!(hits, vec!["Alpha", "Gamma"]);
}

#[test]
fn add_index_drops_deleted_source_documents() {
    let source = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(source.clone()));
    add_document(&mut writer, "Keep", "keep me", Some("keep"));
    add_document(&mut writer, "Drop", "drop me", Some("drop"));
    writer.delete_documents("tag", "drop");
    writer.commit().unwrap();
    writer.close().unwrap();

    let target = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(target.clone()));
    writer.add_index(&source).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(target)).unwrap();
    assert_eq!(reader.num_docs(), 1);
    assert_eq!(reader.stored_field(0, "title"), Some("Keep"));
}

#[test]
fn add_indexes_merges_a_slice_in_order() {
    let source_a = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(source_a.clone()));
    add_document(&mut writer, "One", "first document", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let source_b = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(source_b.clone()));
    add_document(&mut writer, "Two", "second document", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let target = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(target.clone()));
    let sources: [&dyn Directory; 2] = [&source_a, &source_b];
    writer.add_indexes(&sources).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(target)).unwrap());
    let mut titles: Vec<String> = searcher
        .search(&MatchAllDocsQuery, 10)
        .unwrap()
        .score_docs
        .iter()
        .map(|hit| {
            searcher
                .reader()
                .stored_field(hit.doc, "title")
                .unwrap()
                .to_string()
        })
        .collect();
    titles.sort();
    assert_eq!(titles, vec!["One", "Two"]);
}

#[test]
fn add_empty_index_is_a_no_op() {
    let empty = RamDirectory::new();
    let target = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(target.clone()));
    writer.add_index(&empty).unwrap();
    assert!(!writer.has_pending_changes());

    add_document(&mut writer, "Only", "the only document", None);
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(target)).unwrap();
    assert_eq!(reader.num_docs(), 1);
    assert_eq!(reader.stored_field(0, "title"), Some("Only"));
}

#[test]
fn one_field_name_can_carry_several_aspects() {
    // Lucene lets a single field name hold more than one aspect: a
    // `LatLonPoint` and a `LatLonDocValuesField`, for instance, share a name
    // and one `FieldInfo`. Each field's schema merges into the record.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let mut document = Document::new();
    document.add(Field::int_point("value", 7));
    document.add(Field::numeric("value", 42));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    // Both aspects survived: the numeric doc value is readable and the points
    // field still carries its configuration.
    assert_eq!(reader.numeric_doc_value(0, "value"), Some(42));
    assert_eq!(
        reader.points_config("value").map(|config| config.num_dims),
        Some(1)
    );
}

#[test]
fn conflicting_doc_values_types_for_one_name_are_rejected() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let mut document = Document::new();
    document.add(Field::numeric("value", 1));
    document.add(Field::sorted("value", "one"));
    // A field cannot be numeric and sorted doc values at once.
    assert!(writer.add_document(document).is_err());
}

/// The live docs file written through a real deletion commit is Lucene's
/// `.liv` layout byte-for-byte: the `Lucene90LiveDocs` index header, the
/// base-36 generation suffix, the little-endian live-docs word with bit `1`
/// meaning live, and the checksummed footer.
#[test]
fn live_docs_file_is_byte_for_byte_lucene90() {
    use ruscene::codecs::check_header;
    use ruscene::store::{ByteArrayDataInput, DataInput};

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    add_document(&mut writer, "One", "alpha beta", None);
    add_document(&mut writer, "Two", "beta gamma", None);
    add_document(&mut writer, "Three", "gamma delta", None);
    writer.commit().unwrap();
    // First deletion pass: del gen 0, so the file is `<segment>.liv`.
    writer.delete_documents("body", "gamma");
    writer.commit().unwrap();
    writer.close().unwrap();

    let live_file = directory
        .list_all()
        .unwrap()
        .into_iter()
        .find(|name| name.ends_with(".liv"))
        .expect("a deletion commit writes a .liv file");

    let mut file = directory
        .open_input(&live_file, IOContext::DEFAULT)
        .unwrap();
    let length = file.length() as usize;
    let mut bytes = vec![0u8; length];
    file.read_bytes(&mut bytes).unwrap();
    let mut input = ByteArrayDataInput::new(bytes);

    // IndexHeader: magic, codec name `Lucene90LiveDocs`, version 0.
    assert_eq!(
        check_header(&mut input, "Lucene90LiveDocs", 0, 0).unwrap(),
        0
    );
    // Object id (16 bytes) and the base-36 generation suffix ("0" for gen 0).
    let mut id = [0u8; 16];
    input.read_bytes(&mut id).unwrap();
    let suffix_length = input.read_byte().unwrap() as usize;
    let mut suffix = vec![0u8; suffix_length];
    input.read_bytes(&mut suffix).unwrap();
    assert_eq!(suffix, b"0");

    // Bits: three documents, doc 0 live and docs 1 and 2 deleted => word == 1.
    assert_eq!(input.read_long().unwrap() as u64, 1);

    // The footer is present and checksums (read_footer verifies magic + CRC).
    let mut footer_input = directory
        .open_input(&live_file, IOContext::DEFAULT)
        .unwrap();
    assert_eq!(
        read_footer(&mut *footer_input).unwrap().len() as u64,
        FOOTER_LENGTH
    );
}

/// The norms files written by a real commit are Lucene's `.nvd` / `.nvm`
/// layout byte-for-byte: the `Lucene90NormsData` / `Lucene90NormsMetadata`
/// index headers, the dense metadata entry, the one-byte-per-value data and the
/// checksummed footers.
#[test]
fn norms_files_are_byte_for_byte_lucene90() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (title, body) in [("One", "a b c"), ("Two", "d e"), ("Three", "f")] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::stored("title", title));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let read_file = |suffix: &str| -> (String, Vec<u8>) {
        let name = directory
            .list_all()
            .unwrap()
            .into_iter()
            .find(|name| name.ends_with(suffix))
            .unwrap_or_else(|| panic!("no {suffix} file was written"));
        let mut input = directory.open_input(&name, IOContext::DEFAULT).unwrap();
        let mut bytes = vec![0u8; input.length() as usize];
        input.read_bytes(&mut bytes).unwrap();
        (name, bytes)
    };
    let (data_name, data) = read_file(".nvd");
    let (meta_name, meta) = read_file(".nvm");
    assert_eq!(
        data_name.trim_end_matches(".nvd"),
        meta_name.trim_end_matches(".nvm")
    );

    let data_header = read_index_header(&mut ByteArrayDataInput::new(data.clone())).unwrap();
    let meta_header = read_index_header(&mut ByteArrayDataInput::new(meta.clone())).unwrap();
    assert_eq!(data_header.len(), 4 + 1 + 17 + 4 + 16 + 1);
    assert_eq!(meta_header.len(), 4 + 1 + 21 + 4 + 16 + 1);
    // Codec names, exactly as `Lucene90NormsFormat` writes them.
    assert_eq!(&data_header[5..22], b"Lucene90NormsData");
    assert_eq!(&meta_header[5..26], b"Lucene90NormsMetadata");
    // Version 0, big-endian, and the same segment id in both files.
    assert_eq!(&data_header[22..26], &0i32.to_be_bytes());
    assert_eq!(&meta_header[26..30], &0i32.to_be_bytes());
    assert_eq!(&data_header[26..42], &meta_header[30..46]);
    // Both files end with a checksummed footer.
    let mut data_input = ByteArrayDataInput::new(data.clone());
    assert_eq!(
        read_footer(&mut data_input).unwrap().len() as u64,
        FOOTER_LENGTH
    );
    let mut meta_input = ByteArrayDataInput::new(meta.clone());
    assert_eq!(
        read_footer(&mut meta_input).unwrap().len() as u64,
        FOOTER_LENGTH
    );

    // The data body is one byte per document, in doc order: lengths 3, 2, 1.
    let data_body = &data[data_header.len()..data.len() - FOOTER_LENGTH as usize];
    assert_eq!(data_body, &[3, 2, 1]);

    // The metadata body is a single dense entry followed by the -1 end marker.
    let meta_body = &meta[meta_header.len()..meta.len() - FOOTER_LENGTH as usize];
    let mut expected = Vec::new();
    expected.extend_from_slice(&0i32.to_le_bytes()); // field number 0 (body)
    expected.extend_from_slice(&(-1i64).to_le_bytes()); // docsWithFieldAddress: dense
    expected.extend_from_slice(&0i64.to_le_bytes()); // docsWithFieldLength
    expected.extend_from_slice(&(-1i16).to_le_bytes()); // jumpTableEntryCount
    expected.push(0xFF); // denseRankPower -1
    expected.extend_from_slice(&3i32.to_le_bytes()); // numDocsWithField
    expected.push(1); // bytesPerNorm
    expected.extend_from_slice(&(data_header.len() as i64).to_le_bytes()); // normsOffset
    expected.extend_from_slice(&(-1i32).to_le_bytes()); // end of metadata
    assert_eq!(meta_body, expected.as_slice());

    // And the values are visible through the reader unchanged.
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.norms(0, "body"), Some(3));
    assert_eq!(reader.norms(1, "body"), Some(2));
    assert_eq!(reader.norms(2, "body"), Some(1));
}

/// The doc values files written by a real commit are Lucene's
/// `Lucene90DocValuesFormat` layout byte-for-byte: the `Lucene90DocValues*`
/// index headers, the per-field entries in Lucene's field-hash order, the packed
/// ordinals, the LZ4 term dictionary and the sparse presence set in `.dvp`.
#[test]
fn doc_values_files_are_byte_for_byte_lucene90() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::text("body", "alpha"));
    first.add(Field::numeric("price", 42));
    first.add(Field::sorted("color", "red"));
    first.add(Field::binary("blob", "xyz"));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "beta"));
    second.add(Field::numeric("price", -7));
    second.add(Field::sorted("color", "blue"));
    writer.add_document(second).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let read_file = |suffix: &str| -> Vec<u8> {
        let name = directory
            .list_all()
            .unwrap()
            .into_iter()
            .find(|name| name.ends_with(suffix))
            .unwrap_or_else(|| panic!("no {suffix} file was written"));
        let mut input = directory.open_input(&name, IOContext::DEFAULT).unwrap();
        let mut bytes = vec![0u8; input.length() as usize];
        input.read_bytes(&mut bytes).unwrap();
        bytes
    };
    let dvd = read_file(".dvd");
    let dvm = read_file(".dvm");
    let dvp = read_file(".dvp");

    let dvd_header = read_index_header(&mut ByteArrayDataInput::new(dvd.clone())).unwrap();
    let dvm_header = read_index_header(&mut ByteArrayDataInput::new(dvm.clone())).unwrap();
    let dvp_header = read_index_header(&mut ByteArrayDataInput::new(dvp.clone())).unwrap();
    // Codec names, exactly as `Lucene90DocValuesFormat` writes them.
    assert_eq!(&dvd_header[5..26], b"Lucene90DocValuesData");
    assert_eq!(&dvm_header[5..30], b"Lucene90DocValuesMetadata");
    assert_eq!(&dvp_header[5..26], b"Lucene90DocValuesDISI");
    // Version 3, big-endian, and one shared segment id.
    assert_eq!(&dvd_header[26..30], &3i32.to_be_bytes());
    assert_eq!(&dvm_header[30..34], &3i32.to_be_bytes());
    assert_eq!(&dvp_header[26..30], &3i32.to_be_bytes());
    assert_eq!(&dvd_header[30..46], &dvm_header[34..50]);
    assert_eq!(&dvd_header[30..46], &dvp_header[30..46]);
    // Every file ends with a checksummed footer.
    for bytes in [&dvd, &dvm, &dvp] {
        let mut input = ByteArrayDataInput::new(bytes.clone());
        assert_eq!(read_footer(&mut input).unwrap().len() as u64, FOOTER_LENGTH);
    }

    // `.dvd` holds the packed ordinals, the prefix/LZ4 term dictionary and the
    // values, in the order Lucene writes its fields: `color`, `price`, `blob`.
    let dvd_body = &dvd[dvd_header.len()..dvd.len() - FOOTER_LENGTH as usize];
    assert_eq!(
        dvd_body,
        &[
            0x01, // color ordinals: doc 0 -> "red" (1), doc 1 -> "blue" (0)
            0x04, b'b', b'l', b'u', b'e', // first term, verbatim
            0x04, // uncompressed length of the "red" block
            0x40, 0x20, b'r', b'e', b'd', // LZ4 literals: prefix 0, suffix "red"
            0x01, // price values: (42 - -7) / 49 -> 1, (-7 - -7) / 49 -> 0
            b'x', b'y', b'z', // blob value
        ]
    );

    // `.dvp` holds one IndexedDISI for the sparse `blob` and `color` fields.
    let dvp_body = &dvp[dvp_header.len()..dvp.len() - FOOTER_LENGTH as usize];
    assert_eq!(dvp_body, &[0, 0, 0, 0, 0, 0, 0xFF, 0x7F, 0, 0, 0xFF, 0xFF]);

    // `.dvm` is the metadata: the entries in Lucene's field-hash order, then the
    // -1 end marker. The bytes below were captured from Lucene 10.6.0 indexing
    // the same two documents.
    let dvm_body = &dvm[dvm_header.len()..dvm.len() - FOOTER_LENGTH as usize];
    let expected_dvm = "0200000002ffffffffffffffff0000000000000000ffffff\
0200000000000000ffffffff01000000000000000001000000000000002f00000000000000\
0100000000000000ffffffffffffffff021000000000000000000000000000000000000000\
0000000000040000000400000030000000000000000b000000000000003b00000000000000\
00000000000000000a0000000000000000000000000000000000000000000000003b000000\
0000000000000000000000003b0000000000000000000000000000000100000000ffffffff\
ffffffff0000000000000000ffffff0200000000000000ffffffff01f9ffffffffffffff31\
000000000000003b000000000000000100000000000000ffffffffffffffff03000000013c\
0000000000000003000000000000002f000000000000000c00000000000000000009010000\
000300000003000000ffffffff";
    let actual_dvm: String = dvm_body.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(actual_dvm, expected_dvm);

    // And the values come back through the reader unchanged.
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.numeric_doc_value(0, "price"), Some(42));
    assert_eq!(reader.numeric_doc_value(1, "price"), Some(-7));
    assert_eq!(reader.sorted_doc_value(0, "color"), Some("red"));
    assert_eq!(reader.sorted_doc_value(1, "color"), Some("blue"));
    assert_eq!(reader.binary_doc_value(0, "blob"), Some(&b"xyz"[..]));
}

/// The stored fields files written by a real commit are Lucene's
/// `Lucene90StoredFieldsFormat` layout byte-for-byte: the
/// `Lucene90StoredFieldsFastData` / `Lucene90FieldsIndexIdx` /
/// `Lucene90FieldsIndexMeta` headers, the chunked documents compressed with LZ4
/// against a preset dictionary, and the monotonic indexes in `.fdx`.
#[test]
fn stored_fields_files_are_byte_for_byte_lucene90() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::text("body", "alpha"));
    first.add(Field::stored("title", "One"));
    first.add(Field::stored("note", "first"));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "beta"));
    second.add(Field::stored("title", "Two"));
    writer.add_document(second).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let read_file = |suffix: &str| -> Vec<u8> {
        let name = directory
            .list_all()
            .unwrap()
            .into_iter()
            .find(|name| name.ends_with(suffix))
            .unwrap_or_else(|| panic!("no {suffix} file was written"));
        let mut input = directory.open_input(&name, IOContext::DEFAULT).unwrap();
        let mut bytes = vec![0u8; input.length() as usize];
        input.read_bytes(&mut bytes).unwrap();
        bytes
    };
    let fdt = read_file(".fdt");
    let fdx = read_file(".fdx");
    let fdm = read_file(".fdm");

    // The three headers name the codecs, carry version 1 (fields/metadata) or 0
    // (index) and share one segment id.
    let fdt_header = read_index_header(&mut ByteArrayDataInput::new(fdt.clone())).unwrap();
    let fdx_header = read_index_header(&mut ByteArrayDataInput::new(fdx.clone())).unwrap();
    let fdm_header = read_index_header(&mut ByteArrayDataInput::new(fdm.clone())).unwrap();
    assert_eq!(&fdt_header[5..33], b"Lucene90StoredFieldsFastData");
    assert_eq!(&fdx_header[5..27], b"Lucene90FieldsIndexIdx");
    assert_eq!(&fdm_header[5..28], b"Lucene90FieldsIndexMeta");
    assert_eq!(&fdt_header[33..37], &1i32.to_be_bytes());
    assert_eq!(&fdx_header[27..31], &0i32.to_be_bytes());
    assert_eq!(&fdm_header[28..32], &1i32.to_be_bytes());
    assert_eq!(&fdt_header[37..53], &fdm_header[32..48]);
    assert_eq!(&fdt_header[37..53], &fdx_header[31..47]);

    // The bytes below were captured from Lucene 10.6.0 indexing the same two
    // documents. Only the random segment id and (hence) the footer CRC differ,
    // so every byte between the header and footer must match.
    let decode = |hex: &str| -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    };
    let oracle_fdt = decode(
        "3fd76c171c4c7563656e65393053746f7265644669656c64734661737444617461000000016d8788\
         64666eaa71d0a1443c57ce207600000a080201080c0500020103030303030303030200200803204f6e\
         206510200566206972207374200803205477106fc02893e800000000000000003c9abe3a",
    );
    let oracle_fdx = decode(
        "3fd76c17164c7563656e6539304669656c6473496e646578496478000000006d878864666eaa71d0a1\
         443c57ce207600c02893e8000000000000000050ae5bd5",
    );
    let oracle_fdm = decode(
        "3fd76c17174c7563656e6539304669656c6473496e6465784d657461000000016d878864666eaa71d0\
         a1443c57ce207600808005020000000a00000002000000300000000000000000000000000000000000\
         00400000000000000000003000000000000000360000000000000000003c4200000000000000000030\
         000000000000006500000000000000010102c02893e80000000000000000a6a4d4df",
    );
    fn body(bytes: &[u8]) -> Vec<u8> {
        let header = read_index_header(&mut ByteArrayDataInput::new(bytes.to_vec()))
            .unwrap()
            .len();
        bytes[header..bytes.len() - FOOTER_LENGTH as usize].to_vec()
    }
    assert_eq!(body(&fdt), body(&oracle_fdt));
    assert_eq!(body(&fdx), body(&oracle_fdx));
    assert_eq!(body(&fdm), body(&oracle_fdm));

    // And ruscene reads the bytes a real Lucene commit produced.
    let fields = [(0, "body"), (1, "title"), (2, "note")];
    let documents =
        lucene90_stored_fields::read(&oracle_fdt, &oracle_fdx, &oracle_fdm, &fields).unwrap();
    assert_eq!(
        documents,
        vec![
            vec![
                ("title".to_string(), "One".to_string()),
                ("note".to_string(), "first".to_string()),
            ],
            vec![("title".to_string(), "Two".to_string())],
        ]
    );

    // And the documents come back through the reader unchanged.
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.stored_field(0, "title"), Some("One"));
    assert_eq!(reader.stored_field(0, "note"), Some("first"));
    assert_eq!(reader.stored_field(1, "title"), Some("Two"));
    assert_eq!(reader.stored_field(1, "note"), None);
}

/// The term vectors files written by a real commit are Lucene's
/// `Lucene90TermVectorsFormat` layout byte-for-byte: the
/// `Lucene90TermVectorsData` / `Lucene90TermVectorsIndexIdx` /
/// `Lucene90TermVectorsIndexMeta` headers, the chunked documents with their
/// packed field and term metadata, and the monotonic chunk index.
#[test]
fn term_vectors_files_are_byte_for_byte_lucene90() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::text_with_vectors("body", "the quick fox fox"));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text_with_vectors("body", "the lazy dog"));
    writer.add_document(second).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let read_file = |suffix: &str| -> Vec<u8> {
        let name = directory
            .list_all()
            .unwrap()
            .into_iter()
            .find(|name| name.ends_with(suffix))
            .unwrap_or_else(|| panic!("no {suffix} file was written"));
        let mut input = directory.open_input(&name, IOContext::DEFAULT).unwrap();
        let mut bytes = vec![0u8; input.length() as usize];
        input.read_bytes(&mut bytes).unwrap();
        bytes
    };
    let tvd = read_file(".tvd");
    let tvx = read_file(".tvx");
    let tvm = read_file(".tvm");

    // The three headers name the codecs, carry version 0 and share one id.
    let tvd_header = read_index_header(&mut ByteArrayDataInput::new(tvd.clone())).unwrap();
    let tvx_header = read_index_header(&mut ByteArrayDataInput::new(tvx.clone())).unwrap();
    let tvm_header = read_index_header(&mut ByteArrayDataInput::new(tvm.clone())).unwrap();
    assert_eq!(&tvd_header[5..28], b"Lucene90TermVectorsData");
    assert_eq!(&tvx_header[5..32], b"Lucene90TermVectorsIndexIdx");
    assert_eq!(&tvm_header[5..33], b"Lucene90TermVectorsIndexMeta");
    assert_eq!(&tvd_header[28..32], &0i32.to_be_bytes());
    assert_eq!(&tvx_header[32..36], &0i32.to_be_bytes());
    assert_eq!(&tvm_header[33..37], &0i32.to_be_bytes());
    assert_eq!(&tvd_header[32..48], &tvx_header[36..52]);
    assert_eq!(&tvd_header[32..48], &tvm_header[37..53]);

    // The bytes below were captured from Lucene 10.6.0 indexing the same two
    // documents. Only the random segment id and (hence) the footer CRC differ,
    // so every byte between the header and footer must match.
    let decode = |hex: &str| -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    };
    let oracle_tvd = decode(
        "3fd76c17174c7563656e6539305465726d566563746f72734461746100000000f6ed483a153de5afa5\
         2be49c6b4243d200000500010100010000010102010f01040375900380059490f006666f78717569636b\
         746865646f676c617a79746865c02893e800000000000000007512dd76",
    );
    let oracle_tvx = decode(
        "3fd76c171b4c7563656e6539305465726d566563746f7273496e64657849647800000000f6ed483a153d\
         e5afa52be49c6b4243d200c02893e800000000000000000c73095b",
    );
    let oracle_tvm = decode(
        "3fd76c171c4c7563656e6539305465726d566563746f7273496e6465784d65746100000000f6ed483a153d\
         e5afa52be49c6b4243d200028020020000000a000000020000003500000000000000000000000000000000\
         0000400000000000000000003500000000000000310000000000000000003c420000000000000000003500\
         0000000000006000000000000000010102c02893e80000000000000000338bfe82",
    );
    fn body(bytes: &[u8]) -> Vec<u8> {
        let header = read_index_header(&mut ByteArrayDataInput::new(bytes.to_vec())).unwrap();
        bytes[header.len()..bytes.len() - FOOTER_LENGTH as usize].to_vec()
    }
    assert_eq!(body(&tvd), body(&oracle_tvd));
    assert_eq!(body(&tvx), body(&oracle_tvx));
    assert_eq!(body(&tvm), body(&oracle_tvm));

    // And ruscene reads the bytes a real Lucene commit produced.
    let vectors = lucene90_term_vectors::read(&oracle_tvd, &oracle_tvx, &oracle_tvm).unwrap();
    let docs = &vectors[&0];
    assert_eq!(docs.len(), 2);
    let expected = |terms: &[(&str, i32, &[i32])]| {
        terms
            .iter()
            .map(|(term, freq, positions)| ruscene::codecs::TermVectorTerm {
                term: term.to_string(),
                freq: *freq,
                positions: positions.to_vec(),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        docs[0].terms,
        expected(&[("fox", 2, &[2, 3]), ("quick", 1, &[1]), ("the", 1, &[0])])
    );
    assert_eq!(
        docs[1].terms,
        expected(&[("dog", 1, &[2]), ("lazy", 1, &[1]), ("the", 1, &[0])])
    );

    // And the vectors come back through the reader unchanged.
    let reader = IndexReader::open(Box::new(directory)).unwrap();
    let vector = reader.term_vector(0, "body").expect("term vector stored");
    let fox = vector
        .terms
        .iter()
        .find(|term| term.term == "fox")
        .expect("fox term");
    assert_eq!(fox.freq, 2);
    assert_eq!(fox.positions, vec![2, 3]);
    assert_eq!(reader.term_vector(1, "body").unwrap().len(), 3);
}

/// The field infos file written by a real commit is Lucene's
/// `Lucene94FieldInfosFormat` layout byte-for-byte: the `Lucene94FieldInfos`
/// header at version 2, one entry per field in field-number order carrying its
/// flags, index options, doc values type, doc-values generation, codec
/// attributes, and the structured points and vector descriptions.
#[test]
fn field_infos_file_is_byte_for_byte_lucene94() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut document = Document::new();
    document.add(Field::text("body", "the quick fox"));
    document.add(Field::text_with_vectors("vec", "the lazy dog"));
    document.add(Field::stored("title", "One"));
    document.add(Field::string("tag", "alpha"));
    document.add(Field::numeric("count", 7));
    document.add(Field::sorted("sorted", "beta"));
    document.add(Field::int_point("point", 42));
    document.add(Field::vector(
        "vector",
        &[1.0, 2.0, 3.0],
        VectorSimilarityFunction::Euclidean,
    ));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let name = directory
        .list_all()
        .unwrap()
        .into_iter()
        .find(|name| name.ends_with(".fnm"))
        .expect("a .fnm file was written");
    let mut input = directory.open_input(&name, IOContext::DEFAULT).unwrap();
    let mut fnm = vec![0u8; input.length() as usize];
    input.read_bytes(&mut fnm).unwrap();

    let header = read_index_header(&mut ByteArrayDataInput::new(fnm.clone())).unwrap();
    assert_eq!(&header[5..23], b"Lucene94FieldInfos");
    assert_eq!(&header[23..27], &2i32.to_be_bytes());

    // Captured from Lucene 10.6.0 indexing the same eight documents. Only the
    // random segment id and the footer CRC differ.
    let decode = |hex: &str| -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    };
    let oracle = decode(concat!(
        "3fd76c17124c7563656e6539344669656c64496e666f7300000002eefd5d0aa109a024f6",
        "c9d02e305e1630000804626f64790000030000ffffffffffffffff021d5065724669656c",
        "64506f7374696e6773466f726d61742e666f726d6174094c7563656e653130341d506572",
        "4669656c64506f7374696e6773466f726d61742e73756666697801300000010003766563",
        "0101030000ffffffffffffffff021d5065724669656c64506f7374696e6773466f726d61",
        "742e666f726d6174094c7563656e653130341d5065724669656c64506f7374696e677346",
        "6f726d61742e737566666978013000000100057469746c650200000000ffffffffffffff",
        "ff0000000100037461670302010000ffffffffffffffff021d5065724669656c64506f73",
        "74696e6773466f726d61742e666f726d6174094c7563656e653130341d5065724669656c",
        "64506f7374696e6773466f726d61742e73756666697801300000010005636f756e740400",
        "000100ffffffffffffffff021e5065724669656c64446f6356616c756573466f726d6174",
        "2e666f726d6174084c7563656e6539301e5065724669656c64446f6356616c756573466f",
        "726d61742e73756666697801300000010006736f727465640500000300ffffffffffffff",
        "ff021e5065724669656c64446f6356616c756573466f726d61742e666f726d6174084c75",
        "63656e6539301e5065724669656c64446f6356616c756573466f726d61742e7375666669",
        "7801300000010005706f696e740600000000ffffffffffffffff00010104000100067665",
        "63746f720700000000ffffffffffffffff021f5065724669656c644b6e6e566563746f72",
        "73466f726d61742e666f726d6174194c7563656e653939486e7377566563746f7273466f",
        "726d61741f5065724669656c644b6e6e566563746f7273466f726d61742e737566666978",
        "013000030100c02893e80000000000000000c65a8b7f",
    ));
    assert_eq!(fnm.len(), oracle.len());
    assert_eq!(
        &fnm[header.len()..fnm.len() - FOOTER_LENGTH as usize],
        &oracle[header.len()..oracle.len() - FOOTER_LENGTH as usize]
    );

    // And ruscene reads the entry list a real Lucene commit produced.
    let oracle_header = read_index_header(&mut ByteArrayDataInput::new(oracle.clone())).unwrap();
    let body = oracle[oracle_header.len()..oracle.len() - FOOTER_LENGTH as usize].to_vec();
    let infos = ruscene::index::FieldInfos::read(&mut ByteArrayDataInput::new(body)).unwrap();
    assert_eq!(infos.size(), 8);
    let point = infos.field_info("point").unwrap();
    assert_eq!(point.points_dimensions(), 1);
    assert_eq!(point.points_bytes_per_dimension(), 4);
    let vector = infos.field_info("vector").unwrap();
    assert_eq!(vector.vector_dimensions(), Some(3));
    assert_eq!(vector.vector_encoding(), Some(VectorEncoding::Float32));
    assert_eq!(
        vector.vector_similarity(),
        Some(VectorSimilarityFunction::Euclidean)
    );
    assert!(infos.field_info("tag").unwrap().omits_norms());
    assert!(infos.field_info("vec").unwrap().has_term_vectors());
    assert_eq!(
        infos.field_info("count").unwrap().doc_values_type(),
        DocValuesType::Numeric
    );
}

#[test]
fn points_files_are_byte_for_byte_lucene90() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [10, 20, 30] {
        let mut document = Document::new();
        document.add(Field::int_point("num", value));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let read_file = |suffix: &str| -> Vec<u8> {
        let name = directory
            .list_all()
            .unwrap()
            .into_iter()
            .find(|name| name.ends_with(suffix))
            .unwrap_or_else(|| panic!("no {suffix} file was written"));
        let mut input = directory.open_input(&name, IOContext::DEFAULT).unwrap();
        let mut bytes = vec![0u8; input.length() as usize];
        input.read_bytes(&mut bytes).unwrap();
        bytes
    };
    let kdd = read_file(".kdd");
    let kdi = read_file(".kdi");
    let kdm = read_file(".kdm");

    let kdd_header = read_index_header(&mut ByteArrayDataInput::new(kdd.clone())).unwrap();
    let kdi_header = read_index_header(&mut ByteArrayDataInput::new(kdi.clone())).unwrap();
    let kdm_header = read_index_header(&mut ByteArrayDataInput::new(kdm.clone())).unwrap();
    // Codec names, exactly as `Lucene90PointsFormat` writes them.
    assert_eq!(&kdd_header[5..29], b"Lucene90PointsFormatData");
    assert_eq!(&kdi_header[5..30], b"Lucene90PointsFormatIndex");
    assert_eq!(&kdm_header[5..29], b"Lucene90PointsFormatMeta");
    // Version 1, big-endian, and one shared segment id.
    assert_eq!(&kdd_header[29..33], &1i32.to_be_bytes());
    assert_eq!(&kdi_header[30..34], &1i32.to_be_bytes());
    assert_eq!(&kdm_header[29..33], &1i32.to_be_bytes());
    assert_eq!(&kdd_header[33..49], &kdi_header[34..50]);
    assert_eq!(&kdd_header[33..49], &kdm_header[33..49]);

    let decode = |hex: &str| -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    };
    // Captured from Lucene 10.6.0 indexing the same three points. Only the
    // random segment id and the footer CRCs differ.
    let kdd_body = &kdd[kdd_header.len()..kdd.len() - FOOTER_LENGTH as usize];
    let kdi_body = &kdi[kdi_header.len()..kdi.len() - FOOTER_LENGTH as usize];
    let kdm_body = &kdm[kdm_header.len()..kdm.len() - FOOTER_LENGTH as usize];
    assert_eq!(kdd_body, &decode("03fe0003800000000a0114011e01")[..]);
    assert_eq!(kdi_body, &decode("32")[..]);
    assert_eq!(
        kdm_body,
        &decode(concat!(
            "000000003fd76c1703424b440000000a0101800404018000000a8000001e",
            "03030132000000000000003300000000000000ffffffff4400000000000000",
            "5000000000000000"
        ))[..]
    );
}
