//! End-to-end search tests: index documents, then rank them with queries.

use ruscene::analysis::StandardAnalyzer;
use ruscene::document::{Document, Field};
use ruscene::facet::{FacetCounts, FacetField};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig, VectorSimilarityFunction};
use ruscene::search::{
    AutomatonQuery, BlendedRewrite, BlendedTermQuery, BooleanQuery, BoostQuery,
    ByteVectorSimilarityQuery, CombinedFieldQuery, ConstantScoreQuery, DEFAULT_EF_SEARCH,
    DisjunctionMaxQuery, DoublePointRangeQuery, FieldExistsQuery, FieldMaskingSpanQuery,
    Float16VectorSimilarityQuery, FloatPointRangeQuery, FloatVectorSimilarityQuery, FuzzyQuery,
    GroupingSearch, Highlighter, IndexSearcher, IntervalQuery, Intervals, JoinScoreMode,
    KnnByteVectorQuery, KnnFloat16VectorQuery, KnnFloatVectorQuery, LongRange, MatchAllDocsQuery,
    MatchNoDocsQuery, MultiPhraseQuery, NumericRangeQuery, Occur, PhraseQuery, PointInSetQuery,
    PrefixQuery, Query, QueryParser, QueryRescorer, RegexpQuery, SimpleFragmenter,
    SimpleHTMLFormatter, Sort, SortField, Span, SpanContainingQuery, SpanFirstQuery, SpanNearQuery,
    SpanNotQuery, SpanOrQuery, SpanQuery, SpanTermQuery, SpanWithinQuery, SynonymQuery,
    TermInSetQuery, TermQuery, TermRangeQuery, ToChildBlockJoinQuery, ToParentBlockJoinQuery,
    TopScoreCollector, TotalHitCountCollector, WildcardQuery, html_encode,
};
use ruscene::store::RamDirectory;

fn build_searcher() -> IndexSearcher {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let corpus = [
        ("Doc A", "the quick brown fox jumps"),
        ("Doc B", "the lazy dog sleeps all day"),
        ("Doc C", "quick quick quick fox fox"),
        ("Doc D", "a slow brown bear"),
    ];
    for (title, body) in corpus {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::stored("title", title));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
}

#[test]
fn term_query_matches_and_ranks() {
    let searcher = build_searcher();

    let query = TermQuery::new("body", "fox");
    let top = searcher.search(&query, 10).unwrap();
    assert_eq!(top.total_hits, 2);
    // Doc C repeats "fox", so it outscores Doc A.
    assert_eq!(top.doc_ids(), vec![2, 0]);
    assert!(top.score_docs[0].score > top.score_docs[1].score);

    assert_eq!(
        searcher
            .search(&TermQuery::new("body", "absent"), 10)
            .unwrap()
            .total_hits,
        0
    );
}

#[test]
fn top_n_truncates_but_reports_total() {
    let searcher = build_searcher();
    let top = searcher.search(&MatchAllDocsQuery, 2).unwrap();
    assert_eq!(top.total_hits, 4);
    assert_eq!(top.len(), 2);
}

#[test]
fn phrase_query_requires_adjacency() {
    let searcher = build_searcher();

    let phrase = PhraseQuery::new("body", vec!["brown".to_string(), "fox".to_string()]);
    let top = searcher.search(&phrase, 10).unwrap();
    assert_eq!(top.doc_ids(), vec![0]);

    // "fox brown" never occurs, and the terms are not adjacent in Doc A
    // ("brown fox" is, but this is the reversed phrase).
    let reversed = PhraseQuery::new("body", vec!["fox".to_string(), "brown".to_string()]);
    assert_eq!(searcher.search(&reversed, 10).unwrap().total_hits, 0);

    // Non-adjacent terms do not match as a phrase: "the" and "fox" are three
    // positions apart in Doc A.
    let gap = PhraseQuery::new("body", vec!["the".to_string(), "fox".to_string()]);
    assert_eq!(searcher.search(&gap, 10).unwrap().total_hits, 0);
}

#[test]
fn boolean_query_combines_clauses() {
    let searcher = build_searcher();

    let mut query = BooleanQuery::new();
    query.add(Occur::Must, Box::new(TermQuery::new("body", "brown")));
    query.add(Occur::MustNot, Box::new(TermQuery::new("body", "bear")));
    let top = searcher.search(&query, 10).unwrap();
    // Doc A has brown without bear; Doc D has both and is excluded.
    assert_eq!(top.doc_ids(), vec![0]);

    let should = BooleanQuery::new()
        .with(Occur::Should, Box::new(TermQuery::new("body", "bear")))
        .with(Occur::Should, Box::new(TermQuery::new("body", "dog")));
    let mut docs = searcher.search(&should, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![1, 3]);

    // A MUST clause restores a matching doc even if it has no SHOULD term.
    let with_optional_should = BooleanQuery::new()
        .with(Occur::Must, Box::new(TermQuery::new("body", "brown")))
        .with(Occur::Should, Box::new(TermQuery::new("body", "quick")));
    let mut docs = searcher
        .search(&with_optional_should, 10)
        .unwrap()
        .doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);
}

#[test]
fn boolean_filter_clauses_restrict_without_scoring() {
    let searcher = build_searcher();

    // A FILTER clause intersects and makes SHOULD clauses optional: Doc 3 has
    // brown but no quick, so it matches on the filter alone with score 0.
    let filtered = BooleanQuery::new()
        .with(Occur::Filter, Box::new(TermQuery::new("body", "brown")))
        .with(Occur::Should, Box::new(TermQuery::new("body", "quick")));
    let top = searcher.search(&filtered, 10).unwrap();
    let mut docs = top.doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);
    assert_eq!(top.score_docs[0].doc, 0);
    assert_eq!(top.score_docs[1].doc, 3);
    assert_eq!(top.score_docs[1].score, 0.0);

    // The filter adds no score: Doc 0's score is the plain fox score, and Doc 2
    // (fox but not brown) is filtered out.
    let fox = searcher.search(&TermQuery::new("body", "fox"), 10).unwrap();
    let fox_doc0 = fox
        .score_docs
        .iter()
        .find(|score| score.doc == 0)
        .unwrap()
        .score;
    assert_eq!(top.score_docs[0].score, fox_doc0);

    // A MUST clause on the same term would also add to the score.
    let must_brown_fox = BooleanQuery::new()
        .with(Occur::Must, Box::new(TermQuery::new("body", "brown")))
        .with(Occur::Must, Box::new(TermQuery::new("body", "fox")));
    let scored = searcher.search(&must_brown_fox, 10).unwrap();
    assert_eq!(scored.doc_ids(), vec![0]);
    assert!(scored.score_docs[0].score > fox_doc0);

    // A filter that matches nothing yields no hits.
    let none = BooleanQuery::new()
        .with(Occur::Filter, Box::new(TermQuery::new("body", "absent")))
        .with(Occur::Should, Box::new(TermQuery::new("body", "quick")));
    assert_eq!(searcher.search(&none, 10).unwrap().total_hits, 0);
}

#[test]
fn boolean_minimum_number_should_match() {
    let searcher = build_searcher();

    let quick_or_bear = || {
        BooleanQuery::new()
            .with(Occur::Should, Box::new(TermQuery::new("body", "quick")))
            .with(Occur::Should, Box::new(TermQuery::new("body", "bear")))
    };

    // By default one should clause is enough: docs 0 and 2 (quick) and 3 (bear).
    let mut docs = searcher.search(&quick_or_bear(), 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2, 3]);

    // Requiring both matches nothing: no document has quick and bear.
    let both = quick_or_bear().with_minimum_number_should_match(2);
    assert_eq!(both.minimum_number_should_match(), 2);
    assert_eq!(searcher.search(&both, 10).unwrap().total_hits, 0);

    // The threshold is ignored once a must clause sets the document set.
    let with_must = BooleanQuery::new()
        .with(Occur::Must, Box::new(TermQuery::new("body", "brown")))
        .with(Occur::Should, Box::new(TermQuery::new("body", "absent")))
        .with_minimum_number_should_match(2);
    let mut docs = searcher.search(&with_must, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);
}

#[test]
fn stored_fields_and_description() {
    let searcher = build_searcher();
    let query = TermQuery::new("body", "fox");
    assert_eq!(query.describe(), "body:fox");

    let top = searcher.search(&query, 10).unwrap();
    let best = top.score_docs[0].doc;
    assert_eq!(searcher.reader().stored_field(best, "title"), Some("Doc C"));
}

#[test]
fn term_expanding_queries() {
    let searcher = build_searcher();

    let prefix = PrefixQuery::new("body", "bro");
    let mut docs = searcher.search(&prefix, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);

    // The FST-backed prefix expansion agrees with filtering every term.
    let all = searcher.reader().terms("body");
    let expected: Vec<String> = all
        .iter()
        .filter(|term| term.starts_with("bro"))
        .cloned()
        .collect();
    assert_eq!(searcher.reader().terms_with_prefix("body", "bro"), expected);
    assert_eq!(searcher.reader().terms_with_prefix("body", ""), all);
    assert!(
        searcher
            .reader()
            .terms_with_prefix("body", "zzz")
            .is_empty()
    );

    let wildcard = WildcardQuery::new("body", "*ox");
    let mut docs = searcher.search(&wildcard, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    let one_char = WildcardQuery::new("body", "d?g");
    assert_eq!(searcher.search(&one_char, 10).unwrap().doc_ids(), vec![1]);

    let fuzzy = FuzzyQuery::new("body", "quik", 1);
    let mut docs = searcher.search(&fuzzy, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // "fox" to "lazy" inclusive covers fox, jumps and lazy.
    let range = TermRangeQuery::new(
        "body",
        Some("fox".to_string()),
        Some("lazy".to_string()),
        true,
        true,
    );
    let mut docs = searcher.search(&range, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 1, 2]);
}

#[test]
fn queries_are_usable_as_trait_objects() {
    let searcher = build_searcher();
    let queries: Vec<Box<dyn Query>> = vec![
        Box::new(TermQuery::new("body", "quick")),
        Box::new(MatchAllDocsQuery),
        Box::new(PhraseQuery::new(
            "body",
            vec!["quick".to_string(), "brown".to_string()],
        )),
    ];
    let counts: Vec<i64> = queries
        .iter()
        .map(|query| searcher.count(query.as_ref()).unwrap())
        .collect();
    // "quick" appears in A and C; MatchAll matches everything; and "quick
    // brown" is adjacent in A.
    assert_eq!(counts, vec![2, 4, 1]);
}

#[test]
fn query_parser_analyzes_terms_and_phrases() {
    let searcher = build_searcher();
    let parser = QueryParser::new();

    // Bare terms are lowercased and default to `body`.
    let query = parser.parse("QUICK fox").unwrap();
    let mut docs = searcher.search(query.as_ref(), 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // Quoted phrases become adjacent phrase queries.
    let phrase = parser.parse("\"brown fox\"").unwrap();
    assert_eq!(phrase.describe(), "body:\"brown fox\"");
    assert_eq!(
        searcher.search(phrase.as_ref(), 10).unwrap().doc_ids(),
        vec![0]
    );

    // `field:term` selects the field explicitly.
    let by_title = parser.parse("title:lazy").unwrap();
    assert_eq!(
        searcher.search(by_title.as_ref(), 10).unwrap().total_hits,
        0
    );
    let by_body = parser.parse("body:lazy").unwrap();
    assert_eq!(
        searcher.search(by_body.as_ref(), 10).unwrap().doc_ids(),
        vec![1]
    );
}

#[test]
fn query_parser_supports_boolean_and_multiterm_syntax() {
    let searcher = build_searcher();
    let parser = QueryParser::new();

    // `+` requires a term; `-` excludes one.
    let required = parser.parse("+fox -jumps").unwrap();
    assert_eq!(
        searcher.search(required.as_ref(), 10).unwrap().doc_ids(),
        vec![2]
    );

    // `AND` makes both sides required.
    let and = parser.parse("brown AND bear").unwrap();
    assert_eq!(
        searcher.search(and.as_ref(), 10).unwrap().doc_ids(),
        vec![3]
    );

    // Parentheses group clauses.
    let grouped = parser.parse("brown AND (bear OR fox)").unwrap();
    let mut docs = searcher.search(grouped.as_ref(), 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);

    // Prefix, wildcard, fuzzy and range syntax.
    let prefix = parser.parse("bro*").unwrap();
    assert_eq!(searcher.search(prefix.as_ref(), 10).unwrap().total_hits, 2);
    let wildcard = parser.parse("br?wn").unwrap();
    assert_eq!(
        searcher.search(wildcard.as_ref(), 10).unwrap().total_hits,
        2
    );
    let fuzzy = parser.parse("quik~1").unwrap();
    assert_eq!(searcher.search(fuzzy.as_ref(), 10).unwrap().total_hits, 2);
    let range = parser.parse("[fox TO jumps]").unwrap();
    let mut docs = searcher.search(range.as_ref(), 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);
}

#[test]
fn search_can_sort_by_doc_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (title, price) in [("a", 30), ("b", 10), ("c", 20)] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::numeric("price", price));
        document.add(Field::sorted("title", title));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Every document scores equally, so the default order ties by document id.
    assert_eq!(
        searcher.search(&MatchAllDocsQuery, 10).unwrap().doc_ids(),
        vec![0, 1, 2]
    );

    let ascending = Sort::by_numeric("price");
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &ascending)
            .unwrap()
            .doc_ids(),
        vec![1, 2, 0]
    );

    let descending = ascending.reversed();
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &descending)
            .unwrap()
            .doc_ids(),
        vec![0, 2, 1]
    );

    let by_title = Sort::by_sorted("title");
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &by_title)
            .unwrap()
            .doc_ids(),
        vec![0, 1, 2]
    );
}

#[test]
fn facets_count_sorted_doc_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for color in ["red", "blue", "red", "red"] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::sorted("color", color));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let counts = searcher.facet_counts(&MatchAllDocsQuery, "color").unwrap();
    assert_eq!(counts.len(), 2);
    assert_eq!(counts.count("red"), 3);
    assert_eq!(counts.count("blue"), 1);
    assert_eq!(counts.top(1), vec![("red", 3)]);
}

#[test]
fn long_range_facets_count_buckets() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for price in [5, 10, 15, 20, 25] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::numeric("price", price));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let ranges = vec![
        LongRange::new("cheap", 0, 9),
        LongRange::new("mid", 10, 19),
        LongRange::new("pricey", 20, 100),
    ];
    let counts = searcher
        .long_range_facet_counts(&MatchAllDocsQuery, "price", &ranges)
        .unwrap();
    assert_eq!(counts.count("cheap"), 1);
    assert_eq!(counts.count("mid"), 2);
    assert_eq!(counts.count("pricey"), 2);
    assert_eq!(counts.values(), 5);

    // Ranges are only counted over the query's hits.
    let counts = searcher
        .long_range_facet_counts(&TermQuery::new("body", "nothing"), "price", &ranges)
        .unwrap();
    assert_eq!(counts.values(), 0);
    assert_eq!(counts.count("mid"), 0);
}

