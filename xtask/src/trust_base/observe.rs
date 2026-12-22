//! Reads what a closure would compile: its dependency graph, the sources in it, and Cargo's build
//! plan. Nothing here compiles anything or uses the network.
//!
//! A source is read as tokens, with comments and strings left out, and code under `cfg(test)` and
//! for other targets counts too, so a listed boundary may be one that this build never reaches.
//!
//! The scan knows the usual ways to write each boundary, renamed imports and simple type aliases
//! included. It cannot see code that a build script or another package's macro writes, a device file
//! opened by name, a clock value whose type its file never names, or an alias made in another file.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use fdcare_core::ids::Digest32;

use super::{Builds, ClosureTrust, Profile};
use crate::e2e::{JsonValue, parse_json};

/// The target the inventories are taken for: the one the closures are built and admitted on.
const TARGET: &str = "x86_64-unknown-linux-gnu";

struct Closure {
    manifest: &'static str,
    /// Packages whose binaries are shipped.
    roots: &'static [&'static str],
    /// `cargo build` arguments that select the shipped binaries, and the ones the lab runs.
    shipped: &'static [&'static str],
    lab: &'static [&'static str],
}

fn spec(name: &str) -> Result<Closure, String> {
    match name {
        "main" => Ok(Closure {
            manifest: "Cargo.toml",
            roots: &["fdcare-cli", "fdcare-sealer"],
            shipped: &[
                "-p",
                "fdcare-cli",
                "-p",
                "fdcare-sealer",
                "--bin",
                "fdcare",
                "--bin",
                "fdcare-sealer",
            ],
            lab: &["-p", "fdcare-runtime", "--bin", "fdcare-lab"],
        }),
        "ingest" => Ok(Closure {
            manifest: "closures/ingest/Cargo.toml",
            roots: &["fdcare-ingest"],
            shipped: &["--bin", "fdcare-ingest"],
            // The ingest closure has no lab binary of its own: its tests drive the library and bin.
            lab: &["--lib", "--bins", "--tests"],
        }),
        other => Err(format!("no closure named {other:?}")),
    }
}

/// Runs Cargo offline against the lock file and returns what it printed.
fn cargo(repo_root: &Path, manifest: &str, args: &[&str]) -> Result<String, String> {
    let manifest = repo_root.join(manifest);
    let home = manifest.parent().unwrap_or(repo_root);
    let mut command = Command::new("cargo");
    command
        .args(args)
        .args(["--offline", "--locked", "--manifest-path"])
        .arg(&manifest)
        .current_dir(home)
        .stdin(Stdio::null());
    // Only the manifests decide the build here, never the caller's shell.
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if name.ends_with("RUSTFLAGS")
            || name.starts_with("CARGO_BUILD_")
            || name.starts_with("CARGO_PROFILE_")
        {
            command.env_remove(&key);
        }
    }
    let out = command
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "cargo {} failed: {}",
            args.join(" "),
            said.trim().lines().last().unwrap_or("no message")
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("cargo printed non-UTF-8: {e}"))
}

type Object = BTreeMap<String, JsonValue>;
fn object<'a>(v: &'a JsonValue, what: &str) -> Result<&'a Object, String> {
    v.as_object()
        .ok_or_else(|| format!("{what} is not an object"))
}
fn list<'a>(o: &'a Object, key: &str) -> Result<&'a [JsonValue], String> {
    o.get(key)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| format!("no list '{key}'"))
}
fn text<'a>(o: &'a Object, key: &str) -> Result<&'a str, String> {
    o.get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("no text '{key}'"))
}

struct Package {
    /// `name version`.
    name: String,
    home: PathBuf,
    /// From a registry, not from this repository.
    external: bool,
    build_script: Option<PathBuf>,
    /// The first files of its library and, for a shipped package, of its binaries.
    entries: Vec<PathBuf>,
}

/// What Cargo resolves for a closure on [`TARGET`], as it prints it.
pub(super) fn metadata(repo_root: &Path, name: &str) -> Result<String, String> {
    let manifest = spec(name)?.manifest;
    cargo(
        repo_root,
        manifest,
        &[
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            TARGET,
        ],
    )
}

