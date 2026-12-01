//! Analyzing suggesters, Lucene's `org.apache.lucene.search.suggest.analyzing`.
//!
//! These suggesters analyze the dictionary's surface forms with the index's
//! analyzer, so a query typed as text finds the same suggestions whether the
//! user typed case, punctuation or extra words — the comparisons happen on the
//! analyzed form while the suggestions come back as the original surface form.
//!
//! [`fst_util`] holds the automaton/FST intersection the lookup side is built
//! on.

pub mod fst_util;
pub mod suggest_stop_filter;

pub use fst_util::{Path, intersect_prefix_paths};
pub use suggest_stop_filter::SuggestStopFilter;