#[test]
fn boost_constant_and_disjunction_queries() {
    let searcher = build_searcher();

    // Boost multiplies the underlying score.
    let base = searcher.search(&TermQuery::new("body", "fox"), 10).unwrap();
    let boosted = BoostQuery::new(Box::new(TermQuery::new("body", "fox")), 2.0);
    let top = searcher.search(&boosted, 10).unwrap();
    assert_eq!(top.total_hits, base.total_hits);
    for (boosted_doc, base_doc) in top.score_docs.iter().zip(&base.score_docs) {
        assert!((boosted_doc.score - base_doc.score * 2.0).abs() < 1e-6);
    }

    // Constant score gives every match the same score.
    let constant = ConstantScoreQuery::new(Box::new(TermQuery::new("body", "fox"))).with_boost(5.0);
    let top = searcher.search(&constant, 10).unwrap();
    assert_eq!(top.total_hits, 2);
    assert!(top.score_docs.iter().all(|hit| hit.score == 5.0));

    // Match-no-docs matches nothing.
    assert_eq!(
        searcher.search(&MatchNoDocsQuery, 10).unwrap().total_hits,
        0
    );

    // Disjunction max union of "quick" (A, C) and "brown" (A, D).
    let dismax = DisjunctionMaxQuery::new(vec![
        Box::new(TermQuery::new("body", "quick")),
        Box::new(TermQuery::new("body", "brown")),
    ]);
    let mut docs = searcher.search(&dismax, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2, 3]);
}

#[test]
fn explain_unpacks_term_scoring() {
    let searcher = build_searcher();
    let query = TermQuery::new("body", "fox");

    let explanation = searcher.explain(&query, 2).unwrap();
    assert!(explanation.is_match());
    assert!(explanation.has_details());
    assert!(explanation.to_string().contains("idf"));

    // The explained value matches the score the search assigned.
    let top = searcher.search(&query, 10).unwrap();
    assert!((explanation.value() - top.score_docs[0].score).abs() < 1e-6);

    // A document without the term is explained as a non-match.
    let miss = searcher.explain(&query, 1).unwrap();
    assert!(!miss.is_match());
}

#[test]
fn explain_unpacks_wrapper_queries() {
    let searcher = build_searcher();

    // Boost multiplies the inner score.
    let inner = searcher.explain(&TermQuery::new("body", "fox"), 2).unwrap();
    let boosted = BoostQuery::new(Box::new(TermQuery::new("body", "fox")), 3.0);
    let boost_explain = searcher.explain(&boosted, 2).unwrap();
    assert!(boost_explain.has_details());
    assert!((boost_explain.value() - inner.value() * 3.0).abs() < 1e-6);
    assert!(!searcher.explain(&boosted, 1).unwrap().is_match());

    // Constant score reports the fixed boost for a match, zero for a miss.
    let constant = ConstantScoreQuery::new(Box::new(TermQuery::new("body", "fox"))).with_boost(2.5);
    assert_eq!(searcher.explain(&constant, 0).unwrap().value(), 2.5);
    assert!(!searcher.explain(&constant, 1).unwrap().is_match());

    // Disjunction max picks the best clause and lists them as details.
    let dismax = DisjunctionMaxQuery::new(vec![
        Box::new(TermQuery::new("body", "fox")),
        Box::new(TermQuery::new("body", "brown")),
    ]);
    let dismax_explain = searcher.explain(&dismax, 0).unwrap();
    assert!(dismax_explain.is_match());
    assert!(dismax_explain.has_details());
    assert!(!searcher.explain(&dismax, 1).unwrap().is_match());

    // Boolean sums the matching clauses and fails when a must does not match.
    let boolean = BooleanQuery::new()
        .with(Occur::Must, Box::new(TermQuery::new("body", "fox")))
        .with(Occur::Must, Box::new(TermQuery::new("body", "quick")));
    let boolean_explain = searcher.explain(&boolean, 0).unwrap();
    assert!(boolean_explain.is_match());
    assert!(boolean_explain.to_string().contains("sum of:"));
    assert!(!searcher.explain(&boolean, 1).unwrap().is_match());
}

#[test]
fn interval_query_composes_sources() {
    let searcher = build_searcher();

    // A single term.
    let fox = IntervalQuery::new(Intervals::term("body", "fox"));
    let mut docs = searcher.search(&fox, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // A phrase: "quick brown" only in Doc A.
    let phrase = IntervalQuery::new(Intervals::phrase("body", vec!["quick", "brown"]));
    assert_eq!(searcher.search(&phrase, 10).unwrap().doc_ids(), vec![0]);

    // Ordered with slop 1 reaches Doc A's "quick brown fox" and Doc C.
    let ordered = IntervalQuery::new(Intervals::ordered(
        "body",
        vec![
            Intervals::term("body", "quick"),
            Intervals::term("body", "fox"),
        ],
        1,
    ));
    let mut docs = searcher.search(&ordered, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // Fixed gap 0 requires adjacency.
    let adjacent = IntervalQuery::new(Intervals::fixed_gap(
        "body",
        vec![
            Intervals::term("body", "quick"),
            Intervals::term("body", "brown"),
        ],
        0,
    ));
    assert_eq!(searcher.count(&adjacent).unwrap(), 1);
}

#[test]
fn interval_or_and_not() {
    let searcher = build_searcher();

    let union = IntervalQuery::new(Intervals::or(vec![
        Intervals::term("body", "fox"),
        Intervals::term("body", "bear"),
    ]));
    let mut docs = searcher.search(&union, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2, 3]);

    // Excluding "fox", which overlaps every "quick ... fox" interval, removes
    // every include interval.
    let quick_fox = || {
        Intervals::ordered(
            "body",
            vec![
                Intervals::term("body", "quick"),
                Intervals::term("body", "fox"),
            ],
            1,
        )
    };
    let excluded = IntervalQuery::new(Intervals::not(quick_fox(), Intervals::term("body", "fox")));
    assert_eq!(searcher.count(&excluded).unwrap(), 0);

    // A non-overlapping exclude (a single-term interval at a different position)
    // leaves the include intervals in place.
    let kept = IntervalQuery::new(Intervals::not(
        Intervals::term("body", "brown"),
        Intervals::term("body", "bear"),
    ));
    let mut docs = searcher.search(&kept, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);
}

#[test]
fn interval_containment_overlap_and_width() {
    let searcher = build_searcher();

    // "quick brown" only occurs in Doc A at positions [1, 3).
    let quick_brown = || Intervals::phrase("body", vec!["quick", "brown"]);

    let docs = |query: &IntervalQuery| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // containing(big, small): Doc A's phrase contains "quick"; the argument
    // order matters, so reversing big and small yields nothing.
    let contains = IntervalQuery::new(Intervals::containing(
        quick_brown(),
        Intervals::term("body", "quick"),
    ));
    assert_eq!(docs(&contains), vec![0]);
    let wrong_order = IntervalQuery::new(Intervals::containing(
        Intervals::term("body", "quick"),
        quick_brown(),
    ));
    assert!(docs(&wrong_order).is_empty());

    // containedBy(small, big): "quick" is inside the phrase only in Doc A,
    // whereas the bare term matches Doc C too.
    let contained = IntervalQuery::new(Intervals::contained_by(
        Intervals::term("body", "quick"),
        quick_brown(),
    ));
    assert_eq!(docs(&contained), vec![0]);
    assert_eq!(
        docs(&IntervalQuery::new(Intervals::term("body", "quick"))),
        vec![0, 2]
    );

    // overlapping(source, reference): only Doc A's "quick" overlaps the phrase.
    let overlapping = IntervalQuery::new(Intervals::overlapping(
        Intervals::term("body", "quick"),
        quick_brown(),
    ));
    assert_eq!(docs(&overlapping), vec![0]);

    // nonOverlapping keeps Doc C's "quick", which the phrase never overlaps.
    let non_overlapping = IntervalQuery::new(Intervals::non_overlapping(
        Intervals::term("body", "quick"),
        quick_brown(),
    ));
    assert_eq!(docs(&non_overlapping), vec![2]);

    // maxwidth: the two-position phrase survives width 2 but not width 1.
    let wide_enough = IntervalQuery::new(Intervals::maxwidth(2, quick_brown()));
    assert_eq!(docs(&wide_enough), vec![0]);
    let too_narrow = IntervalQuery::new(Intervals::maxwidth(1, quick_brown()));
    assert!(docs(&too_narrow).is_empty());
}

#[test]
fn interval_extend_widens_a_source() {
    let searcher = build_searcher();

    // Extending "brown" two positions earlier covers "quick" in Doc A, so a
    // containing query now matches where the unextended term would not.
    let extended = IntervalQuery::new(Intervals::containing(
        Intervals::extend(Intervals::term("body", "brown"), 2, 0),
        Intervals::term("body", "quick"),
    ));
    assert_eq!(searcher.search(&extended, 10).unwrap().doc_ids(), vec![0]);

    let plain = IntervalQuery::new(Intervals::containing(
        Intervals::term("body", "brown"),
        Intervals::term("body", "quick"),
    ));
    assert_eq!(searcher.count(&plain).unwrap(), 0);

    // Extending never moves a start below position 0.
    let from_zero = IntervalQuery::new(Intervals::extend(Intervals::term("body", "the"), 5, 0));
    let mut docs = searcher.search(&from_zero, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 1]);
}

#[test]
fn collector_receives_matches_in_document_order() {
    use ruscene::search::Collector;

    let searcher = build_searcher();

    let mut counter = TotalHitCountCollector::new();
    searcher
        .collect(&TermQuery::new("body", "fox"), &mut counter)
        .unwrap();
    assert_eq!(counter.count(), 2);

    // A custom collector sees documents in ascending id order.
    #[derive(Default)]
    struct Recorder {
        docs: Vec<i32>,
    }
    impl Collector for Recorder {
        fn collect(&mut self, doc: i32, _score: f32) {
            self.docs.push(doc);
        }
    }
    let mut recorder = Recorder::default();
    searcher.collect(&MatchAllDocsQuery, &mut recorder).unwrap();
    assert_eq!(recorder.docs, vec![0, 1, 2, 3]);
}

#[test]
fn top_score_collector_matches_search() {
    let searcher = build_searcher();
    let query = TermQuery::new("body", "fox");

    let mut collector = TopScoreCollector::new(1);
    searcher.collect(&query, &mut collector).unwrap();
    let collected = collector.into_top_docs();
    let searched = searcher.search(&query, 1).unwrap();
    assert_eq!(collected.total_hits, searched.total_hits);
    assert_eq!(collected.doc_ids(), searched.doc_ids());
}

#[test]
fn query_parser_applies_boosts() {
    let searcher = build_searcher();
    let parser = QueryParser::new();

    let plain = parser.parse("body:brown").unwrap();
    let boosted = parser.parse("body:brown^10").unwrap();
    let plain_hits = searcher.search(plain.as_ref(), 10).unwrap();
    let boosted_hits = searcher.search(boosted.as_ref(), 10).unwrap();

    assert_eq!(plain_hits.doc_ids(), boosted_hits.doc_ids());
    assert!(
        (boosted_hits.score_docs[0].score - plain_hits.score_docs[0].score * 10.0).abs() < 1e-4
    );
}

#[test]
fn term_in_set_query_matches_any_of_the_terms() {
    let searcher = build_searcher();

    let query = TermInSetQuery::new("body", ["fox", "bear"]);
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2, 3]);

    // Duplicates and unknown terms are harmless.
    let query = TermInSetQuery::new("body", ["fox", "fox", "absent"]);
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // The terms are sorted, and all are reported for highlighting.
    let query = TermInSetQuery::new("body", ["fox", "bear"]);
    assert_eq!(query.terms(), vec!["bear", "fox"]);
    assert_eq!(query.extract_terms().len(), 2);
    assert_eq!(searcher.count(&query).unwrap(), 3);
}

#[test]
fn synonym_query_scores_as_a_single_term() {
    let searcher = build_searcher();

    // "fox" is in docs 0 and 2, "bear" in doc 3.
    let query = SynonymQuery::new("body", ["fox", "bear"]);
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2, 3]);
    assert_eq!(query.terms(), vec!["bear", "fox"]);
    assert_eq!(query.extract_terms().len(), 2);

    // With the terms combined, the document frequency is 3 rather than the
    // single-term df, so each document scores below its bare term query.
    let synonym_fox = searcher
        .search(&query, 10)
        .unwrap()
        .score_docs
        .iter()
        .find(|hit| hit.doc == 0)
        .unwrap()
        .score;
    let bare_fox = searcher
        .search(&TermQuery::new("body", "fox"), 10)
        .unwrap()
        .score_docs
        .iter()
        .find(|hit| hit.doc == 0)
        .unwrap()
        .score;
    assert!(synonym_fox < bare_fox);

    // A synonym set of one term is scored exactly like that term.
    let single = searcher
        .search(&SynonymQuery::new("body", ["fox"]), 10)
        .unwrap();
    let bare = searcher.search(&TermQuery::new("body", "fox"), 10).unwrap();
    assert_eq!(single, bare);

    // No terms means no matches.
    assert!(
        searcher
            .search(&SynonymQuery::new("body", [] as [&str; 0]), 10)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn span_term_query_matches_positions() {
    let searcher = build_searcher();
    let query = SpanTermQuery::new("body", "fox");
    let top = searcher.search(&query, 10).unwrap();
    let mut docs = top.doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);
    // Doc C repeats "fox", so it outscores Doc A.
    assert!(top.score_docs[0].score > top.score_docs[1].score);
}

