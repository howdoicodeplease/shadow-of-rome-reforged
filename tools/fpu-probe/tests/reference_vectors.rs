//! Checks the committed reference vectors (`tools/fpu-probe/vectors/*.txt`)
//! against the current `sor-ps2` model.
//!
//! Every committed vector must match the model. For a per-op report run
//! `cargo run -p fpu-probe -- check tools/fpu-probe/vectors/*.txt`.

use fpu_probe::vectors::{self, VectorFile};
use std::path::PathBuf;

fn vector_files() -> Vec<(PathBuf, VectorFile)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors");
    let mut out = Vec::new();
    for e in std::fs::read_dir(&dir).expect("vectors directory") {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "txt") {
            let text = std::fs::read_to_string(&p).unwrap();
            let vf = VectorFile::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            out.push((p, vf));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn vector_files_parse_and_name_their_source() {
    let files = vector_files();
    assert!(!files.is_empty());
    for (p, vf) in &files {
        assert!(!vf.records.is_empty(), "{} is empty", p.display());
        assert!(
            vf.meta.iter().any(|(k, _)| k == "source"),
            "{} has no '# source:' line",
            p.display()
        );
    }
}

#[test]
fn model_matches_reference_vectors() {
    let mut failures = String::new();
    for (p, vf) in vector_files() {
        let (rep, bad) = vectors::report(&vf, 5);
        if bad > 0 {
            failures += &format!("== {} ({bad} words differ)\n{rep}\n", p.display());
        }
    }
    assert!(failures.is_empty(), "{failures}");
}