/// The packages the shipped binaries are compiled from on [`TARGET`]: normal and build
/// dependencies, never development ones.
fn packages(repo_root: &Path, name: &str, c: &Closure) -> Result<Vec<Package>, String> {
    let raw = metadata(repo_root, name)?;
    let root = parse_json(&raw).map_err(|e| format!("cargo metadata: {e}"))?;
    let root = object(&root, "cargo metadata")?;
    let mut found = BTreeMap::new();
    let mut todo = Vec::new();
    for p in list(root, "packages")? {
        let p = object(p, "package")?;
        let (id, name) = (text(p, "id")?, text(p, "name")?);
        let external = p.get("source").and_then(JsonValue::as_str).is_some();
        let ships = !external && c.roots.contains(&name);
        let mut build_script = None;
        let mut entries = Vec::new();
        for t in list(p, "targets")? {
            let t = object(t, "target")?;
            let source = PathBuf::from(text(t, "src_path")?);
            for kind in list(t, "kind")? {
                match kind.as_str() {
                    Some("custom-build") => build_script = Some(source.clone()),
                    Some("example" | "test" | "bench") => {}
                    Some("bin") if !ships => {}
                    _ => entries.push(source.clone()),
                }
            }
        }
        if ships {
            todo.push(id.to_owned());
        }
        let home = Path::new(text(p, "manifest_path")?)
            .parent()
            .ok_or_else(|| format!("{name} has no folder"))?
            .to_path_buf();
        found.insert(
            id.to_owned(),
            Package {
                name: format!("{name} {}", text(p, "version")?),
                home,
                external,
                build_script,
                entries,
            },
        );
    }
    if todo.len() != c.roots.len() {
        return Err(format!("{} has not all of {:?}", c.manifest, c.roots));
    }
    let resolve = object(
        root.get("resolve").ok_or("cargo metadata has no graph")?,
        "graph",
    )?;
    let mut edges: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for n in list(resolve, "nodes")? {
        let n = object(n, "node")?;
        let to = edges.entry(text(n, "id")?).or_default();
        for d in list(n, "deps")? {
            let d = object(d, "dependency")?;
            let built = list(d, "dep_kinds")?.iter().any(|k| {
                k.as_object()
                    .and_then(|k| k.get("kind"))
                    .is_some_and(|k| k.as_str() != Some("dev"))
            });
            if built {
                to.push(text(d, "pkg")?);
            }
        }
    }
    let mut seen: BTreeSet<String> = todo.iter().cloned().collect();
    while let Some(id) = todo.pop() {
        for &to in edges
            .get(id.as_str())
            .ok_or_else(|| format!("{id} is missing from the graph"))?
        {
            if seen.insert(to.to_owned()) {
                todo.push(to.to_owned());
            }
        }
    }
    let mut out: Vec<Package> = seen
        .iter()
        .map(|id| {
            found
                .remove(id)
                .ok_or_else(|| format!("{id} is not described"))
        })
        .collect::<Result<_, _>>()?;
    out.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(pair) = out.windows(2).find(|w| w[0].name == w[1].name) {
        return Err(format!("two packages are both {}", pair[0].name));
    }
    Ok(out)
}