#[test]
fn span_near_query_enforces_gaps() {
    let searcher = build_searcher();
    let clauses = || {
        vec![
            Box::new(SpanTermQuery::new("body", "quick")) as Box<dyn ruscene::search::SpanQuery>,
            Box::new(SpanTermQuery::new("body", "fox")),
        ]
    };

    // Adjacent "quick fox" only occurs in Doc C.
    let adjacent = SpanNearQuery::new(clauses());
    assert_eq!(searcher.count(&adjacent).unwrap(), 1);
    assert_eq!(searcher.search(&adjacent, 10).unwrap().doc_ids(), vec![2]);

    // A gap of one also reaches Doc A ("quick brown fox").
    let loose = SpanNearQuery::new(clauses()).with_slop(1);
    let mut docs = searcher.search(&loose, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // Reversing the clause order matches nothing in order, but an unordered
    // near query finds the same documents.
    let reversed = SpanNearQuery::new(vec![
        Box::new(SpanTermQuery::new("body", "fox")) as Box<dyn ruscene::search::SpanQuery>,
        Box::new(SpanTermQuery::new("body", "quick")),
    ])
    .with_slop(1);
    assert_eq!(searcher.count(&reversed).unwrap(), 0);

    let unordered = SpanNearQuery::new(clauses())
        .with_slop(1)
        .with_in_order(false);
    let mut docs = searcher.search(&unordered, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);
}

#[test]
fn span_or_and_not_compose() {
    let searcher = build_searcher();

    let either = SpanOrQuery::new(vec![
        Box::new(SpanTermQuery::new("body", "fox")) as Box<dyn ruscene::search::SpanQuery>,
        Box::new(SpanTermQuery::new("body", "bear")),
    ]);
    let mut docs = searcher.search(&either, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2, 3]);

    // An include span covering "quick brown": only Doc A.
    let quick_brown = || {
        SpanNearQuery::new(vec![
            Box::new(SpanTermQuery::new("body", "quick")) as Box<dyn ruscene::search::SpanQuery>,
            Box::new(SpanTermQuery::new("body", "brown")),
        ])
    };
    assert_eq!(searcher.count(&quick_brown()).unwrap(), 1);

    // Excluding "brown", which overlaps the include span, removes it.
    let without_brown = SpanNotQuery::new(
        Box::new(quick_brown()),
        Box::new(SpanTermQuery::new("body", "brown")),
    );
    assert_eq!(searcher.count(&without_brown).unwrap(), 0);

    // Excluding "fox" (adjacent, not overlapping) leaves Doc A in.
    let without_fox = SpanNotQuery::new(
        Box::new(quick_brown()),
        Box::new(SpanTermQuery::new("body", "fox")),
    );
    assert_eq!(
        searcher.search(&without_fox, 10).unwrap().doc_ids(),
        vec![0]
    );
}

#[test]
fn span_containing_and_within_compare_nested_spans() {
    let searcher = build_searcher();

    // "quick brown" is a single two-position span, and only in Doc A.
    let phrase = || {
        Box::new(SpanNearQuery::new(vec![
            Box::new(SpanTermQuery::new("body", "quick")) as Box<dyn SpanQuery>,
            Box::new(SpanTermQuery::new("body", "brown")),
        ])) as Box<dyn SpanQuery>
    };
    let term = |text: &str| Box::new(SpanTermQuery::new("body", text)) as Box<dyn SpanQuery>;
    let docs = |query: &dyn Query| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // The phrase covers "quick", so the containing query keeps Doc A.
    let containing = SpanContainingQuery::new(phrase(), term("quick"));
    assert_eq!(docs(&containing), vec![0]);

    // Asking whether "quick" contains the phrase is false: the candidate span is
    // the narrower one and cannot cover the phrase.
    let reversed = SpanContainingQuery::new(term("quick"), phrase());
    assert!(docs(&reversed).is_empty());

    // SpanWithin returns the contained spans instead of the containing ones.
    let within = SpanWithinQuery::new(phrase(), term("quick"));
    assert_eq!(docs(&within), vec![0]);
    let reversed_within = SpanWithinQuery::new(term("quick"), phrase());
    assert!(docs(&reversed_within).is_empty());

    // Doc C repeats "quick" but never forms the phrase, so it never qualifies.
    let bare_quick = SpanTermQuery::new("body", "quick");
    assert_eq!(docs(&bare_quick), vec![0, 2]);
}

#[test]
fn span_first_keeps_spans_near_the_start() {
    let searcher = build_searcher();
    let docs = |query: &dyn Query| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // "the" occupies position 0 in Docs A and B, so its span ends at 1.
    let first_the = SpanFirstQuery::new(Box::new(SpanTermQuery::new("body", "the")), 1);
    assert_eq!(first_the.end(), 1);
    assert_eq!(docs(&first_the), vec![0, 1]);

    // A bound of zero admits nothing.
    let too_tight = SpanFirstQuery::new(Box::new(SpanTermQuery::new("body", "the")), 0);
    assert!(docs(&too_tight).is_empty());

    // Doc A's "quick" starts at position 1 and so ends at 2, escaping a bound of
    // 1; Doc C's first "quick" occupies position 0 and survives.
    let first_quick = SpanFirstQuery::new(Box::new(SpanTermQuery::new("body", "quick")), 1);
    assert_eq!(docs(&first_quick), vec![2]);
}

#[test]
fn field_masking_span_reports_a_different_field() {
    let searcher = build_searcher();

    // The masked query keeps "quick"'s spans but reports "title" as its field,
    // so length normalization reads the title norms instead of the body norms.
    let masked = FieldMaskingSpanQuery::new(Box::new(SpanTermQuery::new("body", "quick")), "title");
    assert_eq!(masked.field(), "title");
    assert!(masked.describe().contains("field=title"));

    let mut docs = searcher.search(&masked, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // Masking composes: the outer mask is the field the query reports over.
    let nested = FieldMaskingSpanQuery::new(
        Box::new(FieldMaskingSpanQuery::new(
            Box::new(SpanTermQuery::new("body", "quick")),
            "inner",
        )),
        "outer",
    );
    assert_eq!(nested.field(), "outer");
    assert_eq!(searcher.count(&nested).unwrap(), 2);
}

#[test]
fn numeric_range_query_filters_by_value() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for price in [5, 10, 15, 20] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::numeric("price", price));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Half-open interval [10, 20) keeps 10 and 15.
    let mid = NumericRangeQuery::new("price", Some(10), Some(20), true, false);
    let mut docs = searcher.search(&mid, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![1, 2]);

    // Unbounded above: everything from 15 inclusive.
    let high = NumericRangeQuery::new("price", Some(15), None, true, true);
    let mut docs = searcher.search(&high, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![2, 3]);

    // Excluding both bounds: only values strictly between 5 and 20.
    let open = NumericRangeQuery::new("price", Some(5), Some(20), false, false);
    let mut docs = searcher.search(&open, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![1, 2]);
}

#[test]
fn phrase_slop_allows_gaps() {
    let searcher = build_searcher();
    let terms = vec!["quick".to_string(), "jumps".to_string()];

    // "quick" and "jumps" are three positions apart in Doc A.
    let exact = PhraseQuery::new("body", terms.clone());
    assert_eq!(searcher.count(&exact).unwrap(), 0);

    let sloppy = PhraseQuery::new("body", terms).with_slop(2);
    assert_eq!(searcher.search(&sloppy, 10).unwrap().doc_ids(), vec![0]);

    // The query parser accepts the same syntax.
    let parser = QueryParser::new();
    let parsed = parser.parse("\"quick jumps\"~2").unwrap();
    assert_eq!(
        searcher.search(parsed.as_ref(), 10).unwrap().doc_ids(),
        vec![0]
    );
    let adjacent = parser.parse("\"quick jumps\"").unwrap();
    assert_eq!(searcher.count(adjacent.as_ref()).unwrap(), 0);
}

#[test]
fn pluggable_similarity_overrides_scoring() {
    use ruscene::search::{BM25Similarity, Similarity, TermStats};

    #[derive(Debug)]
    struct ConstantSimilarity;
    impl Similarity for ConstantSimilarity {
        fn idf(&self, _doc_freq: i64, _doc_count: i64) -> f32 {
            1.0
        }
        fn score(&self, _stats: &TermStats) -> f32 {
            1.0
        }
        fn clone_box(&self) -> Box<dyn Similarity> {
            Box::new(ConstantSimilarity)
        }
    }

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for body in ["fox fox", "fox"] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let reader = IndexReader::open(Box::new(directory)).unwrap();

    // BM25 gives the repeated term a higher score...
    let bm25 = IndexSearcher::with_similarity(reader.reopen().unwrap(), BM25Similarity::new());
    let ranked = bm25.search(&TermQuery::new("body", "fox"), 10).unwrap();
    assert!(ranked.score_docs[0].score > ranked.score_docs[1].score);

    // ...while a constant similarity scores every match the same.
    let constant = IndexSearcher::with_similarity(reader, ConstantSimilarity);
    let flat = constant.search(&TermQuery::new("body", "fox"), 10).unwrap();
    assert_eq!(flat.total_hits, 2);
    assert!(flat.score_docs.iter().all(|hit| hit.score == 1.0));
}

#[test]
fn search_after_pages_through_results() {
    let searcher = build_searcher();
    let query = MatchAllDocsQuery;

    let first = searcher.search(&query, 2).unwrap();
    assert_eq!(first.total_hits, 4);
    assert_eq!(first.len(), 2);
    assert!(first.max_score().is_some());

    let cursor = *first.score_docs.last().unwrap();
    let second = searcher.search_after(&query, &cursor, 2).unwrap();
    // The total is unchanged, but the second page excludes the first.
    assert_eq!(second.total_hits, 4);
    for hit in &first.score_docs {
        assert!(!second.doc_ids().contains(&hit.doc));
    }
    assert_eq!(first.len() + second.len(), 4);

    // Past the end is empty.
    let last = *second.score_docs.last().unwrap();
    let third = searcher.search_after(&query, &last, 2).unwrap();
    assert!(third.is_empty());
}

#[test]
fn search_sorted_after_pages_by_field() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for price in [30, 10, 20, 40] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::numeric("price", price));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let sort = Sort::by_numeric("price");
    let first = searcher
        .search_sorted(&MatchAllDocsQuery, 2, &sort)
        .unwrap();
    // Ascending price: 10 (doc 1), 20 (doc 2).
    assert_eq!(first.doc_ids(), vec![1, 2]);

    let cursor = *first.score_docs.last().unwrap();
    let second = searcher
        .search_sorted_after(&MatchAllDocsQuery, &cursor, 2, &sort)
        .unwrap();
    assert_eq!(second.doc_ids(), vec![0, 3]);
}

#[test]
fn multi_phrase_query_accepts_alternatives_per_position() {
    let searcher = build_searcher();

    // "quick" followed by either "brown" or "fox".
    let mut query = MultiPhraseQuery::new("body");
    query.add(0, ["quick"]);
    query.add(1, ["brown", "fox"]);
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);

    // An empty alternative set at any position matches nothing.
    let mut empty = MultiPhraseQuery::new("body");
    empty.add(0, ["quick"]);
    empty.add(1, Vec::<String>::new());
    assert_eq!(searcher.count(&empty).unwrap(), 0);

    // The chaining builder is equivalent to add().
    let chained = MultiPhraseQuery::new("body")
        .with_position(["quick"])
        .with_position(["brown", "fox"]);
    assert_eq!(searcher.count(&chained).unwrap(), 2);
}

#[test]
fn regexp_query_matches_terms_against_the_whole_term() {
    let searcher = build_searcher();

    // "b.own" matches "brown" (Docs A and D).
    let query = RegexpQuery::new("body", "b.own").unwrap();
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);

    // Alternation across two terms: "fox" (A, C) or "dog" (B).
    let query = RegexpQuery::new("body", "(fox|dog)").unwrap();
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 1, 2]);

    // Repetition: "qu+ick" matches "quick" only where it appears.
    let query = RegexpQuery::new("body", "qu+ick").unwrap();
    assert_eq!(searcher.count(&query).unwrap(), 2);

    // An invalid pattern is rejected.
    assert!(RegexpQuery::new("body", "[ab").is_err());

    // The query parser accepts the `/regex/` syntax too.
    let parser = QueryParser::new();
    let parsed = parser.parse("/b.own/").unwrap();
    let mut docs = searcher.search(parsed.as_ref(), 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);
}

#[test]
fn automaton_query_matches_terms_accepted_by_an_automaton() {
    use ruscene::util::automaton::Automaton;
    use ruscene::util::regexp;

    let searcher = build_searcher();

    // From a pattern: "b.own" matches "brown" (Docs A and D).
    let query = AutomatonQuery::new("body", regexp::compile("b.own").unwrap());
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 3]);

    // Alternation: "fox" (A, C) or "dog" (B).
    let query = AutomatonQuery::new("body", regexp::compile("(fox|dog)").unwrap());
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 1, 2]);

    // A term is matched whole, never as a prefix.
    let query = AutomatonQuery::new("body", regexp::compile("fox").unwrap());
    assert!(query.accepts("fox"));
    assert!(!query.accepts("foxes"));
    assert_eq!(query.field(), "body");
    assert_eq!(query.describe(), "body:automaton");

    // A hand-built automaton accepting only the single code point "x".
    let mut automaton = Automaton::new();
    let end = automaton.create_state();
    automaton.add_transition(0, end, 'x' as i32, 'x' as i32);
    automaton.set_accept(end, true);
    automaton.finish_state(0);
    let query = AutomatonQuery::new("body", automaton);
    assert!(query.accepts("x"));
    assert!(!query.accepts("fox"));
    assert_eq!(searcher.count(&query).unwrap(), 0);

    // An explicit description overrides the default.
    let described =
        AutomatonQuery::with_description("body", regexp::compile("b.own").unwrap(), "body:/b.own/");
    assert_eq!(described.describe(), "body:/b.own/");
}

#[test]
fn field_exists_query_matches_indexed_and_doc_value_fields() {
    let searcher = build_searcher();

    // Every document indexed `body`.
    assert_eq!(searcher.count(&FieldExistsQuery::new("body")).unwrap(), 4);

    // `title` is stored-only, so it is not an indexed term and does not match.
    assert_eq!(searcher.count(&FieldExistsQuery::new("title")).unwrap(), 0);

    // An unknown field matches nothing.
    assert_eq!(
        searcher.count(&FieldExistsQuery::new("missing")).unwrap(),
        0
    );

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for color in [Some("red"), None, Some("blue")] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        if let Some(color) = color {
            document.add(Field::sorted("color", color));
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    // Sorted doc value fields are detected through the doc value columns.
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let mut docs = searcher
        .search(&FieldExistsQuery::new("color"), 10)
        .unwrap()
        .doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);
}

#[test]
fn built_in_similarity_models_score_differently() {
    use ruscene::search::{BooleanSimilarity, ClassicSimilarity};

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for body in ["fox fox fox", "fox once"] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let reader = IndexReader::open(Box::new(directory)).unwrap();

    // Boolean scoring ignores term frequency: both docs score the same.
    let boolean =
        IndexSearcher::with_similarity(reader.reopen().unwrap(), BooleanSimilarity::new());
    let flat = boolean.search(&TermQuery::new("body", "fox"), 10).unwrap();
    assert_eq!(flat.total_hits, 2);
    assert!(flat.score_docs.iter().all(|hit| hit.score == 1.0));

    // Classic scoring favors the higher term frequency.
    let classic = IndexSearcher::with_similarity(reader, ClassicSimilarity::new());
    let ranked = classic.search(&TermQuery::new("body", "fox"), 10).unwrap();
    assert_eq!(ranked.score_docs[0].doc, 0);
    assert!(ranked.score_docs[0].score > ranked.score_docs[1].score);
}

