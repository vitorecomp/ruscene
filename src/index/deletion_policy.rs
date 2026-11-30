//! Commit retention, Lucene's `IndexDeletionPolicy`.
//!
//! Every commit writes a new `segments_N` file, so an index accumulates old
//! commit points. A deletion policy decides which of them may be removed once a
//! newer commit is durable. Lucene's default keeps only the newest, which
//! [`KeepOnlyLastCommitDeletionPolicy`] reproduces.
//!
//! [`IndexWriter::prune_commits`]: super::IndexWriter::prune_commits

use std::collections::BTreeSet;

use crate::error::Result;
use crate::store::Directory;

use super::segment_infos::sorted_segments_files;

/// Chooses which older commits a writer may delete.
pub trait IndexDeletionPolicy: std::fmt::Debug + Send + Sync {
    /// Given every commit name (oldest generation first), returns the names to
    /// delete.
    fn select_for_deletion(&self, commits: &[String]) -> Vec<String>;
}

/// Keeps only the newest commit; Lucene's default policy.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeepOnlyLastCommitDeletionPolicy;

impl IndexDeletionPolicy for KeepOnlyLastCommitDeletionPolicy {
    fn select_for_deletion(&self, commits: &[String]) -> Vec<String> {
        commits[..commits.len().saturating_sub(1)].to_vec()
    }
}

/// Keeps the newest `keep` commits, deleting anything older.
#[derive(Clone, Copy, Debug)]
pub struct KeepLastNCommitsDeletionPolicy {
    keep: usize,
}

impl KeepLastNCommitsDeletionPolicy {
    /// Keeps the newest `keep` commits (at least one).
    pub const fn new(keep: usize) -> Self {
        KeepLastNCommitsDeletionPolicy {
            keep: if keep == 0 { 1 } else { keep },
        }
    }
}

impl IndexDeletionPolicy for KeepLastNCommitsDeletionPolicy {
    fn select_for_deletion(&self, commits: &[String]) -> Vec<String> {
        let keep = self.keep.min(commits.len());
        commits[..commits.len() - keep].to_vec()
    }
}

/// Keeps the newest commit plus an explicit set of snapshotted commit names.
///
/// A simplified `SnapshotDeletionPolicy`: register names with
/// [`SnapshotDeletionPolicy::preserve`] and they survive pruning even as newer
/// commits arrive.
#[derive(Clone, Debug, Default)]
pub struct SnapshotDeletionPolicy {
    preserved: BTreeSet<String>,
}

impl SnapshotDeletionPolicy {
    /// Creates a policy that keeps only the newest commit and any snapshots.
    pub fn new() -> Self {
        SnapshotDeletionPolicy::default()
    }

    /// Marks `name` as a commit that must never be deleted.
    pub fn preserve(&mut self, name: impl Into<String>) {
        self.preserved.insert(name.into());
    }

    /// The commit names currently preserved.
    pub fn preserved(&self) -> Vec<&str> {
        self.preserved.iter().map(String::as_str).collect()
    }
}

impl IndexDeletionPolicy for SnapshotDeletionPolicy {
    fn select_for_deletion(&self, commits: &[String]) -> Vec<String> {
        let newest = commits.len().saturating_sub(1);
        commits
            .iter()
            .enumerate()
            .filter(|(index, name)| *index != newest && !self.preserved.contains(*name))
            .map(|(_, name)| name.clone())
            .collect()
    }
}

/// Lists every commit in `directory`, oldest first.
pub fn list_commits(directory: &dyn Directory) -> Result<Vec<String>> {
    sorted_segments_files(directory)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commits(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn keep_only_last_deletes_everything_but_the_newest() {
        let policy = KeepOnlyLastCommitDeletionPolicy;
        assert_eq!(
            policy.select_for_deletion(&commits(&["segments_1", "segments_2", "segments_3"])),
            commits(&["segments_1", "segments_2"])
        );
        assert!(
            policy
                .select_for_deletion(&commits(&["segments_1"]))
                .is_empty()
        );
        assert!(policy.select_for_deletion(&[]).is_empty());
    }

    #[test]
    fn keep_last_n_keeps_a_window() {
        let policy = KeepLastNCommitsDeletionPolicy::new(2);
        assert_eq!(
            policy.select_for_deletion(&commits(&["segments_1", "segments_2", "segments_3"])),
            commits(&["segments_1"])
        );
    }

    #[test]
    fn snapshot_policy_retains_preserved_commits() {
        let mut policy = SnapshotDeletionPolicy::new();
        policy.preserve("segments_1");
        assert_eq!(
            policy.select_for_deletion(&commits(&["segments_1", "segments_2", "segments_3"])),
            commits(&["segments_2"])
        );
        assert_eq!(policy.preserved(), vec!["segments_1"]);
    }
}