/// Splits Rust source into names, numbers and single marks. A string literal becomes one `"`, a
/// character literal one `'`, and comments are dropped.
fn tokens(source: &str) -> Vec<&str> {
    let b = source.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if b[i..].starts_with(b"/*") {
            let mut depth = 1;
            i += 2;
            while i < b.len() && depth > 0 {
                if b[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if b[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if c == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            out.push("\"");
        } else if c == b'\'' {
            // A character ends in a quote; a lifetime does not.
            let end = if b.get(i + 1) == Some(&b'\\') {
                (i + 3..b.len().min(i + 14)).find(|&k| b[k] == b'\'')
            } else {
                (i + 2..b.len().min(i + 6))
                    .find(|&k| b[k] == b'\'')
                    .filter(|&k| {
                        source[i + 1..].chars().next().map(char::len_utf8) == Some(k - i - 1)
                    })
            };
            out.push("'");
            i = end.map_or(i + 1, |k| k + 1);
        } else if word(c) {
            let start = i;
            while i < b.len() && word(b[i]) {
                i += 1;
            }
            let name = &source[start..i];
            // r"…", r#"…"#, br#"…"# and c"…": the prefix belongs to the string.
            let hashes = b[i..].iter().take_while(|&&c| c == b'#').count();
            let quoted = b.get(i + hashes) == Some(&b'"');
            if quoted && matches!(name, "r" | "br" | "cr") {
                let close = format!("\"{}", "#".repeat(hashes));
                let from = i + hashes + 1;
                i = source[from..]
                    .find(&close)
                    .map_or(b.len(), |k| from + k + close.len());
                out.push("\"");
            } else {
                out.push(name);
            }
        } else {
            out.push(&source[i..=i]);
            i += 1;
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mark {
    Unsafe,
    Platform,
    Clock,
    Entropy,
    Thread,
    Lifetime,
    Allocator,
}
/// Words that every mark needs. A file with none of them is not worth splitting up.
const WORDS: [&str; 20] = [
    "unsafe",
    "extern",
    "syscall",
    "asm!",
    "Instant",
    "SystemTime",
    "UNIX_EPOCH",
    "clock_gettime",
    "_rdtsc",
    "getrandom",
    "getentropy",
    "RandomState",
    "collections",
    "thread",
    "transmute",
    "forget",
    "ManuallyDrop",
    "from_raw",
    "global_allocator",
    "static mut",
];

/// The names that follow the path at `i`: the one after `mem::`, `Box::<T>::` or `<Box<T>>::`, or
/// each one in `mem::{…}`.
fn members<'a>(t: &[&'a str], i: usize) -> Vec<&'a str> {
    let at = |k: usize| t.get(k).copied().unwrap_or("");
    let colons = |k: usize| at(k) == ":" && at(k + 1) == ":";
    // The end of the type arguments that start here, or here when none do.
    let arguments = |start: usize| {
        let mut depth = 0usize;
        for k in start..t.len().min(start + 200) {
            match at(k) {
                "<" => depth += 1,
                // The arrow in `Fn() -> T` closes nothing.
                ">" if depth > 0 && at(k - 1) != "-" => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return if k == start { start } else { k + 1 };
            }
        }
        start
    };
    let mut k = arguments(i + 1);
    if at(k) == ">" {
        k += 1;
    }
    if !colons(k) {
        return Vec::new();
    }
    k += 2;
    let after = arguments(k);
    if after > k && colons(after) {
        k = after + 2;
    }
    if at(k) != "{" {
        return vec![at(k)];
    }
    let mut out = Vec::new();
    let mut depth = 0usize;
    for j in k..t.len() {
        match at(j) {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            break;
        }
        if depth == 1 && matches!(at(j), "{" | ",") {
            out.push(at(j + 1));
        }
    }
    out
}

/// What a file's own names stand for: `use a::Instant as I;` and `type I = a::Instant;`.
fn renames<'a>(t: &[&'a str]) -> BTreeMap<&'a str, &'a str> {
    let at = |k: usize| t.get(k).copied().unwrap_or("");
    let mut out = BTreeMap::new();
    let mut in_use = false;
    for (i, &token) in t.iter().enumerate() {
        match token {
            "use" => in_use = true,
            ";" => in_use = false,
            "as" if in_use && i > 0 => {
                // In `thread::{self as t}` the name stands before the group.
                let named = if at(i - 1) == "self" {
                    let group = t[..i].iter().rposition(|mark| *mark == "{").unwrap_or(0);
                    at(group.saturating_sub(3))
                } else {
                    at(i - 1)
                };
                out.insert(at(i + 1), named);
            }
            "type" if at(i + 2) == "=" => {
                let path = t[i + 3..]
                    .iter()
                    .take_while(|mark| !matches!(**mark, ";" | "<"));
                if let Some(named) = path.last() {
                    out.insert(at(i + 1), named);
                }
            }
            _ => {}
        }
    }
    out
}

