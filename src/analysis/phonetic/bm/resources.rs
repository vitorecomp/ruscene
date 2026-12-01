//! Access to the embedded Beider–Morse rule tables.

use std::collections::HashMap;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/bm_resources.rs"));

/// The contents of the Beider–Morse resource named `name`, or `None` when no
/// such table was embedded.
///
/// `name` is the file name alone, for example `gen_rules_english.txt`.
pub fn resource(name: &str) -> Option<&'static str> {
    static INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    INDEX
        .get_or_init(|| BM_RESOURCES.iter().copied().collect())
        .get(name)
        .copied()
}