#[test]
fn boosting_query_demotes_or_promotes_context_matches() {
    use ruscene::search::BoostingQuery;

    // Two equally scored "fox" documents; the second also matches the context,
    // and a third document matches only the context.
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for body in ["fox brown", "fox quick", "quick brown"] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let plain = searcher.search(&TermQuery::new("body", "fox"), 10).unwrap();
    assert_eq!(plain.total_hits, 2);
    assert!((plain.score_docs[0].score - plain.score_docs[1].score).abs() < 1e-6);

    // Demote context matches with a negative boost: doc 1 loses to doc 0.
    let demote = BoostingQuery::new(
        Box::new(TermQuery::new("body", "fox")),
        Box::new(TermQuery::new("body", "quick")),
    )
    .with_boost(-2.0);
    let ranked = searcher.search(&demote, 10).unwrap();
    assert_eq!(ranked.total_hits, 2);
    assert_eq!(ranked.score_docs[0].doc, 0);

    // Promote context matches: doc 1 comes out on top.
    let promote = BoostingQuery::new(
        Box::new(TermQuery::new("body", "fox")),
        Box::new(TermQuery::new("body", "quick")),
    )
    .with_boost(5.0);
    let ranked = searcher.search(&promote, 10).unwrap();
    assert_eq!(ranked.score_docs[0].doc, 1);

    // A document that matches only the context is never returned.
    let only_context = BoostingQuery::new(
        Box::new(TermQuery::new("body", "fox")),
        Box::new(TermQuery::new("body", "quick")),
    );
    let ranked = searcher.search(&only_context, 10).unwrap();
    assert_eq!(ranked.total_hits, 2);
    assert!(!ranked.doc_ids().contains(&2));
}

#[test]
fn sorted_set_facets_count_distinct_values_per_document() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::text("body", "item"));
    first.add(Field::sorted_set("tag", "red"));
    first.add(Field::sorted_set("tag", "blue"));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "item"));
    second.add(Field::sorted_set("tag", "red"));
    second.add(Field::sorted_set("tag", "red"));
    second.add(Field::sorted_set("tag", "green"));
    writer.add_document(second).unwrap();

    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let counts = searcher
        .sorted_set_facet_counts(&MatchAllDocsQuery, "tag")
        .unwrap();
    // "red" appears in both docs but is counted once per document.
    assert_eq!(counts.count("red"), 2);
    assert_eq!(counts.count("blue"), 1);
    assert_eq!(counts.count("green"), 1);
    assert_eq!(counts.len(), 3);
}

/// Adds a document carrying an `Author` facet field at `path`.
fn add_facet(writer: &mut IndexWriter, path: &[&str]) {
    let mut document = Document::new();
    document.add(Field::text("body", "doc"));
    document.add(FacetField::new("Author", path.iter().copied()).to_field());
    writer.add_document(document).unwrap();
}

/// An index with an `Author` dimension: two `Bob` leaves, one `Bob/Junior`,
/// one `Alice` and one `Carol/Junior`.
fn build_faceted_searcher() -> IndexSearcher {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for path in [
        &["Bob"][..],
        &["Bob", "Junior"],
        &["Bob"],
        &["Alice"],
        &["Carol", "Junior"],
    ] {
        add_facet(&mut writer, path);
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
}

#[test]
fn facets_count_dimension_paths() {
    let searcher = build_faceted_searcher();
    let counts = FacetCounts::from_query(&searcher, &MatchAllDocsQuery, "Author", false).unwrap();

    assert_eq!(counts.dimension(), "Author");
    assert_eq!(counts.count(&["Bob"]), 2);
    assert_eq!(counts.count(&["Alice"]), 1);
    assert_eq!(counts.count(&["Bob", "Junior"]), 1);
    assert_eq!(counts.count(&["Carol", "Junior"]), 1);
    assert_eq!(counts.count(&["Nobody"]), 0);

    // Top-level children, highest count first, ties by path. `Carol` only
    // appears as the deeper path `Carol/Junior`, so it is not a child of root.
    assert_eq!(
        counts.top_children(&[], 10),
        vec![(vec!["Bob".to_string()], 2), (vec!["Alice".to_string()], 1),]
    );

    // `Bob` has one child path, and its own count is 2.
    let result = counts.result(&["Bob"]);
    assert_eq!(result.value, 2);
    assert_eq!(result.child_count, 1);
    assert_eq!(result.path, vec!["Bob".to_string()]);
}

#[test]
fn hierarchical_facets_roll_up_to_ancestors() {
    let searcher = build_faceted_searcher();
    let counts = FacetCounts::from_query(&searcher, &MatchAllDocsQuery, "Author", true).unwrap();

    // Leaves keep their own counts.
    assert_eq!(counts.count(&["Bob", "Junior"]), 1);
    assert_eq!(counts.count(&["Carol", "Junior"]), 1);
    // `Bob` counts its own two documents plus its child's roll-up.
    assert_eq!(counts.count(&["Bob"]), 3);
    assert_eq!(counts.count(&["Carol"]), 1);
    // The root counts every document once.
    assert_eq!(counts.count(&[]), 5);

    let root = counts.result(&[]);
    assert_eq!(root.value, 5);
    assert_eq!(root.child_count, 3);
    assert_eq!(
        counts.top_children(&[], 2),
        vec![(vec!["Bob".to_string()], 3), (vec!["Alice".to_string()], 1),]
    );
}

#[test]
fn collectors_receive_query_hits() {
    use ruscene::search::{CachingCollector, MaxScoreCollector, TimeLimitingCollector};

    let searcher = build_searcher();

    let mut max = MaxScoreCollector::new();
    searcher.collect(&MatchAllDocsQuery, &mut max).unwrap();
    assert_eq!(max.count(), 4);
    assert!(max.max_score() > 0.0);

    let mut cache = CachingCollector::new();
    searcher
        .collect(&TermQuery::new("body", "fox"), &mut cache)
        .unwrap();
    assert_eq!(cache.hits().len(), 2);

    // A zero time budget stops collection after the first hit.
    let mut limited = TimeLimitingCollector::new(
        ruscene::search::TotalHitCountCollector::new(),
        std::time::Duration::ZERO,
    );
    searcher.collect(&MatchAllDocsQuery, &mut limited).unwrap();
    assert_eq!(limited.into_inner().count(), 1);
}

#[test]
fn sort_by_sorted_set_doc_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first = Document::new();
    first.add(Field::text("body", "item"));
    first.add(Field::sorted_set("tag", "b"));
    first.add(Field::sorted_set("tag", "d"));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "item"));
    second.add(Field::sorted_set("tag", "a"));
    writer.add_document(second).unwrap();

    let mut third = Document::new();
    third.add(Field::text("body", "item"));
    writer.add_document(third).unwrap();

    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Ascending by each doc's greatest value; missing values sort first.
    let docs = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_sorted_set("tag"))
        .unwrap();
    assert_eq!(docs.doc_ids(), vec![2, 1, 0]);

    // Reversed: greatest values first, missing last.
    let docs = searcher
        .search_sorted(
            &MatchAllDocsQuery,
            10,
            &Sort::by_sorted_set("tag").reversed(),
        )
        .unwrap();
    assert_eq!(docs.doc_ids(), vec![0, 1, 2]);
}

#[test]
fn sort_by_sorted_numeric_doc_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    // Doc 0's values: min 10, max 30.
    let mut first = Document::new();
    first.add(Field::text("body", "item"));
    first.add(Field::sorted_numeric("price", 10));
    first.add(Field::sorted_numeric("price", 30));
    writer.add_document(first).unwrap();

    // Doc 1's values: min 20, max 25.
    let mut second = Document::new();
    second.add(Field::text("body", "item"));
    second.add(Field::sorted_numeric("price", 20));
    second.add(Field::sorted_numeric("price", 25));
    writer.add_document(second).unwrap();

    // Doc 2 has no price: its sort value defaults to 0.
    let mut third = Document::new();
    third.add(Field::text("body", "item"));
    writer.add_document(third).unwrap();

    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // SortedNumericSortField's default selector is the maximum value, so the
    // docs order by 30, 25 and the missing value's 0.
    let docs = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_sorted_numeric("price"))
        .unwrap();
    assert_eq!(docs.doc_ids(), vec![2, 1, 0]);

    // The minimum selector orders by 10, 20 and 0.
    let sort = Sort::with_fields(vec![SortField::SortedNumeric {
        field: "price".to_string(),
        max: false,
        reverse: false,
    }]);
    let docs = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &sort)
        .unwrap();
    assert_eq!(docs.doc_ids(), vec![2, 0, 1]);

    // Reversed puts the greatest maximum first and the missing value last.
    let docs = searcher
        .search_sorted(
            &MatchAllDocsQuery,
            10,
            &Sort::by_sorted_numeric("price").reversed(),
        )
        .unwrap();
    assert_eq!(docs.doc_ids(), vec![0, 1, 2]);
}

#[test]
fn numeric_range_query_uses_the_points_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Long points with negatives, duplicates and the i64 extremes: doc ids are
    // positional, so doc 5 holds i64::MIN and doc 6 holds i64::MAX.
    for stamp in [-100i64, 0, 0, 50, 100, i64::MIN, i64::MAX] {
        let mut document = Document::new();
        document.add(Field::long_point("stamp", stamp));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // The field is points-backed and single-dimensional: the BKD path answers.
    let config = searcher.reader().points_config("stamp").unwrap();
    assert_eq!((config.num_dims, config.bytes_per_dim), (1, 8));

    let docs = |query: &NumericRangeQuery| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // Inclusive both ends: every value from -100 through 100.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "stamp",
            Some(-100),
            Some(100),
            true,
            true
        )),
        vec![0, 1, 2, 3, 4]
    );
    // Exclusive both ends: the two zeros and 50.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "stamp",
            Some(-100),
            Some(100),
            false,
            false
        )),
        vec![1, 2, 3]
    );
    // Exclusive min only.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "stamp",
            Some(-100),
            Some(100),
            false,
            true
        )),
        vec![1, 2, 3, 4]
    );
    // Exclusive max only.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "stamp",
            Some(-100),
            Some(100),
            true,
            false
        )),
        vec![0, 1, 2, 3]
    );
    // Unbounded min.
    assert_eq!(
        docs(&NumericRangeQuery::new("stamp", None, Some(0), true, true)),
        vec![0, 1, 2, 5]
    );
    // Unbounded max.
    assert_eq!(
        docs(&NumericRangeQuery::new("stamp", Some(0), None, true, true)),
        vec![1, 2, 3, 4, 6]
    );
    // Unbounded on both ends matches every document.
    assert_eq!(
        docs(&NumericRangeQuery::new("stamp", None, None, true, true)),
        vec![0, 1, 2, 3, 4, 5, 6]
    );
    // The i64 extremes are reachable.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "stamp",
            Some(i64::MIN),
            Some(i64::MIN),
            true,
            true
        )),
        vec![5]
    );
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "stamp",
            Some(i64::MAX),
            Some(i64::MAX),
            true,
            true
        )),
        vec![6]
    );
    // An exclusive bound at an extreme overflows: nothing matches.
    assert!(
        docs(&NumericRangeQuery::new(
            "stamp",
            Some(i64::MAX),
            None,
            false,
            true
        ))
        .is_empty()
    );
    assert!(
        docs(&NumericRangeQuery::new(
            "stamp",
            None,
            Some(i64::MIN),
            true,
            false
        ))
        .is_empty()
    );
}

#[test]
fn float_point_range_query_uses_the_points_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Doc ids are positional: -2.5, -0.0, 0.0, 1.5, 3.5, +inf.
    for value in [-2.5f32, -0.0, 0.0, 1.5, 3.5, f32::INFINITY] {
        let mut document = Document::new();
        document.add(Field::float_point("score", value));
        writer.add_document(document).unwrap();
    }
    // A long points field the 4-byte float query must never match.
    let mut long_document = Document::new();
    long_document.add(Field::long_point("big", 5));
    writer.add_document(long_document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let config = searcher.reader().points_config("score").unwrap();
    assert_eq!((config.num_dims, config.bytes_per_dim), (1, 4));

    let docs = |query: &FloatPointRangeQuery| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // Inclusive both ends.
    assert_eq!(
        docs(&FloatPointRangeQuery::new(
            "score",
            Some(-2.5),
            Some(3.5),
            true,
            true
        )),
        vec![0, 1, 2, 3, 4]
    );
    // Exclusive both ends drops the endpoints; -0.0 sorts just above -2.5 and
    // so survives.
    assert_eq!(
        docs(&FloatPointRangeQuery::new(
            "score",
            Some(-2.5),
            Some(3.5),
            false,
            false
        )),
        vec![1, 2, 3]
    );
    // Unbounded min reaches -infinity to 0.0 inclusive.
    assert_eq!(
        docs(&FloatPointRangeQuery::new(
            "score",
            None,
            Some(0.0),
            true,
            true
        )),
        vec![0, 1, 2]
    );
    // The positive infinity point is reachable.
    assert_eq!(
        docs(&FloatPointRangeQuery::new(
            "score",
            Some(f32::INFINITY),
            Some(f32::INFINITY),
            true,
            true
        )),
        vec![5]
    );
    // A 4-byte float query answers only 4-byte fields: a missing field and an
    // 8-byte long points field both match nothing.
    assert!(
        docs(&FloatPointRangeQuery::new(
            "missing", None, None, true, true
        ))
        .is_empty()
    );
    assert!(docs(&FloatPointRangeQuery::new("big", None, None, true, true)).is_empty());
}

#[test]
fn double_point_range_query_uses_the_points_index() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [-1.25f64, 0.0, 2.5, 2.5, f64::INFINITY] {
        let mut document = Document::new();
        document.add(Field::double_point("value", value));
        writer.add_document(document).unwrap();
    }
    // A 4-byte int points field must not answer a double (8-byte) query.
    let mut int_document = Document::new();
    int_document.add(Field::int_point("small", 7));
    writer.add_document(int_document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let config = searcher.reader().points_config("value").unwrap();
    assert_eq!((config.num_dims, config.bytes_per_dim), (1, 8));

    let docs = |query: &DoublePointRangeQuery| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    assert_eq!(
        docs(&DoublePointRangeQuery::new(
            "value",
            Some(-1.25),
            Some(2.5),
            true,
            true
        )),
        vec![0, 1, 2, 3]
    );
    // Exclusive max drops both 2.5s.
    assert_eq!(
        docs(&DoublePointRangeQuery::new(
            "value",
            None,
            Some(2.5),
            true,
            false
        )),
        vec![0, 1]
    );
    // An 8-byte double query answers only 8-byte fields.
    assert!(docs(&DoublePointRangeQuery::new("small", None, None, true, true)).is_empty());
}