/// Counts the marks in one source file.
fn marks(source: &str) -> BTreeMap<Mark, usize> {
    let mut out = BTreeMap::new();
    if !WORDS.iter().any(|w| source.contains(w)) {
        return out;
    }
    let t = tokens(source);
    let at = |i: usize| t.get(i).copied().unwrap_or("");
    let renames = renames(&t);
    let has_clock_type = t
        .iter()
        .any(|name| matches!(*name, "Instant" | "SystemTime" | "UNIX_EPOCH"));
    let mark_at = |i: usize, token: &str| {
        // Whether one of these follows, by name or by a glob in a file that uses it.
        let has = |wanted: fn(&str) -> bool| {
            members(&t, i)
                .iter()
                .any(|name| wanted(name) || (*name == "*" && t.iter().any(|used| wanted(used))))
        };
        match token {
            "unsafe" => Some(Mark::Unsafe),
            "extern" => {
                let next = if at(i + 1) == "\"" {
                    at(i + 2)
                } else {
                    at(i + 1)
                };
                matches!(next, "{" | "fn").then_some(Mark::Platform)
            }
            "syscall" => Some(Mark::Platform),
            "asm" | "global_asm" | "naked_asm" if at(i + 1) == "!" => Some(Mark::Platform),
            "Instant" | "SystemTime" if has(|name| name == "now") => Some(Mark::Clock),
            "elapsed" if has_clock_type && i > 0 && at(i - 1) == "." && at(i + 1) == "(" => {
                Some(Mark::Clock)
            }
            "clock_gettime" | "_rdtsc" => Some(Mark::Clock),
            "getrandom" | "getentropy" => Some(Mark::Entropy),
            "RandomState" if has(|name| matches!(name, "new" | "default")) => Some(Mark::Entropy),
            // The standard library keys these at random. Its other collections need no key.
            "collections" if has(|name| matches!(name, "HashMap" | "HashSet")) => {
                Some(Mark::Entropy)
            }
            "thread" if has(|name| matches!(name, "spawn" | "scope" | "Builder")) => {
                Some(Mark::Thread)
            }
            "mem" if has(|name| name == "forget") => Some(Mark::Lifetime),
            "transmute" | "transmute_copy" | "ManuallyDrop" => Some(Mark::Lifetime),
            "static" if at(i + 1) == "mut" => Some(Mark::Lifetime),
            // Our own types have safe `from_raw` constructors; these take over an allocation.
            "Box" | "Arc" | "Rc" | "Weak" | "Vec" | "String" | "CString" | "Waker"
                if has(|name| name.starts_with("from_raw")) =>
            {
                Some(Mark::Lifetime)
            }
            "global_allocator" => Some(Mark::Allocator),
            _ => None,
        }
    };
    for (i, &token) in t.iter().enumerate() {
        let renamed = || renames.get(token).and_then(|named| mark_at(i, named));
        if let Some(mark) = mark_at(i, token).or_else(renamed) {
            *out.entry(mark).or_default() += 1;
        }
    }
    out
}

/// The files that a source takes in by name, as `#[path = "…"] mod a;` and `include!("…")` do.
fn taken_in(source: &str) -> impl Iterator<Item = &str> {
    ["path", "include!"].into_iter().flat_map(|word| {
        source.split(word).skip(1).filter_map(|rest| {
            rest.trim_start_matches(|c: char| {
                c.is_whitespace() || matches!(c, '=' | '(' | '[' | '{')
            })
            .strip_prefix('"')?
            .split('"')
            .next()
        })
    })
}

/// The files under a folder, in order, without following links.
fn files(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(root)
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| format!("{}: {e}", root.display()))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            files(&entry.path(), out)?;
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
    Ok(())
}

/// Whether a build script could compile this file: C or assembly outside tests and examples.
fn is_native(home: &Path, path: &Path) -> bool {
    let native = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e, "c" | "cc" | "cpp" | "S" | "s" | "asm"));
    native && is_own(home, path)
}

/// Whether a file lies in the package and outside its tests, examples and benchmarks.
fn is_own(home: &Path, path: &Path) -> bool {
    path.strip_prefix(home).is_ok_and(|p| {
        !p.components().any(|c| {
            matches!(
                c.as_os_str().to_str(),
                Some("test" | "tests" | "examples" | "benches" | "fuzz")
            )
        })
    })
}

