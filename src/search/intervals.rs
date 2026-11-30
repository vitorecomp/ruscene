//! Interval queries, Lucene's `org.apache.lucene.queries.intervals`.
//!
//! Interval queries are the modern successor to span queries. An
//! [`IntervalsSource`] yields [`Interval`]s — `[start, end)` position ranges —
//! for a document, and the combinators in [`Intervals`] build compound sources
//! out of them. [`IntervalQuery`] then scores the documents that contain at
//! least one interval, much like a phrase query scores phrase occurrences.
//!
//! Evaluation is eager: an interval query walks the live documents and scores
//! each by its interval count, using the shared BM25 model.

use crate::error::Result;

use super::{IndexSearcher, Query};

/// A half-open `[start, end)` range of term positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interval {
    /// The first position covered.
    pub start: i32,
    /// One past the last position covered.
    pub end: i32,
}

impl Interval {
    /// Creates an interval covering `[start, end)`.
    pub const fn new(start: i32, end: i32) -> Self {
        Interval { start, end }
    }

    /// Whether this interval and `other` share any position.
    pub fn overlaps(&self, other: &Interval) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// A source of positional intervals for a field.
pub trait IntervalsSource: std::fmt::Debug + Send + Sync {
    /// The field the intervals are drawn from.
    fn field(&self) -> &str;

    /// The intervals this source produces in `doc`, sorted and de-duplicated.
    fn intervals(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Interval>>;
}

/// Factory functions building [`IntervalsSource`]s, mirroring Lucene's `Intervals`.
pub struct Intervals;

impl Intervals {
    /// A single term's intervals.
    pub fn term(field: impl Into<String>, term: impl Into<String>) -> Box<dyn IntervalsSource> {
        Box::new(TermIntervals {
            field: field.into(),
            term: term.into(),
        })
    }

    /// A source that tries each of `sources` and unions their intervals.
    pub fn or(sources: Vec<Box<dyn IntervalsSource>>) -> Box<dyn IntervalsSource> {
        Box::new(OrIntervals { sources })
    }

    /// Adjacent terms in order, equivalent to a phrase of `slop` `0`.
    pub fn phrase(
        field: impl Into<String>,
        terms: Vec<impl Into<String>>,
    ) -> Box<dyn IntervalsSource> {
        let field = field.into();
        let sources: Vec<Box<dyn IntervalsSource>> = terms
            .into_iter()
            .map(|term| Intervals::term(field.clone(), term))
            .collect();
        Intervals::ordered(field, sources, 0)
    }

    /// Sources in order, allowing up to `slop` positions of total gap.
    pub fn ordered(
        field: impl Into<String>,
        sources: Vec<Box<dyn IntervalsSource>>,
        slop: usize,
    ) -> Box<dyn IntervalsSource> {
        Box::new(OrderedIntervals {
            field: field.into(),
            sources,
            slop,
            exact_gap: None,
        })
    }

    /// Sources in order, requiring exactly `gap` positions between them.
    pub fn fixed_gap(
        field: impl Into<String>,
        sources: Vec<Box<dyn IntervalsSource>>,
        gap: usize,
    ) -> Box<dyn IntervalsSource> {
        Box::new(OrderedIntervals {
            field: field.into(),
            sources,
            slop: gap,
            exact_gap: Some(gap),
        })
    }

    /// Sources in any order, allowing up to `slop` positions of total gap.
    pub fn unordered(
        field: impl Into<String>,
        sources: Vec<Box<dyn IntervalsSource>>,
        slop: usize,
    ) -> Box<dyn IntervalsSource> {
        Box::new(UnorderedIntervals {
            field: field.into(),
            sources,
            slop,
        })
    }

    /// Intervals from `include` that do not overlap any interval from `exclude`.
    pub fn not(
        include: Box<dyn IntervalsSource>,
        exclude: Box<dyn IntervalsSource>,
    ) -> Box<dyn IntervalsSource> {
        Box::new(NotIntervals { include, exclude })
    }
}

/// Sorts and removes duplicates, so every source returns a canonical list.
fn finish(mut intervals: Vec<Interval>) -> Vec<Interval> {
    intervals.sort_unstable();
    intervals.dedup();
    intervals
}

/// A single term's intervals.
#[derive(Debug)]
struct TermIntervals {
    field: String,
    term: String,
}

impl IntervalsSource for TermIntervals {
    fn field(&self) -> &str {
        &self.field
    }

    fn intervals(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Interval>> {
        Ok(searcher
            .reader()
            .postings_detailed(&self.field, &self.term)?
            .into_iter()
            .filter(|(posting_doc, _, _)| *posting_doc == doc)
            .flat_map(|(_, _, positions)| positions)
            .map(|position| Interval::new(position, position + 1))
            .collect())
    }
}

/// In-order combination of several sources.
#[derive(Debug)]
struct OrderedIntervals {
    field: String,
    sources: Vec<Box<dyn IntervalsSource>>,
    slop: usize,
    exact_gap: Option<usize>,
}

impl IntervalsSource for OrderedIntervals {
    fn field(&self) -> &str {
        &self.field
    }

    fn intervals(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Interval>> {
        let mut groups = Vec::with_capacity(self.sources.len());
        for source in &self.sources {
            let intervals = source.intervals(searcher, doc)?;
            if intervals.is_empty() {
                return Ok(Vec::new());
            }
            groups.push(intervals);
        }
        let mut out = Vec::new();
        combine_ordered(&groups, 0, None, 0, self.slop, self.exact_gap, &mut out);
        Ok(finish(out))
    }
}

/// Sources combined in any order.
#[derive(Debug)]
struct UnorderedIntervals {
    field: String,
    sources: Vec<Box<dyn IntervalsSource>>,
    slop: usize,
}

impl IntervalsSource for UnorderedIntervals {
    fn field(&self) -> &str {
        &self.field
    }