#[test]
fn int_point_range_clamps_to_the_field_width() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Negative, zero, positive and both i32 extremes.
    for age in [-5i32, 0, 7, i32::MIN, i32::MAX] {
        let mut document = Document::new();
        document.add(Field::int_point("age", age));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    assert_eq!(
        searcher
            .reader()
            .points_config("age")
            .unwrap()
            .bytes_per_dim,
        4
    );

    let docs = |query: &NumericRangeQuery| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // The i32 extremes are reachable.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(i64::from(i32::MIN)),
            Some(i64::from(i32::MIN)),
            true,
            true,
        )),
        vec![3]
    );
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(i64::from(i32::MAX)),
            Some(i64::from(i32::MAX)),
            true,
            true,
        )),
        vec![4]
    );

    // Bounds wider than i32 clamp to the field width: every document matches.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(i64::MIN),
            Some(i64::MAX),
            true,
            true
        )),
        vec![0, 1, 2, 3, 4]
    );
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(-3_000_000_000),
            Some(3_000_000_000),
            true,
            true,
        )),
        vec![0, 1, 2, 3, 4]
    );

    // A range wholly outside the i32 range matches nothing.
    assert!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(3_000_000_000),
            None,
            true,
            true
        ))
        .is_empty()
    );
    assert!(
        docs(&NumericRangeQuery::new(
            "age",
            None,
            Some(-3_000_000_000),
            true,
            true
        ))
        .is_empty()
    );

    // A range with BOTH bounds wholly above i32 must not collapse onto the
    // upper extreme (which would falsely match i32::MAX): it is empty.
    assert!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(3_000_000_000),
            Some(4_000_000_000),
            true,
            true
        ))
        .is_empty()
    );
    // Symmetric: both bounds wholly below i32 must not collapse onto the lower
    // extreme (which would falsely match i32::MIN): it is empty.
    assert!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(-4_000_000_000),
            Some(-3_000_000_000),
            true,
            true
        ))
        .is_empty()
    );

    // A range that only partly overlaps after clamping keeps the in-range docs.
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "age",
            Some(-3_000_000_000),
            Some(0),
            true,
            true,
        )),
        vec![0, 1, 3]
    );
}

#[test]
fn numeric_range_query_falls_back_to_doc_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // `Field::numeric` carries doc values but no points index, so this field
    // exercises the scan fallback. Doc 1 and doc 2 share the value 10.
    for price in [5i64, 10, 10, 15, 20] {
        let mut document = Document::new();
        document.add(Field::numeric("price", price));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    assert!(searcher.reader().points_config("price").is_none());

    let docs = |query: &NumericRangeQuery| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    assert_eq!(
        docs(&NumericRangeQuery::new(
            "price",
            Some(10),
            Some(20),
            true,
            true
        )),
        vec![1, 2, 3, 4]
    );
    assert_eq!(
        docs(&NumericRangeQuery::new(
            "price",
            Some(10),
            Some(20),
            false,
            false
        )),
        vec![3]
    );
    assert_eq!(
        docs(&NumericRangeQuery::new("price", None, Some(10), true, true)),
        vec![0, 1, 2]
    );
    assert_eq!(
        docs(&NumericRangeQuery::new("price", Some(15), None, true, true)),
        vec![3, 4]
    );
}

#[test]
fn numeric_sort_uses_points_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Points fields without doc values. Doc ids are positional: the i32 extremes
    // land on docs 2 and 3, the i64 extremes on docs 1 and 2.
    let corpus = [
        (-5i32, 0i64),
        (7, i64::MIN),
        (i32::MIN, i64::MAX),
        (i32::MAX, -1),
        (0, 42),
    ];
    for (age, stamp) in corpus {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::int_point("age", age));
        document.add(Field::long_point("stamp", stamp));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Both fields are points-backed and single-dimensional: sorting reads points.
    assert_eq!(searcher.reader().points_config("age").unwrap().num_dims, 1);
    assert_eq!(
        searcher
            .reader()
            .points_config("stamp")
            .unwrap()
            .bytes_per_dim,
        8
    );

    // The 4-byte sortable decoding preserves signed order: negatives do not
    // invert, and the i32 extremes round-trip to their true values.
    assert_eq!(
        searcher.reader().numeric_sort_value(2, "age"),
        Some(i64::from(i32::MIN))
    );
    assert_eq!(
        searcher.reader().numeric_sort_value(3, "age"),
        Some(i64::from(i32::MAX))
    );
    let ages = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("age"))
        .unwrap()
        .doc_ids();
    // Ascending: i32::MIN (2), -5 (0), 0 (4), 7 (1), i32::MAX (3).
    assert_eq!(ages, vec![2, 0, 4, 1, 3]);
    let reversed = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("age").reversed())
        .unwrap()
        .doc_ids();
    assert_eq!(reversed, vec![3, 1, 4, 0, 2]);

    // The 8-byte sortable decoding preserves signed order too.
    assert_eq!(
        searcher.reader().numeric_sort_value(1, "stamp"),
        Some(i64::MIN)
    );
    assert_eq!(
        searcher.reader().numeric_sort_value(2, "stamp"),
        Some(i64::MAX)
    );
    let stamps = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("stamp"))
        .unwrap()
        .doc_ids();
    // Ascending: i64::MIN (1), -1 (3), 0 (0), 42 (4), i64::MAX (2).
    assert_eq!(stamps, vec![1, 3, 0, 4, 2]);
}

#[test]
fn numeric_sort_prefers_doc_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Every document carries a conflicting point and numeric doc value. The
    // numeric field is added first so the field declares doc values; the point
    // then shares the field number. Doc values are expected to win:
    // doc 0 point 50 vs value 100, doc 1 point 10 vs value 20,
    // doc 2 point 30 vs value 5.
    for (point, value) in [(50i32, 100i64), (10, 20), (30, 5)] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::numeric("rank", value));
        document.add(Field::int_point("rank", point));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // The reader helper reads doc values, not points.
    assert_eq!(searcher.reader().numeric_sort_value(0, "rank"), Some(100));
    assert_eq!(searcher.reader().numeric_sort_value(1, "rank"), Some(20));

    // Ascending by doc value: 5 (2), 20 (1), 100 (0). Sorting by the points
    // (30, 10, 50) would instead give 10 (1), 30 (2), 50 (0).
    let docs = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("rank"))
        .unwrap()
        .doc_ids();
    assert_eq!(docs, vec![2, 1, 0]);
}

#[test]
fn numeric_sort_multi_value_uses_min_both_directions() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Doc 0 has three points (10, 20, 30); doc 1 has one (15).
    let mut first = Document::new();
    first.add(Field::text("body", "item"));
    first.add(Field::int_point("v", 10));
    first.add(Field::int_point("v", 20));
    first.add(Field::int_point("v", 30));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "item"));
    second.add(Field::int_point("v", 15));
    writer.add_document(second).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Each document contributes its minimum (10 and 15) in both directions.
    let ascending = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("v"))
        .unwrap()
        .doc_ids();
    assert_eq!(ascending, vec![0, 1]);

    // Descending only reverses the documents: doc 0 still keys on its minimum
    // 10, so doc 1 (15) comes first. Keying on the maximum would put doc 0 first.
    let descending = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("v").reversed())
        .unwrap()
        .doc_ids();
    assert_eq!(descending, vec![1, 0]);
}

#[test]
fn numeric_sort_missing_defaults_to_zero() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Doc 0: 0. Doc 1: missing. Doc 2: 5. Doc 3: -5. Doc 4: missing.
    for value in [Some(0i32), None, Some(5), Some(-5), None] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        if let Some(value) = value {
            document.add(Field::int_point("n", value));
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Missing documents are treated as 0 and interleave with the real zero,
    // ordered by document id: -5 (3), then 0 (0), missing (1), missing (4),
    // then 5 (2). They are not segregated before or after the present values.
    let docs = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("n"))
        .unwrap()
        .doc_ids();
    assert_eq!(docs, vec![3, 0, 1, 4, 2]);
}

#[test]
fn search_sorted_after_pages_points_field() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for price in [30i32, 10, 20, 40] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::int_point("price", price));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let sort = Sort::by_numeric("price");
    let all = searcher
        .search_sorted(&MatchAllDocsQuery, 10, &sort)
        .unwrap();
    // Ascending price: 10 (doc 1), 20 (doc 2), 30 (doc 0), 40 (doc 3).
    assert_eq!(all.doc_ids(), vec![1, 2, 0, 3]);

    let first = searcher
        .search_sorted(&MatchAllDocsQuery, 2, &sort)
        .unwrap();
    assert_eq!(first.doc_ids(), vec![1, 2]);

    let cursor = *first.score_docs.last().unwrap();
    let second = searcher
        .search_sorted_after(&MatchAllDocsQuery, &cursor, 2, &sort)
        .unwrap();
    // The next page continues strictly after the cursor, in the same order.
    assert_eq!(second.doc_ids(), vec![0, 3]);

    // Paging agrees with the full sorted order.
    assert_eq!([first.doc_ids(), second.doc_ids()].concat(), all.doc_ids());
}

#[test]
fn knn_float_vector_query_returns_the_nearest_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let corpus = [[1.0f32, 0.0], [0.0, 1.0], [2.0, 0.0], [0.0, 3.0]];
    for vector in corpus {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::vector(
            "v",
            &vector,
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Euclidean distance to [1, 0]: doc 0 is exact, then docs 2, 1 and 3 by
    // increasing distance.
    let top = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![1.0, 0.0], 2), 10)
        .unwrap();
    assert_eq!(top.doc_ids(), vec![0, 2]);
    assert!(top.score_docs[0].score > top.score_docs[1].score);

    // A larger k returns the whole set in score order.
    let all = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![1.0, 0.0], 4), 10)
        .unwrap();
    assert_eq!(all.doc_ids(), vec![0, 2, 1, 3]);

    // k = 0 matches nothing.
    assert_eq!(
        searcher
            .search(&KnnFloatVectorQuery::new("v", vec![1.0, 0.0], 0), 10)
            .unwrap()
            .total_hits,
        0
    );

    // A field with no vectors matches nothing.
    assert_eq!(
        searcher
            .search(&KnnFloatVectorQuery::new("body", vec![1.0, 0.0], 3), 10)
            .unwrap()
            .total_hits,
        0
    );
}

#[test]
fn knn_byte_vector_query_uses_integer_similarity() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Byte samples, including negatives, indexed with dot-product similarity.
    let corpus: [[i8; 3]; 4] = [[100, 100, 0], [-100, -100, 0], [1, 2, 3], [0, 0, 0]];
    for (index, vector) in corpus.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::byte_vector(
            "v",
            vector,
            VectorSimilarityFunction::DotProduct,
        ));
        document.add(Field::string(
            "tag",
            if index % 2 == 0 { "keep" } else { "drop" },
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Lucene's byte dot product is `0.5 + dot / (dims * 2^15)`, centred on 0.5
    // rather than a raw product: doc 0 scores highest, then the small positive
    // vector, the zero vector, and finally the negative vector below 0.5.
    let query = vec![100i8, 100, 0];
    let top = searcher
        .search(&KnnByteVectorQuery::new("v", query.clone(), 2), 10)
        .unwrap();
    assert_eq!(top.doc_ids(), vec![0, 2]);
    assert!((top.score_docs[0].score - (0.5 + 20000.0 / 98304.0)).abs() < 1e-6);
    assert!(top.score_docs[0].score > top.score_docs[1].score);

    let all = searcher
        .search(&KnnByteVectorQuery::new("v", query.clone(), 4), 10)
        .unwrap();
    assert_eq!(all.doc_ids(), vec![0, 2, 3, 1]);
    assert_eq!(all.score_docs[2].score, 0.5);
    assert!(all.score_docs[3].score < 0.5);

    // A filter restricts the candidates, and the graph walk still finds the
    // surviving nearest document.
    let filtered = searcher
        .search(
            &KnnByteVectorQuery::new("v", query.clone(), 4)
                .with_filter(TermQuery::new("tag", "keep")),
            10,
        )
        .unwrap();
    assert_eq!(filtered.doc_ids(), vec![0, 2]);

    // k = 0 and a field with no vectors match nothing.
    assert_eq!(
        searcher
            .search(&KnnByteVectorQuery::new("v", vec![1i8, 0, 0], 0), 10)
            .unwrap()
            .total_hits,
        0
    );
    assert_eq!(
        searcher
            .search(&KnnByteVectorQuery::new("missing", vec![1i8, 0, 0], 3), 10)
            .unwrap()
            .total_hits,
        0
    );
}

#[test]
fn knn_float16_vector_query_uses_the_field_similarity() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Half samples that are exactly representable, indexed with dot product.
    let corpus: [[f32; 2]; 4] = [[1.0, 0.0], [0.5, 0.0], [3.0, 0.0], [-1.0, 0.0]];
    for (index, vector) in corpus.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::float16_vector(
            "v",
            vector,
            VectorSimilarityFunction::DotProduct,
        ));
        document.add(Field::string(
            "tag",
            if index % 2 == 0 { "keep" } else { "drop" },
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // The half path compares widened samples with the float arithmetic, so the
    // ordering and the raw dot-product scores match the float field.
    let query = vec![1.0f32, 0.0];
    let top = searcher
        .search(&KnnFloat16VectorQuery::new("v", query.clone(), 3), 10)
        .unwrap();
    assert_eq!(top.doc_ids(), vec![2, 0, 1]);
    assert!((top.score_docs[0].score - 3.0).abs() < 1e-6);
    assert!((top.score_docs[1].score - 1.0).abs() < 1e-6);
    assert!((top.score_docs[2].score - 0.5).abs() < 1e-6);

    // A filter restricts the candidates.
    let filtered = searcher
        .search(
            &KnnFloat16VectorQuery::new("v", query.clone(), 4)
                .with_filter(TermQuery::new("tag", "keep")),
            10,
        )
        .unwrap();
    assert_eq!(filtered.doc_ids(), vec![2, 0]);

    // A query sample is narrowed to a half before scoring, so 2049 behaves as
    // its even neighbour 2048: both docs tie and document order breaks it.
    let quantized = searcher
        .search(&KnnFloat16VectorQuery::new("v", vec![2049.0, 0.0], 4), 10)
        .unwrap();
    let deferred = searcher
        .search(&KnnFloat16VectorQuery::new("v", vec![2048.0, 0.0], 4), 10)
        .unwrap();
    assert_eq!(quantized.doc_ids(), deferred.doc_ids());
    assert_eq!(quantized.score_docs, deferred.score_docs);

    // k = 0 and a field with no vectors match nothing.
    assert_eq!(
        searcher
            .search(&KnnFloat16VectorQuery::new("v", vec![1.0, 0.0], 0), 10)
            .unwrap()
            .total_hits,
        0
    );
    assert_eq!(
        searcher
            .search(
                &KnnFloat16VectorQuery::new("missing", vec![1.0, 0.0], 3),
                10
            )
            .unwrap()
            .total_hits,
        0
    );

    // A query whose length differs from the field is an error.
    assert!(
        searcher
            .search(&KnnFloat16VectorQuery::new("v", vec![1.0, 0.0, 0.0], 3), 10)
            .is_err()
    );
}

#[test]
fn knn_float_vector_query_uses_the_field_similarity() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for vector in [[1.0f32, 0.0], [0.5, 0.0], [3.0, 0.0]] {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &vector,
            VectorSimilarityFunction::DotProduct,
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Dot product with [1, 0] is the first component: 3.0, 1.0, 0.5.
    let top = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![1.0, 0.0], 3), 10)
        .unwrap();
    assert_eq!(top.doc_ids(), vec![2, 0, 1]);
}