/// The Rust sources a package's library, or a shipped package's binaries, can be compiled from:
/// `src`, the folder of an entry that lies elsewhere, and what any of them takes in by name.
fn sources(p: &Package, all: &[PathBuf]) -> Result<BTreeMap<PathBuf, String>, String> {
    let src = p.home.join("src");
    let mut todo: Vec<PathBuf> = all
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e == "rs"))
        .filter(|f| {
            f.starts_with(&src)
                || p.entries.iter().any(|entry| {
                    !entry.starts_with(&src)
                        && entry.parent().is_some_and(|folder| f.starts_with(folder))
                        && is_own(&p.home, f)
                })
        })
        .cloned()
        .collect();
    todo.extend(p.entries.iter().cloned());
    let mut out = BTreeMap::new();
    while let Some(path) = todo.pop() {
        let path = fs::canonicalize(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if out.contains_key(&path) {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let source = String::from_utf8_lossy(&bytes).into_owned();
        if let Some(folder) = path.parent() {
            todo.extend(
                taken_in(&source)
                    .map(|name| folder.join(name))
                    .filter(|named| named.is_file()),
            );
        }
        out.insert(path, source);
    }
    Ok(out)
}

/// Registry checksums by `name version`, from a `Cargo.lock`.
fn checksums(lock: &str) -> BTreeMap<String, String> {
    lock.split("[[package]]")
        .skip(1)
        .filter_map(|row| {
            let field = |key: &str| {
                row.lines().find_map(|l| {
                    l.strip_prefix(key)?
                        .strip_prefix(" = \"")?
                        .strip_suffix('"')
                })
            };
            Some((
                format!("{} {}", field("name")?, field("version")?),
                field("checksum")?.to_owned(),
            ))
        })
        .collect()
}

/// Reads one closure's inventory from the sources Cargo would compile.
pub(super) fn closure(repo_root: &Path, name: &str) -> Result<ClosureTrust, String> {
    let c = spec(name)?;
    let lock_path = repo_root.join(c.manifest).with_file_name("Cargo.lock");
    let lock =
        fs::read_to_string(&lock_path).map_err(|e| format!("{}: {e}", lock_path.display()))?;
    let sums = checksums(&lock);
    let packages = packages(repo_root, name, &c)?;
    let mut out = ClosureTrust {
        closure: name.to_owned(),
        toolchain: toolchain(repo_root, &c)?,
        lock: Digest32::blake3(lock.as_bytes()),
        packages: packages.len(),
        capsules: BTreeMap::new(),
        build_scripts: BTreeMap::new(),
        platform: BTreeMap::new(),
        clocks: BTreeSet::new(),
        entropy: BTreeSet::new(),
        threads: BTreeSet::new(),
        lifetimes: BTreeSet::new(),
        profile: shipped(repo_root, &c)?.profile,
    };
    for p in &packages {
        // The checksum pins every byte of an outside package. Our own code changes daily and is
        // pinned by the commit, so its contract holds only what was found.
        let sum = if p.external {
            sums.get(&p.name)
                .ok_or_else(|| format!("{} has no checksum in Cargo.lock", p.name))?
                .as_str()
        } else {
            "this repository"
        };
        let mut all = Vec::new();
        files(&p.home, &mut all)?;
        let mut found: BTreeMap<Mark, usize> = BTreeMap::new();
        // Our own `lab` tool is a binary of a package that ships none, so it is not among these.
        let sources = sources(p, &all)?;
        if sources.is_empty() {
            return Err(format!("{} has no Rust source", p.name));
        }
        for source in sources.values() {
            for (mark, n) in marks(source) {
                *found.entry(mark).or_default() += n;
            }
        }
        let native = p.build_script.is_some() && all.iter().any(|f| is_native(&p.home, f));
        let contract = |what: &str| {
            let counts: Vec<String> = found.iter().map(|(m, n)| format!("{m:?}={n}")).collect();
            Digest32::blake3(
                format!(
                    "fdcare.trust_base.{what}/1\n{}\n{sum}\nnative={native}\n{}\n",
                    p.name,
                    counts.join("\n")
                )
                .as_bytes(),
            )
        };
        if native || found.contains_key(&Mark::Unsafe) {
            let kind = if native { "native" } else { "unsafe" };
            out.capsules
                .insert(p.name.clone(), (kind.to_owned(), contract("capsule")));
        }
        if let Some(script) = &p.build_script {
            let bytes = fs::read(script).map_err(|e| format!("{}: {e}", script.display()))?;
            out.build_scripts
                .insert(p.name.clone(), Digest32::blake3(&bytes));
        }
        if found.contains_key(&Mark::Platform) {
            out.platform.insert(p.name.clone(), contract("platform"));
        }
        for (mark, names) in [
            (Mark::Clock, &mut out.clocks),
            (Mark::Entropy, &mut out.entropy),
            (Mark::Thread, &mut out.threads),
            (Mark::Lifetime, &mut out.lifetimes),
        ] {
            if found.contains_key(&mark) {
                names.insert(p.name.clone());
            }
        }
    }
    Ok(out)
}

fn toolchain(repo_root: &Path, c: &Closure) -> Result<String, String> {
    let near = repo_root
        .join(c.manifest)
        .with_file_name("rust-toolchain.toml");
    let raw = fs::read_to_string(&near).map_err(|e| format!("{}: {e}", near.display()))?;
    raw.lines()
        .find_map(|l| l.trim().strip_prefix("channel = \"")?.strip_suffix('"'))
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("{} names no channel", near.display()))
}