    fn intervals(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Interval>> {
        let mut groups = Vec::with_capacity(self.sources.len());
        for source in &self.sources {
            let intervals = source.intervals(searcher, doc)?;
            if intervals.is_empty() {
                return Ok(Vec::new());
            }
            groups.push(intervals);
        }

        let order: Vec<usize> = (0..groups.len()).collect();
        let mut out = Vec::new();
        permute(&order, &mut |permutation| {
            let reordered: Vec<Vec<Interval>> =
                permutation.iter().map(|&i| groups[i].clone()).collect();
            combine_ordered(&reordered, 0, None, 0, self.slop, None, &mut out);
        });
        Ok(finish(out))
    }
}

/// The union of several sources.
#[derive(Debug)]
struct OrIntervals {
    sources: Vec<Box<dyn IntervalsSource>>,
}

impl IntervalsSource for OrIntervals {
    fn field(&self) -> &str {
        self.sources
            .first()
            .map(|source| source.field())
            .unwrap_or("")
    }

    fn intervals(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Interval>> {
        let mut out = Vec::new();
        for source in &self.sources {
            out.extend(source.intervals(searcher, doc)?);
        }
        Ok(finish(out))
    }
}

/// `include` intervals that avoid `exclude` intervals.
#[derive(Debug)]
struct NotIntervals {
    include: Box<dyn IntervalsSource>,
    exclude: Box<dyn IntervalsSource>,
}

impl IntervalsSource for NotIntervals {
    fn field(&self) -> &str {
        self.include.field()
    }

    fn intervals(&self, searcher: &IndexSearcher, doc: i32) -> Result<Vec<Interval>> {
        let excluded = self.exclude.intervals(searcher, doc)?;
        Ok(self
            .include
            .intervals(searcher, doc)?
            .into_iter()
            .filter(|interval| !excluded.iter().any(|other| interval.overlaps(other)))
            .collect())
    }
}

/// Extends an in-order partial combination through `groups[index..]`.
fn combine_ordered(
    groups: &[Vec<Interval>],
    index: usize,
    current: Option<Interval>,
    used_slop: usize,
    slop: usize,
    exact_gap: Option<usize>,
    out: &mut Vec<Interval>,
) {
    let Some(group) = groups.get(index) else {
        if let Some(interval) = current {
            out.push(interval);
        }
        return;
    };

    for &interval in group {
        let Some(previous) = current else {
            combine_ordered(groups, index + 1, Some(interval), 0, slop, exact_gap, out);
            continue;
        };
        if interval.start < previous.end {
            continue;
        }
        let gap = (interval.start - previous.end) as usize;
        match exact_gap {
            Some(exact) if gap != exact => continue,
            None if used_slop + gap > slop => continue,
            _ => {}
        }
        let combined = Interval::new(previous.start, interval.end);
        combine_ordered(
            groups,
            index + 1,
            Some(combined),
            used_slop + gap,
            slop,
            exact_gap,
            out,
        );
    }
}

/// Calls `visit` with every permutation of `items`.
fn permute(items: &[usize], visit: &mut impl FnMut(&[usize])) {
    let mut current = items.to_vec();
    permute_from(&mut current, 0, visit);
}

/// Recursively swaps `data[at..]` to enumerate permutations.
fn permute_from(data: &mut [usize], at: usize, visit: &mut impl FnMut(&[usize])) {
    if at == data.len() {
        visit(data);
        return;
    }
    for i in at..data.len() {
        data.swap(at, i);
        permute_from(data, at + 1, visit);
        data.swap(at, i);
    }
}

/// Matches documents containing at least one interval from a source.
#[derive(Debug)]
pub struct IntervalQuery {
    source: Box<dyn IntervalsSource>,
}

impl IntervalQuery {
    /// Wraps an [`IntervalsSource`] into a runnable query.
    pub fn new(source: Box<dyn IntervalsSource>) -> Self {
        IntervalQuery { source }
    }

    /// The field the query runs over.
    pub fn field(&self) -> &str {
        self.source.field()
    }
}

impl Query for IntervalQuery {
    fn matches(&self, searcher: &IndexSearcher) -> Result<Vec<(i32, f32)>> {
        let field = self.source.field();
        let reader = searcher.reader();
        let live = reader.live_docs();
        let doc_count = i64::from(reader.max_doc());
        let average_length = searcher.average_field_length(field);

        let mut frequencies: Vec<(i32, i32)> = Vec::new();
        for doc in 0..reader.max_doc() {
            if !live.get(doc as usize).copied().unwrap_or(true) {
                continue;
            }
            let intervals = self.source.intervals(searcher, doc)?;
            if !intervals.is_empty() {
                frequencies.push((doc, intervals.len() as i32));
            }
        }

        let doc_freq = frequencies.len() as i64;
        let mut results = Vec::with_capacity(frequencies.len());
        for (doc, freq) in frequencies {
            let length = searcher.field_length(doc, field);
            let score = searcher.similarity().score(
                freq as f32,
                length,
                average_length,
                doc_freq,
                doc_count,
            );
            results.push((doc, score));
        }
        Ok(results)
    }

    fn describe(&self) -> String {
        format!("IntervalQuery({})", self.source.field())
    }
}