#[test]
fn knn_float_vector_query_rejects_wrong_dimensions() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let mut document = Document::new();
    document.add(Field::vector(
        "v",
        &[1.0, 2.0],
        VectorSimilarityFunction::Euclidean,
    ));
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let query = KnnFloatVectorQuery::new("v", vec![1.0, 2.0, 3.0], 1);
    assert!(searcher.search(&query, 10).is_err());
}

/// Deterministic pseudo-random vectors for the KNN tests.
fn pseudo_random_vectors(count: usize, dims: usize, seed: u64) -> Vec<Vec<f32>> {
    let mut state = seed | 1;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mut vector = Vec::with_capacity(dims);
        for _ in 0..dims {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let bits = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
            vector.push(((bits >> 40) as f32) / ((1u64 << 24) as f32) * 2.0 - 1.0);
        }
        out.push(vector);
    }
    out
}

/// The Euclidean similarity, matching `VectorSimilarityFunction::Euclidean`.
fn euclidean_similarity(a: &[f32], b: &[f32]) -> f32 {
    let sum_sq: f32 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
    1.0 / (1.0 + sum_sq)
}

#[test]
fn graph_backed_knn_matches_brute_force() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let vectors = pseudo_random_vectors(40, 4, 0x1234_5678);
    for vector in &vectors {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            vector,
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
    }
    // A commit writes a `.vex` graph, so the query takes the graph path.
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let query = vec![0.3f32, -0.2, 0.1, 0.05];
    let k = 5;
    // Rank the brute-force scores the same way the searcher does.
    let mut ranked: Vec<(i32, f32)> = vectors
        .iter()
        .enumerate()
        .map(|(doc, vector)| (doc as i32, euclidean_similarity(vector, &query)))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let expected_docs: Vec<i32> = ranked.iter().take(k).map(|&(doc, _)| doc).collect();

    let top = searcher
        .search(&KnnFloatVectorQuery::new("v", query, k), 10)
        .unwrap();
    assert_eq!(top.doc_ids(), expected_docs);
}

#[test]
fn graph_backed_knn_spans_segments() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in [0.0f32, 1.0, 2.0] {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value, 0.0],
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    for value in [3.0f32, 4.0, 5.0] {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value, 0.0],
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 2);
    let searcher = IndexSearcher::new(reader);

    // The global top four come from both segments, in nearest-first order.
    let top = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 4), 10)
        .unwrap();
    assert_eq!(top.doc_ids(), vec![0, 1, 2, 3]);
    assert_eq!(top.total_hits, 4);

    let all = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 6), 10)
        .unwrap();
    assert_eq!(all.doc_ids(), vec![0, 1, 2, 3, 4, 5]);

    let best = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 1), 10)
        .unwrap();
    assert_eq!(best.doc_ids(), vec![0]);
}

#[test]
fn knn_excludes_deleted_documents() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in 0..6 {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value as f32, 0.0],
            VectorSimilarityFunction::Euclidean,
        ));
        let tag = if value % 2 == 0 { "keep" } else { "drop" };
        document.add(Field::string("tag", tag));
        writer.add_document(document).unwrap();
    }
    writer.delete_documents("tag", "drop");
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Only the even-numbered documents survive; doc 1 and 3 are dropped.
    let top = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 6), 10)
        .unwrap();
    assert_eq!(top.doc_ids(), vec![0, 2, 4]);
}

#[test]
fn knn_ef_search_is_configurable() {
    let query = KnnFloatVectorQuery::new("v", vec![1.0, 0.0], 3);
    assert_eq!(query.field(), "v");
    assert_eq!(query.k(), 3);
    assert_eq!(query.query_vector(), &[1.0, 0.0]);
    assert_eq!(query.ef_search(), DEFAULT_EF_SEARCH);

    let tuned = query.with_ef_search(20);
    assert_eq!(tuned.ef_search(), 20);
}

#[test]
fn knn_filter_restricts_candidates() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for value in 0..8 {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value as f32, 0.0],
            VectorSimilarityFunction::Euclidean,
        ));
        let tag = if value % 2 == 0 { "even" } else { "odd" };
        document.add(Field::string("tag", tag));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Unfiltered, the nearest three to the origin are docs 0, 1 and 2.
    let all = searcher
        .search(&KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 3), 10)
        .unwrap();
    assert_eq!(all.doc_ids(), vec![0, 1, 2]);

    // Filtering to the odd documents skips the nearer even docs.
    let odd =
        KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 3).with_filter(TermQuery::new("tag", "odd"));
    assert!(odd.filter().is_some());
    assert!(odd.describe().contains("filter="));
    let top = searcher.search(&odd, 10).unwrap();
    assert_eq!(top.doc_ids(), vec![1, 3, 5]);

    // A filter that matches nothing yields no hits.
    let none = KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 3)
        .with_filter(TermQuery::new("tag", "absent"));
    assert_eq!(searcher.search(&none, 10).unwrap().total_hits, 0);
}

#[test]
fn knn_filter_spans_segments() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Two segments; only the first carries "keep" documents.
    for value in 0..3 {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value as f32, 0.0],
            VectorSimilarityFunction::Euclidean,
        ));
        document.add(Field::string("tag", "keep"));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    for value in 3..6 {
        let mut document = Document::new();
        document.add(Field::vector(
            "v",
            &[value as f32, 0.0],
            VectorSimilarityFunction::Euclidean,
        ));
        document.add(Field::string("tag", "drop"));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();

    let reader = IndexReader::open(Box::new(directory)).unwrap();
    assert_eq!(reader.num_segments(), 2);
    let searcher = IndexSearcher::new(reader);

    // Only the first segment's documents survive the filter.
    let keep =
        KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 3).with_filter(TermQuery::new("tag", "keep"));
    assert_eq!(searcher.search(&keep, 10).unwrap().doc_ids(), vec![0, 1, 2]);

    // A filter admitting only the far segment, nearest first.
    let drop =
        KnnFloatVectorQuery::new("v", vec![0.0, 0.0], 2).with_filter(TermQuery::new("tag", "drop"));
    assert_eq!(searcher.search(&drop, 10).unwrap().doc_ids(), vec![3, 4]);
}

/// A corpus with a `category` sorted doc-values field, for grouping tests.
fn grouping_searcher() -> IndexSearcher {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let corpus = [
        ("fruit", "apple apple"),
        ("vegetable", "carrot"),
        ("fruit", "banana apple"),
        ("vegetable", "potato potato"),
        ("fruit", "cherry"),
    ];
    for (category, body) in corpus {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::sorted("category", category));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
}

#[test]
fn grouping_search_buckets_by_field() {
    let searcher = grouping_searcher();
    let result = GroupingSearch::new("category")
        .with_top_hits_per_group(2)
        .search(&searcher, &MatchAllDocsQuery)
        .unwrap();

    assert_eq!(result.total_hits, 5);
    assert_eq!(result.total_groups, 2);
    assert_eq!(result.len(), 2);

    // Every score ties, so groups fall back to key order: fruit, vegetable.
    assert_eq!(result.groups[0].group_value.as_deref(), Some("fruit"));
    assert_eq!(result.groups[0].total_hits, 3);
    assert_eq!(result.groups[0].doc_ids(), vec![0, 2]);

    assert_eq!(result.groups[1].group_value.as_deref(), Some("vegetable"));
    assert_eq!(result.groups[1].total_hits, 2);
    assert_eq!(result.groups[1].doc_ids(), vec![1, 3]);
}

#[test]
fn grouping_search_orders_groups_by_best_score() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // fruit repeats "apple" three times, vegetable once, so fruit outscores it.
    for (category, body) in [("vegetable", "apple"), ("fruit", "apple apple apple")] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::sorted("category", category));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let result = GroupingSearch::new("category")
        .search(&searcher, &TermQuery::new("body", "apple"))
        .unwrap();
    assert_eq!(result.total_hits, 2);
    assert_eq!(result.total_groups, 2);
    assert_eq!(result.groups[0].group_value.as_deref(), Some("fruit"));
    assert!(result.groups[0].max_score > result.groups[1].max_score);
    // The default keeps one document per group.
    assert_eq!(result.groups[0].doc_ids().len(), 1);
}

#[test]
fn grouping_search_applies_group_limits() {
    let searcher = grouping_searcher();

    let limited = GroupingSearch::new("category")
        .with_group_limit(1)
        .search(&searcher, &MatchAllDocsQuery)
        .unwrap();
    assert_eq!(limited.len(), 1);
    assert_eq!(limited.total_groups, 2);
    assert_eq!(limited.groups[0].group_value.as_deref(), Some("fruit"));

    let offset = GroupingSearch::new("category")
        .with_group_offset(1)
        .search(&searcher, &MatchAllDocsQuery)
        .unwrap();
    assert_eq!(offset.len(), 1);
    assert_eq!(offset.groups[0].group_value.as_deref(), Some("vegetable"));

    // Zero documents per group keeps the group metadata only.
    let head_only = GroupingSearch::new("category")
        .with_top_hits_per_group(0)
        .search(&searcher, &MatchAllDocsQuery)
        .unwrap();
    assert_eq!(head_only.len(), 2);
    assert!(head_only.groups[0].top_docs.is_empty());
    assert_eq!(head_only.groups[0].total_hits, 3);
}

#[test]
fn grouping_search_keeps_documents_without_a_group_value() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let mut tagged = Document::new();
    tagged.add(Field::text("body", "apple"));
    tagged.add(Field::sorted("category", "fruit"));
    writer.add_document(tagged).unwrap();
    let mut untagged = Document::new();
    untagged.add(Field::text("body", "apple"));
    writer.add_document(untagged).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let result = GroupingSearch::new("category")
        .search(&searcher, &TermQuery::new("body", "apple"))
        .unwrap();
    assert_eq!(result.total_hits, 2);
    assert_eq!(result.total_groups, 2);
    // Both score the same, so the null group sorts first by key.
    let values: Vec<Option<&str>> = result
        .groups
        .iter()
        .map(|group| group.group_value.as_deref())
        .collect();
    assert_eq!(values, vec![None, Some("fruit")]);
}

/// A nested corpus: block 1 is children 0-1 then parent 2, block 2 is child 3
/// then parent 4, with `is_parent` marking the parents.
fn nested_searcher() -> IndexSearcher {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    let mut first_child = Document::new();
    first_child.add(Field::text("body", "apple apple"));
    writer.add_document(first_child).unwrap();
    let mut second_child = Document::new();
    second_child.add(Field::text("body", "apple"));
    writer.add_document(second_child).unwrap();
    let mut first_parent = Document::new();
    first_parent.add(Field::string("is_parent", "yes"));
    first_parent.add(Field::text("name", "first"));
    writer.add_document(first_parent).unwrap();

    let mut third_child = Document::new();
    third_child.add(Field::text("body", "carrot"));
    writer.add_document(third_child).unwrap();
    let mut second_parent = Document::new();
    second_parent.add(Field::string("is_parent", "yes"));
    second_parent.add(Field::text("name", "second"));
    writer.add_document(second_parent).unwrap();

    writer.commit().unwrap();
    writer.close().unwrap();
    IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap())
}

#[test]
fn to_parent_block_join_scores_by_mode() {
    let searcher = nested_searcher();

    // The two "apple" children's raw scores, best first.
    let raw = searcher
        .search(&TermQuery::new("body", "apple"), 10)
        .unwrap();
    assert_eq!(raw.doc_ids(), vec![0, 1]);
    let (first, second) = (raw.score_docs[0].score, raw.score_docs[1].score);

    let joined = |mode| {
        ToParentBlockJoinQuery::new(
            TermQuery::new("body", "apple"),
            TermQuery::new("is_parent", "yes"),
            mode,
        )
    };
    let top = searcher.search(&joined(JoinScoreMode::Max), 10).unwrap();
    assert_eq!(top.doc_ids(), vec![2]);
    assert_eq!(top.score_docs[0].score, first.max(second));

    let total = searcher.search(&joined(JoinScoreMode::Total), 10).unwrap();
    assert_eq!(total.score_docs[0].score, first + second);

    let average = searcher.search(&joined(JoinScoreMode::Avg), 10).unwrap();
    assert_eq!(average.score_docs[0].score, (first + second) / 2.0);

    let minimum = searcher.search(&joined(JoinScoreMode::Min), 10).unwrap();
    assert_eq!(minimum.score_docs[0].score, first.min(second));

    // None still gates the parent but scores it 0.
    let none = searcher.search(&joined(JoinScoreMode::None), 10).unwrap();
    assert_eq!(none.doc_ids(), vec![2]);
    assert_eq!(none.score_docs[0].score, 0.0);

    // The second block's child maps to its own parent.
    let carrot = ToParentBlockJoinQuery::new(
        TermQuery::new("body", "carrot"),
        TermQuery::new("is_parent", "yes"),
        JoinScoreMode::Max,
    );
    assert_eq!(searcher.search(&carrot, 10).unwrap().doc_ids(), vec![4]);
}

#[test]
fn to_child_block_join_returns_children() {
    let searcher = nested_searcher();

    let first = ToChildBlockJoinQuery::new(
        TermQuery::new("name", "first"),
        TermQuery::new("is_parent", "yes"),
    );
    assert_eq!(searcher.search(&first, 10).unwrap().doc_ids(), vec![0, 1]);

    let second = ToChildBlockJoinQuery::new(
        TermQuery::new("name", "second"),
        TermQuery::new("is_parent", "yes"),
    );
    assert_eq!(searcher.search(&second, 10).unwrap().doc_ids(), vec![3]);
}

#[test]
fn block_join_rejects_mismatched_roles() {
    let searcher = nested_searcher();
    let parents = || TermQuery::new("is_parent", "yes");

    // A child query that matches a parent document is rejected.
    let bad_child = ToParentBlockJoinQuery::new(parents(), parents(), JoinScoreMode::Max);
    assert!(searcher.search(&bad_child, 10).is_err());

    // A parent query that matches a non-parent document is rejected.
    let bad_parent = ToChildBlockJoinQuery::new(TermQuery::new("body", "carrot"), parents());
    assert!(searcher.search(&bad_parent, 10).is_err());
}