/// One build as Cargo plans it.
struct Plan {
    profile: Profile,
    /// Each package compiled for the target, with every feature set and profile it is compiled in.
    units: BTreeMap<String, BTreeSet<String>>,
}

fn plan(repo_root: &Path, c: &Closure, select: &[&str]) -> Result<Plan, String> {
    let mut args = vec![
        "build",
        "--unit-graph",
        "-Z",
        "unstable-options",
        "--target",
        TARGET,
    ];
    args.extend(select);
    let raw = cargo(repo_root, c.manifest, &args)?;
    read_plan(&raw, &repo_root.to_string_lossy())
}

/// Reads `cargo build --unit-graph`. Units without a platform are for the building machine (build
/// scripts, procedural macros and what they use), and never end up in the binary.
fn read_plan(raw: &str, repo_root: &str) -> Result<Plan, String> {
    let root = parse_json(raw).map_err(|e| format!("unit graph: {e}"))?;
    let root = object(&root, "unit graph")?;
    let mut units: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut dimensions = BTreeSet::new();
    let mut allocators = BTreeSet::new();
    for u in list(root, "units")? {
        let u = object(u, "unit")?;
        let Some(platform) = u.get("platform").and_then(JsonValue::as_str) else {
            continue;
        };
        if text(u, "mode")? != "build" {
            continue;
        }
        let profile = object(u.get("profile").ok_or("a unit has no profile")?, "profile")?;
        let features: Vec<&str> = list(u, "features")?
            .iter()
            .map(|f| f.as_str().ok_or("a feature is not text"))
            .collect::<Result<_, _>>()?;
        let rest = ["lto", "debug_assertions", "overflow_checks"]
            .map(|key| {
                profile
                    .get(key)
                    .map_or_else(|| "absent".to_owned(), JsonValue::to_canonical_json)
            })
            .join(" ");
        let (panic, opt) = (text(profile, "panic")?, text(profile, "opt_level")?);
        dimensions.insert((panic.to_owned(), opt.to_owned(), platform.to_owned()));
        // The checkout's own path is not part of the build.
        let id = text(u, "pkg_id")?.replace(repo_root, "");
        units.entry(id).or_default().insert(format!(
            "[{}] panic={panic} opt_level={opt} {rest}",
            features.join(",")
        ));
        let target = object(u.get("target").ok_or("a unit has no target")?, "target")?;
        let source = Path::new(text(target, "src_path")?);
        let mut all = Vec::new();
        files(source.parent().ok_or("a source has no folder")?, &mut all)?;
        for path in all
            .iter()
            .filter(|f| f.extension().is_some_and(|e| e == "rs"))
        {
            let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let source = String::from_utf8_lossy(&bytes);
            if source.contains("global_allocator") && marks(&source).contains_key(&Mark::Allocator)
            {
                allocators.insert(text(u, "pkg_id")?.replace(repo_root, ""));
            }
        }
    }
    let mut dimensions = dimensions.into_iter();
    let (Some((panic, opt_level, target)), None) = (dimensions.next(), dimensions.next()) else {
        return Err(
            "the units of one binary are built in more than one way, or there are none".to_owned(),
        );
    };
    let features: String = units
        .iter()
        .map(|(id, how)| {
            format!(
                "{id} {}\n",
                how.iter().cloned().collect::<Vec<_>>().join(" | ")
            )
        })
        .collect();
    Ok(Plan {
        profile: Profile {
            features: Digest32::blake3(features.as_bytes()),
            panic,
            opt_level,
            target,
            allocator: if allocators.is_empty() {
                "system".to_owned()
            } else {
                allocators.into_iter().collect::<Vec<_>>().join(",")
            },
        },
        units,
    })
}

fn shipped(repo_root: &Path, c: &Closure) -> Result<Plan, String> {
    plan(repo_root, c, c.shipped)
}

