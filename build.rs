//! Embeds the Beider-Morse rule tables so the phonetic encoder carries its
//! data in the binary, the way Commons Codec carries its resources in its jar.
//!
//! The tables are Apache Commons Codec's `bm/*.txt` resources, verbatim, under
//! `src/analysis/phonetic/bm/data`. This script writes one table of
//! `(name, contents)` pairs into `OUT_DIR`; the module reads it through
//! `include!`.

use std::fs;
use std::path::Path;

fn main() {
    let data_dir = Path::new("src/analysis/phonetic/bm/data");
    println!("cargo:rerun-if-changed={}", data_dir.display());

    let mut entries: Vec<String> = fs::read_dir(data_dir)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", data_dir.display()))
        .map(|entry| entry.expect("readable directory entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".txt"))
        .collect();
    entries.sort();

    let mut generated = String::from("/// Every Beider-Morse resource, keyed by file name.\n");
    generated.push_str("pub static BM_RESOURCES: &[(&str, &str)] = &[\n");
    for name in &entries {
        generated.push_str(&format!(
            "    (\"{name}\", include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \
             \"/src/analysis/phonetic/bm/data/{name}\"))),\n"
        ));
    }
    generated.push_str("];\n");

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
    fs::write(Path::new(&out_dir).join("bm_resources.rs"), generated)
        .expect("write the generated resource table");
}