#[test]
fn combined_field_query_blends_fields() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let corpus = [
        ("rust guide", "rust rust rust"),
        ("rust note", "rust"),
        ("other", "nothing here"),
    ];
    for (title, body) in corpus {
        let mut document = Document::new();
        document.add(Field::text("title", title));
        document.add(Field::text("body", body));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let query = CombinedFieldQuery::builder("rust")
        .add_field("title")
        .add_weighted_field("body", 2.0)
        .build();
    let top = searcher.search(&query, 10).unwrap();
    // Both docs mention "rust"; doc 0 repeats it across both fields.
    assert_eq!(top.total_hits, 2);
    assert_eq!(top.doc_ids(), vec![0, 1]);
    assert!(top.score_docs[0].score > top.score_docs[1].score);
    assert_eq!(query.fields(), vec![("body", 2.0), ("title", 1.0)]);
    assert_eq!(query.term(), "rust");

    // A single field degenerates to a term query.
    let single = CombinedFieldQuery::builder("rust")
        .add_field("body")
        .build();
    assert_eq!(single.fields(), vec![("body", 1.0)]);
    assert_eq!(searcher.search(&single, 10).unwrap().total_hits, 2);

    // An absent term matches nothing and extracts every field pair.
    let missing = CombinedFieldQuery::builder("absent")
        .add_field("title")
        .add_field("body")
        .build();
    assert_eq!(searcher.search(&missing, 10).unwrap().total_hits, 0);
    assert_eq!(
        missing.extract_terms(),
        vec![
            ("body".to_string(), "absent".to_string()),
            ("title".to_string(), "absent".to_string())
        ]
    );
    assert!(missing.describe().contains("CombinedFieldQuery"));
}

#[test]
#[should_panic(expected = "weight must be greater or equal to 1")]
fn combined_field_query_rejects_small_weights() {
    let _ = CombinedFieldQuery::builder("rust")
        .add_weighted_field("body", 0.5)
        .build();
}

#[test]
fn two_pass_rescoring_reorders_hits() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // All four documents match `body:x`; the odd ones also match `title:high`.
    for doc in 0..4 {
        let mut document = Document::new();
        document.add(Field::text("body", "x"));
        if doc % 2 == 1 {
            document.add(Field::text("title", "high"));
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // First pass: every doc ties, so the result is in document order.
    let first_pass = searcher.search(&TermQuery::new("body", "x"), 4).unwrap();
    assert_eq!(first_pass.doc_ids(), vec![0, 1, 2, 3]);

    // Second pass: a heavily weighted term query promotes the documents it
    // matches. The searcher drives the rescorer, as `IndexSearcher.rescore`.
    let rescorer = QueryRescorer::with_weight(Box::new(TermQuery::new("title", "high")), 50.0);
    let rescored = searcher.rescore(&rescorer, &first_pass, 4).unwrap();
    assert_eq!(rescored.doc_ids(), vec![1, 3, 0, 2]);
    assert_eq!(rescored.total_hits, first_pass.total_hits);

    // The rescored hits can then be truncated to a final window.
    let windowed = searcher.rescore(&rescorer, &first_pass, 2).unwrap();
    assert_eq!(windowed.doc_ids(), vec![1, 3]);
    assert_eq!(windowed.total_hits, 4);
}

#[test]
fn blended_term_query_pulls_down_the_rarer_term() {
    let searcher = build_searcher();

    // "fox" occurs in two documents, "bear" in one. Blending uses the larger
    // document frequency for both, so on Doc D — which holds "bear" alone —
    // the blended score is lower than a plain term query's.
    let plain = searcher
        .search(&TermQuery::new("body", "bear"), 10)
        .unwrap();
    let blended = BlendedTermQuery::builder()
        .add("body", "fox")
        .add("body", "bear")
        .set_rewrite(BlendedRewrite::Boolean)
        .build();
    let blended = searcher.search(&blended, 10).unwrap();

    let plain_d = plain
        .score_docs
        .iter()
        .find(|hit| hit.doc == 3)
        .unwrap()
        .score;
    let blended_d = blended
        .score_docs
        .iter()
        .find(|hit| hit.doc == 3)
        .unwrap()
        .score;
    assert!(blended_d < plain_d);
}

#[test]
fn blended_term_query_merges_by_rewrite() {
    let searcher = build_searcher();

    let boolean = BlendedTermQuery::builder()
        .add("body", "quick")
        .add("body", "fox")
        .set_rewrite(BlendedRewrite::Boolean)
        .build();
    let dismax = BlendedTermQuery::builder()
        .add("body", "quick")
        .add("body", "fox")
        .set_rewrite(BlendedRewrite::DisjunctionMax { tie: 0.01 })
        .build();

    let boolean = searcher.search(&boolean, 10).unwrap();
    let dismax = searcher.search(&dismax, 10).unwrap();

    // Doc C contains both terms, so summing gives it strictly more than taking
    // the best plus a small tie-break.
    let boolean_c = boolean
        .score_docs
        .iter()
        .find(|hit| hit.doc == 2)
        .unwrap()
        .score;
    let dismax_c = dismax
        .score_docs
        .iter()
        .find(|hit| hit.doc == 2)
        .unwrap()
        .score;
    assert!(boolean_c > dismax_c);
    assert_eq!(boolean.total_hits, dismax.total_hits);
    assert_eq!(boolean.doc_ids(), dismax.doc_ids());
}

#[test]
fn language_model_similarities_score_documents() {
    use ruscene::search::{
        LMDirichletSimilarity, LMJelinekMercerSimilarity, Similarity, TermStats,
    };

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Lengths grow while the term density falls, so the language models order
    // the documents by the smoothed term probability.
    for body in [
        "fox",
        "fox fox fox omega",
        "alpha beta gamma delta fox epsilon zeta eta theta",
    ] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let open = || IndexReader::open(Box::new(directory.clone())).unwrap();

    let dirichlet = LMDirichletSimilarity::with_mu(1.0);
    let searcher = IndexSearcher::with_similarity(open(), dirichlet);
    let top = searcher.search(&TermQuery::new("body", "fox"), 10).unwrap();

    // The densest short document wins and every score is clamped at zero.
    assert_eq!(top.doc_ids(), vec![0, 1, 2]);
    assert!(top.score_docs.iter().all(|hit| hit.score >= 0.0));

    // The score is exactly what the model computes from the reader's own
    // statistics, so the whole pipeline passes the language-model inputs.
    let reader = searcher.reader();
    let stats = TermStats::new(
        1.0,
        searcher.field_length(0, "body"),
        searcher.average_field_length("body"),
        i64::from(reader.doc_freq("body", "fox")),
        i64::from(reader.max_doc()),
    )
    .with_totals(
        reader.total_term_freq("body", "fox"),
        reader.field_length_sum("body"),
    );
    assert!((top.score_docs[0].score - dirichlet.score(&stats)).abs() < 1e-6);

    // Jelinek-Mercer interpolates the same statistics differently.
    let jelinek = LMJelinekMercerSimilarity::with_lambda(0.1);
    let other = IndexSearcher::with_similarity(open(), jelinek);
    let other_top = other.search(&TermQuery::new("body", "fox"), 10).unwrap();
    assert_eq!(other_top.doc_ids(), top.doc_ids());
    assert!(
        (other_top.score_docs[0].score - top.score_docs[0].score).abs() > 1e-6,
        "the two language models must not agree numerically"
    );
}

#[test]
fn point_in_set_query_matches_exact_values() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Doc ids are positional: int 1, 2, 3; float 1.5, 2.5, 3.5; long 10, 20.
    for value in [1i32, 2, 3] {
        let mut document = Document::new();
        document.add(Field::int_point("rank", value));
        writer.add_document(document).unwrap();
    }
    for value in [1.5f32, 2.5, 3.5] {
        let mut document = Document::new();
        document.add(Field::float_point("score", value));
        writer.add_document(document).unwrap();
    }
    for value in [10i64, 20] {
        let mut document = Document::new();
        document.add(Field::long_point("big", value));
        writer.add_document(document).unwrap();
    }
    // A field with no points of its own must not leak into the int set.
    let mut text_document = Document::new();
    text_document.add(Field::text("body", "rank score big"));
    writer.add_document(text_document).unwrap();
    writer.commit().unwrap();
    writer.close().unwrap();

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let docs = |query: &PointInSetQuery| {
        let mut found = searcher.search(query, 20).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // Two of the three int documents carry a listed value.
    assert_eq!(docs(&PointInSetQuery::ints("rank", [1, 3])), vec![0, 2]);
    // A value that is not indexed matches nothing.
    assert_eq!(docs(&PointInSetQuery::ints("rank", [4])), Vec::<i32>::new());
    // An empty set matches nothing.
    assert_eq!(docs(&PointInSetQuery::ints("rank", [])), Vec::<i32>::new());

    assert_eq!(docs(&PointInSetQuery::floats("score", [2.5])), vec![4]);
    assert_eq!(docs(&PointInSetQuery::longs("big", [10, 20])), vec![6, 7]);

    // A field that holds no points is harmless.
    assert_eq!(
        docs(&PointInSetQuery::ints("missing", [1, 2, 3])),
        Vec::<i32>::new()
    );

    // The description names the field and the packed values.
    let described = PointInSetQuery::ints("rank", [1]).describe();
    assert!(described.starts_with("rank:("), "{described}");
    assert_eq!(PointInSetQuery::ints("rank", [1]).len(), 1);
    assert!(PointInSetQuery::ints("rank", [] as [i32; 0]).is_empty());
}

#[test]
fn vector_similarity_query_keeps_scores_above_threshold() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    let corpus: [([f32; 2], &str); 4] = [
        ([1.0, 0.0], "keep"),
        ([0.0, 1.0], "keep"),
        ([2.0, 0.0], "drop"),
        ([0.0, 3.0], "drop"),
    ];
    for (vector, tag) in corpus {
        let mut document = Document::new();
        document.add(Field::text("tag", tag));
        document.add(Field::vector(
            "v",
            &vector,
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    let docs = |query: &FloatVectorSimilarityQuery| {
        let mut found = searcher.search(query, 10).unwrap().doc_ids();
        found.sort_unstable();
        found
    };

    // Euclidean similarity to [1, 0] is 1 / (1 + d^2): 1.0, 1/3, 0.5, 1/11.
    assert_eq!(
        docs(&FloatVectorSimilarityQuery::new("v", vec![1.0, 0.0], 0.4)),
        vec![0, 2]
    );
    // The threshold is inclusive, so the exact match at 1.0 survives.
    assert_eq!(
        docs(&FloatVectorSimilarityQuery::new("v", vec![1.0, 0.0], 1.0)),
        vec![0]
    );
    // A threshold no document reaches matches nothing.
    assert_eq!(
        docs(&FloatVectorSimilarityQuery::new("v", vec![1.0, 0.0], 1.5)),
        Vec::<i32>::new()
    );

    // A filter narrows the candidates before scoring.
    assert_eq!(
        docs(
            &FloatVectorSimilarityQuery::new("v", vec![1.0, 0.0], 0.0)
                .with_filter(TermQuery::new("tag", "keep"))
        ),
        vec![0, 1]
    );

    // Scores are the raw similarities, ordered by descending relevance.
    let top = searcher
        .search(
            &FloatVectorSimilarityQuery::new("v", vec![1.0, 0.0], 0.0),
            10,
        )
        .unwrap();
    assert_eq!(top.doc_ids(), vec![0, 2, 1, 3]);
    assert!((top.score_docs[0].score - 1.0).abs() < 1e-6);

    // A field with no vectors matches nothing.
    assert_eq!(
        docs(&FloatVectorSimilarityQuery::new("tag", vec![1.0, 0.0], 0.0)),
        Vec::<i32>::new()
    );
}

#[test]
fn byte_and_float16_similarity_queries_scan_their_vectors() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for vector in [[10i8, 0], [0, 10]] {
        let mut document = Document::new();
        document.add(Field::byte_vector(
            "b",
            &vector,
            VectorSimilarityFunction::Euclidean,
        ));
        let mut halves = Document::new();
        halves.add(Field::float16_vector(
            "h",
            &[f32::from(vector[0]), f32::from(vector[1])],
            VectorSimilarityFunction::Euclidean,
        ));
        writer.add_document(document).unwrap();
        writer.add_document(halves).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Each test vector adds a byte document (even ids) and a half-precision
    // document (odd ids), so the "b" field lives on docs 0 and 2 and the "h"
    // field on docs 1 and 3.
    let byte_hits = searcher
        .search(&ByteVectorSimilarityQuery::new("b", vec![10, 0], 0.9), 10)
        .unwrap();
    assert_eq!(byte_hits.doc_ids(), vec![0]);
    // Byte Euclidean similarity to [10, 0]: doc 0 is exact, doc 2 is
    // 1 / (1 + 200).
    let byte_all = searcher
        .search(&ByteVectorSimilarityQuery::new("b", vec![10, 0], 0.0), 10)
        .unwrap();
    assert_eq!(byte_all.doc_ids(), vec![0, 2]);

    // The half-precision field answers the same way through its own query.
    let half_hits = searcher
        .search(
            &Float16VectorSimilarityQuery::new("h", vec![10.0, 0.0], 0.9),
            10,
        )
        .unwrap();
    assert_eq!(half_hits.doc_ids(), vec![1]);
}

#[test]
fn highlighter_pipeline_is_configurable() {
    let highlighter = Highlighter::new(Box::new(StandardAnalyzer::new()))
        .with_formatter(SimpleHTMLFormatter::new())
        .with_fragmenter(SimpleFragmenter::with_size(16));
    let query = TermQuery::new("body", "fox");
    let text = "alpha beta gamma fox delta epsilon";

    let snippets = highlighter.get_best_fragments("body", text, &query, 2);
    assert_eq!(snippets.len(), 1);
    assert!(snippets[0].contains("<B>fox</B>"), "{:?}", snippets);

    // The Lucene default formatter tags are uppercase.
    assert_eq!(SimpleHTMLFormatter::new().pre_tag(), "<B>");
    assert_eq!(html_encode("a<b & c"), "a&lt;b &amp; c");
}

#[test]
fn span_multi_term_wrapper_matches_the_expanded_terms() {
    use ruscene::search::SpanMultiTermQueryWrapper;

    let searcher = build_searcher();
    let query = SpanMultiTermQueryWrapper::new(Box::new(PrefixQuery::new("body", "qui")));

    // `quick` occurs once in Doc A and three times in Doc C; the wrapper grades
    // Doc C's repeated positions higher, just as the term expansion does.
    let top = searcher.search(&query, 10).unwrap();
    let mut docs = top.doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);
    assert_eq!(top.score_docs[0].doc, 2);

    // The span set is one span per occurrence.
    assert_eq!(
        query.spans(&searcher, 2).unwrap(),
        vec![Span::new(0, 1), Span::new(1, 2), Span::new(2, 3)]
    );
    assert_eq!(query.spans(&searcher, 1).unwrap(), Vec::new());

    // It exposes the wrapped query's field and terms.
    assert_eq!(ruscene::search::SpanQuery::field(&query), "body");
    let wildcard = SpanMultiTermQueryWrapper::new(Box::new(WildcardQuery::new("body", "b*n")));
    assert_eq!(
        searcher.search(&wildcard, 10).unwrap().total_hits,
        2,
        "brown matches in Doc A and Doc D"
    );
    assert_eq!(wildcard.describe(), "SpanMultiTermQueryWrapper(body:b*n)");
}

#[test]
fn span_multi_term_wrapper_composes_with_other_span_queries() {
    use ruscene::search::SpanMultiTermQueryWrapper;

    let searcher = build_searcher();
    let quick_prefix = || {
        Box::new(SpanMultiTermQueryWrapper::new(Box::new(PrefixQuery::new(
            "body", "qui",
        )))) as Box<dyn SpanQuery>
    };

    // Adjacent "quick fox" only happens in Doc C (`quick` at 2, `fox` at 3).
    let near = SpanNearQuery::new(vec![
        quick_prefix(),
        Box::new(SpanTermQuery::new("body", "fox")),
    ]);
    assert_eq!(searcher.search(&near, 10).unwrap().doc_ids(), vec![2]);

    // `SpanFirst` keeps only a span ending at or before position 1, which only
    // Doc C's leading `quick` satisfies.
    let first = SpanFirstQuery::new(quick_prefix(), 1);
    assert_eq!(searcher.search(&first, 10).unwrap().doc_ids(), vec![2]);
}

#[test]
fn span_position_range_query_bounds_both_ends() {
    use ruscene::search::SpanPositionRangeQuery;

    let searcher = build_searcher();
    // Doc A's only `fox` sits at position 3, so its span is `[3, 4)`.
    let fox = || Box::new(SpanTermQuery::new("body", "fox")) as Box<dyn SpanQuery>;

    let query = SpanPositionRangeQuery::new(fox(), 0, 4);
    let mut docs = searcher.search(&query, 10).unwrap().doc_ids();
    docs.sort_unstable();
    assert_eq!(docs, vec![0, 2]);
    assert_eq!(query.start(), 0);
    assert_eq!(query.end(), 4);
    assert_eq!(query.describe(), "spanPosRange(spanTerm(body:fox), 0, 4)");

    // A window that ends at the span's start rejects it.
    let too_early = SpanPositionRangeQuery::new(fox(), 0, 3);
    assert_eq!(searcher.search(&too_early, 10).unwrap().total_hits, 0);

    // A window that starts after every span's start rejects them; Doc C's
    // second `fox` spans `[4, 5)`, so a window starting at 5 is past it.
    let too_late = SpanPositionRangeQuery::new(fox(), 5, 8);
    assert_eq!(searcher.search(&too_late, 10).unwrap().total_hits, 0);

    // Both bounds are checked on a multi-position span: Doc A's `quick brown
    // fox` is `[1, 4)`.
    let near = || {
        SpanNearQuery::new(vec![
            Box::new(SpanTermQuery::new("body", "quick")) as Box<dyn SpanQuery>,
            Box::new(SpanTermQuery::new("body", "brown")),
            Box::new(SpanTermQuery::new("body", "fox")),
        ])
    };
    assert_eq!(
        searcher
            .search(&SpanPositionRangeQuery::new(Box::new(near()), 1, 4), 10)
            .unwrap()
            .doc_ids(),
        vec![0]
    );
    assert_eq!(
        searcher
            .search(&SpanPositionRangeQuery::new(Box::new(near()), 2, 4), 10)
            .unwrap()
            .total_hits,
        0
    );
    let inner = SpanPositionRangeQuery::new(Box::new(near()), 1, 4);
    assert_eq!(
        inner.spans(&searcher, 0).unwrap(),
        vec![Span::new(1, 4)],
        "the surviving span keeps its exact range"
    );
}

// ---------------------------------------------------------------------------
// Adversarial / boundary tests for the task-1.1 points-backed numeric sort.
//
// These are attack vectors only: signed extremes, guard boundaries, missing-key
// collisions, multi-value under reverse, and descending non-wraparound. They
// deliberately do NOT re-run the happy-path ordering tests above.
// ---------------------------------------------------------------------------

/// Vector 1: the signed integral extremes must survive the sign-bit-XOR packing
/// in both widths. A decoder that read the packed bytes back as a signed integer
/// (forgetting the XOR on decode) would invert the extremes, so this also pins
/// that inverted interpretation as the *wrong* one.
#[test]
fn adversarial_numeric_sort_signed_extremes_round_trip() {
    use ruscene::util::numeric::{int_to_sortable_bytes, long_to_sortable_bytes};

    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Scrambled on purpose: doc 0 = {1,1}, doc 1 = {MAX,MAX}, doc 2 = {-1,-1},
    // doc 3 = {MIN,MIN}, doc 4 = {0,0}.
    let corpus = [
        (1i32, 1i64),
        (i32::MAX, i64::MAX),
        (-1, -1),
        (i32::MIN, i64::MIN),
        (0, 0),
    ];
    for (age, stamp) in corpus {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::int_point("age", age));
        document.add(Field::long_point("stamp", stamp));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let reader = searcher.reader();

    // The *wrong* interpretation: `from_be_bytes` of the packed (already XORed)
    // bytes as signed yields -1 for MAX and 0 for MIN — the exact inversion a
    // missing decode-side XOR would produce.
    assert_eq!(i32::from_be_bytes(int_to_sortable_bytes(i32::MAX)), -1);
    assert_eq!(i32::from_be_bytes(int_to_sortable_bytes(i32::MIN)), 0);
    assert_eq!(i64::from_be_bytes(long_to_sortable_bytes(i64::MAX)), -1);
    assert_eq!(i64::from_be_bytes(long_to_sortable_bytes(i64::MIN)), 0);

    // The real decoded values must be the true signed values at every extreme.
    assert_eq!(reader.numeric_sort_value(0, "age"), Some(1));
    assert_eq!(
        reader.numeric_sort_value(1, "age"),
        Some(i64::from(i32::MAX))
    );
    assert_eq!(reader.numeric_sort_value(2, "age"), Some(-1));
    assert_eq!(
        reader.numeric_sort_value(3, "age"),
        Some(i64::from(i32::MIN))
    );
    assert_eq!(reader.numeric_sort_value(4, "age"), Some(0));

    assert_eq!(reader.numeric_sort_value(0, "stamp"), Some(1));
    assert_eq!(reader.numeric_sort_value(1, "stamp"), Some(i64::MAX));
    assert_eq!(reader.numeric_sort_value(2, "stamp"), Some(-1));
    assert_eq!(reader.numeric_sort_value(3, "stamp"), Some(i64::MIN));
    assert_eq!(reader.numeric_sort_value(4, "stamp"), Some(0));

    // Ascending: i32::MIN (3), -1 (2), 0 (4), 1 (0), i32::MAX (1).
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("age"))
            .unwrap()
            .doc_ids(),
        vec![3, 2, 4, 0, 1]
    );
    // Descending is the exact reverse: i32::MAX first, i32::MIN last.
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("age").reversed())
            .unwrap()
            .doc_ids(),
        vec![1, 0, 4, 2, 3]
    );

    // The same for the 8-byte width.
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("stamp"))
            .unwrap()
            .doc_ids(),
        vec![3, 2, 4, 0, 1]
    );
    assert_eq!(
        searcher
            .search_sorted(
                &MatchAllDocsQuery,
                10,
                &Sort::by_numeric("stamp").reversed()
            )
            .unwrap()
            .doc_ids(),
        vec![1, 0, 4, 2, 3]
    );
}

