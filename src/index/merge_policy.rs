//! Merge policies, Lucene's `MergePolicy`.
//!
//! A merge policy looks at the current segments and decides which of them
//! should be rewritten into fewer, larger segments. Lucene merges *groups* of
//! segments; this port's merge rewrites the whole index at once, so a policy's
//! role here is to decide *whether* the writer should merge after a commit.
//!
//! The default is [`NoMergePolicy`], which never triggers a merge: because a
//! merge in this port rewrites every segment, automatic merging is opt-in.

use std::fmt;

use super::SegmentInfo;

/// Decides which segments a writer should merge.
pub trait MergePolicy: fmt::Debug + Send + Sync {
    /// Groups of segment indices (into the given slice) that should be merged.
    ///
    /// An empty result means "nothing to merge". This port merges the whole
    /// index whenever any group is returned.
    fn find_merges(&self, segments: &[SegmentInfo]) -> Vec<Vec<usize>>;

    /// Whether any merge is due, i.e. [`find_merges`](MergePolicy::find_merges)
    /// is non-empty.
    fn wants_merge(&self, segments: &[SegmentInfo]) -> bool {
        !self.find_merges(segments).is_empty()
    }

    /// Duplicates this policy.
    fn clone_box(&self) -> Box<dyn MergePolicy>;
}

impl Clone for Box<dyn MergePolicy> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// A policy that never merges.
///
/// Lucene's `NoMergePolicy`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoMergePolicy;

impl MergePolicy for NoMergePolicy {
    fn find_merges(&self, _segments: &[SegmentInfo]) -> Vec<Vec<usize>> {
        Vec::new()
    }

    fn clone_box(&self) -> Box<dyn MergePolicy> {
        Box::new(*self)
    }
}

/// Merges segments of similar size, in Lucene's log-scaled levels.
///
/// Lucene's `LogMergePolicy`: segments are bucketed into levels by
/// `floor(log_merge_factor(size))`, and a level holding at least `merge_factor`
/// segments is merged.
#[derive(Clone, Copy, Debug)]
pub struct LogMergePolicy {
    merge_factor: usize,
}

impl Default for LogMergePolicy {
    fn default() -> Self {
        LogMergePolicy::new(10)
    }
}

impl LogMergePolicy {
    /// Creates a policy merging a level once it holds `merge_factor` segments.
    pub const fn new(merge_factor: usize) -> Self {
        LogMergePolicy {
            merge_factor: if merge_factor < 2 { 2 } else { merge_factor },
        }
    }

    /// The configured merge factor.
    pub const fn merge_factor(&self) -> usize {
        self.merge_factor
    }

    /// The log-scaled level of a segment with `max_doc` documents.
    fn level(&self, max_doc: i32) -> usize {
        let factor = self.merge_factor as i64;
        let mut level = 0usize;
        let mut bound = factor;
        let size = i64::from(max_doc).max(1);
        while size >= bound {
            level += 1;
            bound *= factor;
        }
        level
    }
}

impl MergePolicy for LogMergePolicy {
    fn find_merges(&self, segments: &[SegmentInfo]) -> Vec<Vec<usize>> {
        let mut by_level: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (index, segment) in segments.iter().enumerate() {
            by_level
                .entry(self.level(segment.max_doc()))
                .or_default()
                .push(index);
        }
        by_level
            .into_values()
            .filter(|group| group.len() >= self.merge_factor)
            .collect()
    }

    fn clone_box(&self) -> Box<dyn MergePolicy> {
        Box::new(*self)
    }
}

/// Merges when the index has more than `max_segments` segments.
///
/// A simplified `TieredMergePolicy`: rather than tiering by size, it triggers a
/// merge once the segment count exceeds the configured budget.
#[derive(Clone, Copy, Debug)]
pub struct TieredMergePolicy {
    max_segments: usize,
}

impl Default for TieredMergePolicy {
    fn default() -> Self {
        TieredMergePolicy::new(10)
    }
}

impl TieredMergePolicy {
    /// Creates a policy that merges when more than `max_segments` exist.
    pub const fn new(max_segments: usize) -> Self {
        TieredMergePolicy {
            max_segments: if max_segments < 2 { 2 } else { max_segments },
        }
    }

    /// The configured segment budget.
    pub const fn max_segments(&self) -> usize {
        self.max_segments
    }
}

impl MergePolicy for TieredMergePolicy {
    fn find_merges(&self, segments: &[SegmentInfo]) -> Vec<Vec<usize>> {
        if segments.len() > self.max_segments {
            vec![(0..segments.len()).collect()]
        } else {
            Vec::new()
        }
    }

    fn clone_box(&self) -> Box<dyn MergePolicy> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use crate::util::constants::ID_LENGTH;

    use super::*;

    fn segments(counts: &[i32]) -> Vec<SegmentInfo> {
        counts
            .iter()
            .enumerate()
            .map(|(index, &max_doc)| {
                SegmentInfo::new(format!("_{index}"), max_doc, [index as u8; ID_LENGTH])
            })
            .collect()
    }

    #[test]
    fn no_merge_policy_never_merges() {
        let policy = NoMergePolicy;
        assert!(!policy.wants_merge(&segments(&[10, 20, 30])));
    }

    #[test]
    fn log_merge_policy_groups_by_level() {
        let policy = LogMergePolicy::new(3);
        // Levels for merge_factor 3: 1..3 -> 0, 3..9 -> 1, 9..27 -> 2.
        assert_eq!(policy.level(1), 0);
        assert_eq!(policy.level(3), 1);
        assert_eq!(policy.level(9), 2);

        // Three tiny segments share a level and should merge.
        let small = segments(&[1, 1, 2]);
        assert!(policy.wants_merge(&small));
        assert_eq!(policy.find_merges(&small), vec![vec![0, 1, 2]]);

        // Spread across levels, nothing reaches the factor.
        assert!(!policy.wants_merge(&segments(&[1, 5, 40])));
    }

    #[test]
    fn tiered_merge_policy_triggers_past_budget() {
        let policy = TieredMergePolicy::new(3);
        assert!(!policy.wants_merge(&segments(&[1, 2, 3])));
        assert_eq!(
            policy.find_merges(&segments(&[1, 2, 3, 4])),
            vec![vec![0, 1, 2, 3]]
        );
    }
}
