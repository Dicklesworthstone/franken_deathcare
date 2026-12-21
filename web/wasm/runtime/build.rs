//! Copies the project's filesystem store into this crate, changing four things and nothing else:
//! file locks and the process id come from `crate::tab` (WASI has neither), the nested module is
//! included by path, and the module's own `//!` comments and tests stay behind. A source line that no longer matches
//! stops the build, so the website can never run a store that quietly drifted from the project's.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

const SOURCE: &str = "../../../crates/fdcare-runtime/src";

fn read(path: &Path) -> io::Result<String> {
    println!("cargo::rerun-if-changed={}", path.display());
    fs::read_to_string(path)
}

/// Replaces every occurrence, and refuses if the count is not the one this file was written for.
fn swap(text: &str, from: &str, to: &str, times: usize) -> io::Result<String> {
    let found = text.matches(from).count();
    if found != times {
        return Err(io::Error::other(format!("expected {times} of `{from}`, found {found}")));
    }
    Ok(text.replace(from, to))
}

fn without_module_docs(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("//!"))
        .flat_map(|line| [line, "\n"])
        .collect()
}

fn main() -> io::Result<()> {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?).join(SOURCE);
    let out = PathBuf::from(env::var("OUT_DIR").map_err(io::Error::other)?);

    let mut store = without_module_docs(&read(&root.join("filesystem.rs"))?);
    store = swap(
        &store,
        "mod disk;\n#[cfg(test)]\nmod tests;\n",
        "mod disk {\n    include!(concat!(env!(\"OUT_DIR\"), \"/disk.rs\"));\n}\n",
        1,
    )?;
    store = swap(&store, "file.try_lock()", "crate::tab::try_lock(&file)", 1)?;
    store = swap(&store, "file.try_lock_shared()", "crate::tab::try_lock(file)", 1)?;
    store = swap(&store, "lock.try_lock()", "crate::tab::try_lock(&lock)", 1)?;
    store = swap(&store, "lock.try_lock_shared()", "crate::tab::try_lock(&lock)", 1)?;
    store = swap(
        &store,
        "let result = held\n            .file\n            .unlock()\n",
        "let result = crate::tab::unlock(&held.file)\n",
        1,
    )?;
    fs::write(out.join("filesystem.rs"), store)?;
    let disk = without_module_docs(&read(&root.join("filesystem/disk.rs"))?);
    let disk = swap(&disk, "std::process::id()", "crate::tab::PROCESS_ID", 1)?;
    fs::write(out.join("disk.rs"), disk)
}