/// Vector 2: the single-dimension / width guard. A multi-dimension points field
/// must yield `None` (never a partially decoded value), and a points field whose
/// byte width is neither 4 nor 8 must also yield `None` without panicking.
#[test]
fn adversarial_numeric_sort_guard_rejects_multidim_and_odd_width_points() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    // Docs 0-2: a two-dimension lat/lon points field. Latitudes DECREASE with
    // doc id, so any partially-decoded value would reorder them to [1, 2, 0].
    for latitude in [30.0f64, 10.0, 20.0] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::lat_lon_point("loc", latitude, 0.0).unwrap());
        writer.add_document(document).unwrap();
    }

    // Docs 3-5: a one-dimension 16-byte address field (width != 4,8).
    for address in ["10.0.0.3", "10.0.0.1", "10.0.0.2"] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::inet_address_point("addr", address.parse().unwrap()));
        writer.add_document(document).unwrap();
    }

    // Docs 6-7: a one-dimension 3-byte binary field. A decoder that assumed a
    // 4-byte width would panic slicing these bytes.
    for bytes in [[0x00u8, 0x00, 0x00], [0xff, 0xff, 0xff]] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::binary_point("bin", &[&bytes[..]]).unwrap());
        writer.add_document(document).unwrap();
    }

    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let reader = searcher.reader();

    // The boundary is explicit: these are exactly the shapes the guard rejects.
    let loc = reader.points_config("loc").unwrap();
    assert_eq!((loc.num_dims, loc.bytes_per_dim), (2, 4));
    let addr = reader.points_config("addr").unwrap();
    assert_eq!((addr.num_dims, addr.bytes_per_dim), (1, 16));
    let bin = reader.points_config("bin").unwrap();
    assert_eq!((bin.num_dims, bin.bytes_per_dim), (1, 3));

    // A multi-dimension field yields no sort value at all — not a partial one.
    assert_eq!(reader.numeric_sort_value(0, "loc"), None);
    assert_eq!(reader.numeric_sort_value(1, "loc"), None);
    assert_eq!(reader.numeric_sort_values("loc"), vec![None::<i64>; 8]);

    // Width 16 and width 3 both yield None (and must not panic).
    assert_eq!(reader.numeric_sort_value(3, "addr"), None);
    assert_eq!(reader.numeric_sort_value(6, "bin"), None);
    assert_eq!(reader.numeric_sort_values("addr"), vec![None::<i64>; 8]);
    assert_eq!(reader.numeric_sort_values("bin"), vec![None::<i64>; 8]);

    // Every value is missing, so the comparator's 0-default keeps document
    // order. A partially-decoded latitude would have given [1, 2, 0, ...].
    let sorted = |field: &str| {
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric(field))
            .unwrap()
            .doc_ids()
    };
    assert_eq!(sorted("loc"), vec![0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(sorted("addr"), vec![0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(sorted("bin"), vec![0, 1, 2, 3, 4, 5, 6, 7]);
}

/// Vector 3: a real zero key must collide with missing keys (both default to
/// 0), interleaving by ascending doc id. Missing documents must NOT be pushed to
/// one end.
#[test]
fn adversarial_numeric_sort_missing_collides_with_real_zero() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Doc 0: 1, doc 1: missing, doc 2: 0, doc 3: -1, doc 4: missing.
    for value in [Some(1i32), None, Some(0), Some(-1), None] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        if let Some(value) = value {
            document.add(Field::int_point("n", value));
        }
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let reader = searcher.reader();

    // Missing documents carry no sort value; the real zero does.
    assert_eq!(reader.numeric_sort_value(1, "n"), None);
    assert_eq!(reader.numeric_sort_value(2, "n"), Some(0));
    assert_eq!(reader.numeric_sort_value(4, "n"), None);

    // Ascending: -1 (3), then the key-0 group by doc id (1, 2, 4), then 1 (0).
    // The missing docs 1 and 4 sit on both sides of the real zero doc 2.
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("n"))
            .unwrap()
            .doc_ids(),
        vec![3, 1, 2, 4, 0]
    );

    // Descending reverses the value order but keeps the doc-id tie-break
    // ascending inside the key-0 group: the missing docs are still not last.
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("n").reversed())
            .unwrap()
            .doc_ids(),
        vec![0, 1, 2, 4, 3]
    );
}

/// Vector 4: a document with several packed points keys on its MINIMUM in both
/// directions. Descending must not silently switch to the maximum.
#[test]
fn adversarial_numeric_sort_multi_value_min_holds_under_reverse() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    // Doc 0 holds {100, -100} (the high value added first). Doc 1 holds {0}.
    // Doc 2 holds {50, -100} so its minimum ties with doc 0's.
    let mut first = Document::new();
    first.add(Field::text("body", "item"));
    first.add(Field::int_point("v", 100));
    first.add(Field::int_point("v", -100));
    writer.add_document(first).unwrap();

    let mut second = Document::new();
    second.add(Field::text("body", "item"));
    second.add(Field::int_point("v", 0));
    writer.add_document(second).unwrap();

    let mut third = Document::new();
    third.add(Field::text("body", "item"));
    third.add(Field::int_point("v", 50));
    third.add(Field::int_point("v", -100));
    writer.add_document(third).unwrap();

    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());
    let reader = searcher.reader();

    // Each document's key is its minimum, independent of insertion order.
    assert_eq!(reader.numeric_sort_value(0, "v"), Some(-100));
    assert_eq!(reader.numeric_sort_value(1, "v"), Some(0));
    assert_eq!(reader.numeric_sort_value(2, "v"), Some(-100));

    // Ascending: -100 (doc 0 then doc 2), then 0 (doc 1).
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("v"))
            .unwrap()
            .doc_ids(),
        vec![0, 2, 1]
    );

    // Descending still keys on the MINIMUM: 0 (1) first, then -100 (0, 2).
    // Keying on the maximum instead would give {100, 0, 50} -> [0, 2, 1].
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("v").reversed())
            .unwrap()
            .doc_ids(),
        vec![1, 0, 2]
    );
}

/// Vector 5: a descending sort over mixed-sign keys must not wrap or invert the
/// extremes — i64::MAX leads and i64::MIN trails.
#[test]
fn adversarial_numeric_sort_descending_extremes_do_not_wrap() {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    // Doc 0: i64::MAX, doc 1: i64::MIN, doc 2: -1, doc 3: 1, doc 4: 0.
    for stamp in [i64::MAX, i64::MIN, -1, 1, 0] {
        let mut document = Document::new();
        document.add(Field::text("body", "item"));
        document.add(Field::long_point("stamp", stamp));
        writer.add_document(document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory)).unwrap());

    // Descending: MAX (0), 1 (3), 0 (4), -1 (2), MIN (1). No wrap, no inversion.
    let descending = searcher
        .search_sorted(
            &MatchAllDocsQuery,
            10,
            &Sort::by_numeric("stamp").reversed(),
        )
        .unwrap()
        .doc_ids();
    assert_eq!(descending, vec![0, 3, 4, 2, 1]);
    assert_eq!(descending[0], 0); // i64::MAX
    assert_eq!(*descending.last().unwrap(), 1); // i64::MIN

    // Ascending is the exact reverse of that order.
    assert_eq!(
        searcher
            .search_sorted(&MatchAllDocsQuery, 10, &Sort::by_numeric("stamp"))
            .unwrap()
            .doc_ids(),
        vec![1, 2, 4, 3, 0]
    );
}
