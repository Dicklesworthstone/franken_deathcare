//! Stamp the actual source closure into the ingest binary at build time.

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::rights::closure::{
    INGEST_ROOT_INPUTS, INGEST_TREE_INPUTS, ingest_closure_digest, is_ingest_closure_input,
};

fn collect(repo: &Path, path: &Path, inputs: &mut Vec<(String, Vec<u8>)>) {
    let relative = path.strip_prefix(repo).expect("input under repository");
    let relative = relative
        .to_str()
        .expect("UTF-8 closure input path")
        .replace('\\', "/");
    if relative
        .split('/')
        .any(|part| matches!(part, "target" | ".git") || part.starts_with(".rch-target"))
    {
        return;
    }
    let metadata = fs::symlink_metadata(path)
        .unwrap_or_else(|error| panic!("cannot inspect closure input {relative}: {error}"));
    assert!(
        !metadata.file_type().is_symlink(),
        "symlink in closure input: {relative}"
    );
    if metadata.is_dir() {
        // Watching directories also detects newly added or deleted source files.
        println!("cargo:rerun-if-changed={}", path.display());
        for entry in fs::read_dir(path).expect("read closure source directory") {
            collect(
                repo,
                &entry.expect("read closure directory entry").path(),
                inputs,
            );
        }
    } else if metadata.is_file() && is_ingest_closure_input(&relative) {
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(path)
            .unwrap_or_else(|error| panic!("cannot read closure input {relative}: {error}"));
        inputs.push((relative, bytes));
    } else {
        panic!("unsupported closure input: {relative}");
    }
}

fn main() {
    let manifest =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"));
    let repo = manifest
        .parent()
        .and_then(Path::parent)
        .expect("ingest repository");
    let mut inputs = Vec::new();
    for path in INGEST_ROOT_INPUTS.iter().chain(INGEST_TREE_INPUTS) {
        collect(repo, &repo.join(path), &mut inputs);
    }
    let digest = ingest_closure_digest(
        inputs
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
    )
    .expect("complete ingest source closure");
    println!(
        "cargo:rustc-env=FDCARE_INGEST_CLOSURE_DIGEST={}",
        digest.to_hex()
    );
}