/// A closure's lab and shipped builds side by side.
pub(super) fn builds(repo_root: &Path, name: &str) -> Result<Builds, String> {
    let c = spec(name)?;
    let shipped = shipped(repo_root, &c)?;
    let lab = plan(repo_root, &c, c.lab)?;
    let mut shared_packages = 0;
    let mut differing = Vec::new();
    for (id, how) in &shipped.units {
        if let Some(other) = lab.units.get(id) {
            shared_packages += 1;
            if other != how {
                differing.push(format!("{id}: lab {other:?}, shipped {how:?}"));
            }
        }
    }
    if shared_packages == 0 {
        return Err(format!(
            "{name}: the lab and the shipped build share no package"
        ));
    }
    Ok(Builds {
        closure: name.to_owned(),
        lab: lab.profile,
        shipped: shipped.profile,
        shared_packages,
        differing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str) -> Vec<(Mark, usize)> {
        marks(source).into_iter().collect()
    }

    #[test]
    fn marks_are_read_from_code_and_never_from_text_about_it() {
        assert_eq!(
            found(
                "// unsafe\n/* unsafe /* unsafe */ unsafe */ let s = \"unsafe \\\" unsafe\"; r#\"unsafe \" unsafe\"#;"
            ),
            []
        );
        assert_eq!(
            found(
                "fn a<'a>(x: &'a u8) { let q = '\"'; unsafe { *x } } let b = b'\\''; unsafe fn c() {}"
            ),
            [(Mark::Unsafe, 2)]
        );
        assert_eq!(found("let é = 'é'; unsafe {}"), [(Mark::Unsafe, 1)]);
        assert_eq!(found("#![forbid(unsafe_code)] let not_unsafe = 1;"), []);
    }

    #[test]
    fn each_boundary_is_told_from_its_harmless_neighbour() {
        for (source, mark) in [
            ("extern \"C\" { fn f(); }", Mark::Platform),
            ("pub extern fn f() {}", Mark::Platform),
            ("core::arch::asm!(\"nop\")", Mark::Platform),
            ("std::time::Instant::now()", Mark::Clock),
            ("SystemTime :: now()", Mark::Clock),
            ("getrandom::fill(&mut b)", Mark::Entropy),
            ("RandomState::new()", Mark::Entropy),
            ("std::thread::spawn(f)", Mark::Thread),
            ("thread::Builder::new()", Mark::Thread),
            ("mem::forget(x)", Mark::Lifetime),
            ("Box::from_raw(p)", Mark::Lifetime),
            ("Vec::from_raw_parts(p, 1, 1)", Mark::Lifetime),
            ("static mut N: u8 = 0;", Mark::Lifetime),
            ("#[global_allocator] static A: B = B;", Mark::Allocator),
            ("use std::thread::{self, spawn};", Mark::Thread),
            ("use std::thread::*; fn f() { spawn(g) }", Mark::Thread),
            ("use std::thread as t; fn f() { t::spawn(g) }", Mark::Thread),
            (
                "use std::thread::{self as t}; fn f() { t::scope(g) }",
                Mark::Thread,
            ),
            (
                "use std::time::Instant as Watch; fn f() { Watch::now() }",
                Mark::Clock,
            ),
            (
                "type Watch = std::time::Instant; fn f() { Watch::now() }",
                Mark::Clock,
            ),
            ("<Instant>::now()", Mark::Clock),
            ("fn f(at: Instant) { at.elapsed() }", Mark::Clock),
            ("UNIX_EPOCH.elapsed()", Mark::Clock),
            ("RandomState::default()", Mark::Entropy),
            ("use std::collections::{BTreeMap, HashMap};", Mark::Entropy),
            ("std::collections::HashSet::new()", Mark::Entropy),
            ("Box::<dyn Fn() -> T>::from_raw(p)", Mark::Lifetime),
            ("<Box<Vec<T>>>::from_raw(p)", Mark::Lifetime),
            ("use std::mem::{swap, forget};", Mark::Lifetime),
        ] {
            assert_eq!(found(source), [(mark, 1)], "{source}");
        }
        for source in [
            "extern crate alloc;",
            "fn now(at: Instant) {}",
            "Digest32::from_raw(b)",
            "std::thread::sleep(d)",
            "mem::swap(a, b)",
            "static N: u8 = 0;",
            "asm.push(1)",
            "use std::thread::{sleep, JoinHandle};",
            "use std::thread::*; fn f() { sleep(d) }",
            "use std::collections::{BTreeMap, hash_map};",
            "job.elapsed()",
            "type Row = Vec<u8>; let x = y as Instant;",
            "Vec::<u8>::new()",
        ] {
            assert_eq!(found(source), [], "{source}");
        }
    }

    #[test]
    fn a_package_is_read_wherever_its_sources_lie() {
        let home = std::env::temp_dir().join(format!("fdcare-sources-{}", std::process::id()));
        for (name, source) in [
            ("src/lib.rs", "#[path = \"../shared/a.rs\"] mod a;"),
            ("src/unused.rs", ""),
            (
                "shared/a.rs",
                "include!(\"b.in\"); include!(\"absent.in\");",
            ),
            ("shared/b.in", ""),
            ("shared/c.rs", ""),
            ("tool/main.rs", ""),
            ("tool/part.rs", ""),
            ("tool/tests/t.rs", ""),
            ("lab/main.rs", ""),
        ] {
            let path = home.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        let home = fs::canonicalize(&home).unwrap();
        let mut all = Vec::new();
        files(&home, &mut all).unwrap();
        let mut package = Package {
            name: "p 1.0.0".to_owned(),
            home: home.clone(),
            external: false,
            build_script: None,
            entries: vec![home.join("src/lib.rs")],
        };
        let read = |package: &Package| {
            let found = sources(package, &all).unwrap().into_keys();
            let names = found.map(|f| f.strip_prefix(&home).unwrap().display().to_string());
            names.collect::<Vec<_>>()
        };
        let library = ["shared/a.rs", "shared/b.in", "src/lib.rs", "src/unused.rs"];
        assert_eq!(read(&package), library);
        package.entries.push(home.join("tool/main.rs"));
        assert_eq!(
            read(&package),
            [&library[..], &["tool/main.rs", "tool/part.rs"]].concat()
        );
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_plan_is_one_build_and_leaves_the_building_machine_out() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/trust_base/observe.rs");
        let unit = |id: &str, platform: &str, panic: &str, features: &str| {
            format!(
                r#"{{"pkg_id":"{id}","mode":"build","platform":{platform},"features":[{features}],"profile":{{"panic":"{panic}","opt_level":"0","lto":"false","debug_assertions":true,"overflow_checks":true}},"target":{{"src_path":{}}}}}"#,
                JsonValue::str(here.to_string_lossy()).to_canonical_json()
            )
        };
        let graph = |units: &[String]| format!(r#"{{"version":1,"units":[{}]}}"#, units.join(","));
        let on = format!("\"{TARGET}\"");
        let read = |units: &[String]| read_plan(&graph(units), "/checkout");
        let plan = read(&[
            unit(
                "path+file:///checkout/a#1.0.0",
                &on,
                "unwind",
                "\"x\",\"y\"",
            ),
            unit("macro 1", "null", "abort", ""),
        ])
        .expect("one build");
        assert_eq!(
            plan.units.keys().collect::<Vec<_>>(),
            ["path+file:///a#1.0.0"]
        );
        assert_eq!(plan.profile.panic, "unwind");
        assert_eq!(plan.profile.target, TARGET);
        assert_eq!(plan.profile.allocator, "system");
        // Another feature set is another build.
        let fewer = read(&[unit(
            "path+file:///checkout/a#1.0.0",
            &on,
            "unwind",
            "\"x\"",
        )])
        .expect("reads");
        assert_ne!(plan.profile.features, fewer.profile.features);
        // Two ways of building in one binary, no unit at all, and a broken plan are refused.
        for units in [
            vec![
                unit("a 1", &on, "unwind", ""),
                unit("b 1", &on, "abort", ""),
            ],
            vec![unit("macro 1", "null", "unwind", "")],
        ] {
            assert!(read(&units).is_err());
        }
        assert!(read_plan("{}", "/").is_err());
        assert!(read_plan("", "/").is_err());
    }

    #[test]
    fn checksums_come_from_the_lock_and_only_for_outside_packages() {
        let lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\nsource = \"registry\"\nchecksum = \"ff\"\n\n[[package]]\nname = \"own\"\nversion = \"0.1.0\"\n";
        assert_eq!(
            checksums(lock),
            [("a 1.0.0".to_owned(), "ff".to_owned())].into()
        );
    }

    #[test]
    fn native_code_counts_only_where_a_build_script_could_compile_it() {
        let home = Path::new("/p");
        assert!(is_native(home, Path::new("/p/src/arch/x86_64.S")));
        assert!(is_native(home, Path::new("/p/c/blake3.c")));
        assert!(!is_native(home, Path::new("/p/tests/a.c")));
        assert!(!is_native(home, Path::new("/p/src/a.rs")));
    }
}
