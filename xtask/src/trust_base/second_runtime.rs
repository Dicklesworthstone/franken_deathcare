//! `KILL-SUB-1` (plan §29.9): a capability that would bring a second `asupersync` into the main
//! closure is refused, and the pin does not move to meet it.
//!
//! The case is real. The ingest closure's `fsqlite` still runs on an older `asupersync` than main.
//! Here that pair is put into main's own dependency graph and lock file, and then the older runtime
//! is put there instead of the pinned one. Each must refuse 510. The way out is the recorded one:
//! `fsqlite` stays inside the ingest closure, which holds its one runtime without giving main two,
//! until the release asked for in `registries/upstream_asks.toml`. Nobody is contacted.

use std::collections::BTreeMap;
use std::path::Path;

use super::observe;
use crate::asks::parse_asks_str;
use crate::e2e::JsonValue;
use crate::e2e::log::parse_json;
use crate::stack::{StackFailure, StackLock, check_cargo_lock_text, check_metadata_json};

const RUNTIME: &str = "asupersync";
const CAPABILITY: &str = "fsqlite";

/// What Cargo says about one closure: its `cargo metadata` and its `Cargo.lock`.
#[derive(Clone, Copy)]
struct Graph<'a> {
    metadata: &'a str,
    lock: &'a str,
}

/// A package as either file lists it.
trait Listed: Clone {
    fn name(&self) -> &str;
}

impl Listed for JsonValue {
    fn name(&self) -> &str {
        self.as_object()
            .and_then(|package| package.get("name"))
            .and_then(JsonValue::as_str)
            .unwrap_or_default()
    }
}

/// One `[[package]]` block of a lock file, without that line.
impl Listed for &str {
    fn name(&self) -> &str {
        self.lines()
            .find_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'))
            .unwrap_or_default()
    }
}

/// Main's packages with the capability and its runtime added, and with that runtime in place of
/// main's own.
fn with_older_runtime<P: Listed>(main: &[P], ingest: &[P]) -> [Vec<P>; 2] {
    let from_ingest = |name: &'static str| ingest.iter().filter(move |p| p.name() == name).cloned();
    let added = main
        .iter()
        .cloned()
        .chain(from_ingest(RUNTIME))
        .chain(from_ingest(CAPABILITY))
        .collect();
    let lowered = main
        .iter()
        .filter(|p| p.name() != RUNTIME)
        .cloned()
        .chain(from_ingest(RUNTIME))
        .collect();
    [added, lowered]
}

/// `cargo metadata` output split into its packages and everything else.
fn opened(metadata: &str) -> Result<(BTreeMap<String, JsonValue>, Vec<JsonValue>), String> {
    let JsonValue::Object(mut rest) = parse_json(metadata).map_err(|e| e.to_string())? else {
        return Err("cargo metadata is not an object".to_owned());
    };
    match rest.remove("packages") {
        Some(JsonValue::Array(packages)) => Ok((rest, packages)),
        _ => Err("cargo metadata lists no packages".to_owned()),
    }
}

/// A lock file split into what precedes its packages and one block for each.
fn blocks(lock: &str) -> (&str, Vec<&str>) {
    let mut parts = lock.split("[[package]]\n");
    (parts.next().unwrap_or_default(), parts.collect())
}

fn told(failures: &[StackFailure]) -> String {
    let all: Vec<String> = failures
        .iter()
        .map(|f| format!("{} {}", f.code, f.detail))
        .collect();
    all.join("; ")
}

/// How many plants were tried, and each that main's single-runtime check did not refuse for its
/// own reason.
fn plant(main: Graph, ingest: Graph, stack: &StackLock) -> Result<(usize, Vec<String>), String> {
    let (rest, main_packages) = opened(main.metadata)?;
    let (_, ingest_packages) = opened(ingest.metadata)?;
    let (head, main_blocks) = blocks(main.lock);
    let (_, ingest_blocks) = blocks(ingest.lock);
    for (what, found) in [
        (
            "cargo metadata",
            ingest_packages.iter().map(Listed::name).collect::<Vec<_>>(),
        ),
        (
            "Cargo.lock",
            ingest_blocks.iter().map(Listed::name).collect(),
        ),
    ] {
        if !(found.contains(&RUNTIME) && found.contains(&CAPABILITY)) {
            return Err(format!(
                "the ingest closure's {what} has no {RUNTIME} and {CAPABILITY}"
            ));
        }
    }

    let older = ingest_blocks
        .iter()
        .find(|block| block.name() == RUNTIME)
        .and_then(|block| {
            block
                .lines()
                .find_map(|line| line.strip_prefix("version = "))
        })
        .ok_or("the ingest closure's runtime has no version")?;
    // What the refusal has to name: two runtimes, or the version that is not the pinned one.
    let reasons = [format!("2 {RUNTIME}"), older.replace('"', "'")];
    let (mut tried, mut out) = (0, Vec::new());
    let mut expect = |what: &str, reason: &str, result: Result<(), Vec<StackFailure>>| {
        tried += 1;
        let failures = result.err().unwrap_or_default();
        let refused = failures
            .iter()
            .any(|f| f.code == "FDCARE-REF-510" && f.detail.contains(reason));
        if !refused {
            out.push(format!("{what} was not refused 510: {}\n", told(&failures)));
        }
    };
    for (packages, reason) in with_older_runtime(&main_packages, &ingest_packages)
        .into_iter()
        .zip(&reasons)
    {
        let mut whole = rest.clone();
        whole.insert("packages".to_owned(), JsonValue::Array(packages));
        let json = JsonValue::Object(whole).to_canonical_json();
        let result = check_metadata_json("main", &json, stack, true).map(|_| ());
        expect(
            "the older runtime in main's dependency graph",
            reason,
            result,
        );
    }
    for (packages, reason) in with_older_runtime(&main_blocks, &ingest_blocks)
        .into_iter()
        .zip(&reasons)
    {
        let text = packages.iter().fold(head.to_owned(), |text, block| {
            text + "[[package]]\n" + block + "\n"
        });
        let result = check_cargo_lock_text("main", &text, stack, true).map(|_| ());
        expect("the older runtime in main's Cargo.lock", reason, result);
    }
    Ok((tried, out))
}

/// The runtime of each closure as it stands. Each has one, and they are different packages.
fn as_built(main: Graph, ingest: Graph, stack: &StackLock) -> Result<(String, String), String> {
    let one = |name: &str, graph: Graph, exactly: bool| {
        check_cargo_lock_text(name, graph.lock, stack, exactly).map_err(|f| told(&f))?;
        let report =
            check_metadata_json(name, graph.metadata, stack, exactly).map_err(|f| told(&f))?;
        match report.asupersync_ids.as_slice() {
            [id] => Ok(id.clone()),
            ids => Err(format!(
                "the {name} closure has {} runtimes, expected 1",
                ids.len()
            )),
        }
    };
    let (main, ingest) = (one("main", main, true)?, one("ingest", ingest, false)?);
    if main == ingest {
        return Err(format!("both closures use {main}, so nothing is isolated"));
    }
    Ok((main, ingest))
}

/// The open ask whose fallback keeps the capability inside the ingest closure.
fn fallback(asks: &str, stack: &StackLock) -> Result<String, String> {
    let row = stack
        .row("FD-FSQL-00")
        .ok_or("franken-stack.lock has no FD-FSQL-00")?;
    if row.confined_to != "fdcare-ingest" {
        return Err(format!(
            "{CAPABILITY} is confined to {}, not to fdcare-ingest",
            row.confined_to
        ));
    }
    let (_, asks) =
        parse_asks_str(asks).map_err(|f| format!("{} findings in the asks", f.len()))?;
    asks.into_iter()
        .find(|ask| {
            ask.repo == "frankensqlite"
                && ask.status == "active"
                && ask.what.contains(RUNTIME)
                && ask.fallback.contains("closures/ingest")
        })
        .map(|ask| ask.id)
        .ok_or_else(|| format!("no open ask keeps {CAPABILITY} in closures/ingest meanwhile"))
}

/// Runs every plant on the two real closures. Gives the plants that were not refused, and the
/// facts for the report.
pub(super) fn shown(repo_root: &Path) -> Result<(Vec<String>, String), String> {
    let read = |path: &str| {
        std::fs::read_to_string(repo_root.join(path)).map_err(|e| format!("{path}: {e}"))
    };
    let stack = StackLock::parse(&read("franken-stack.lock")?).map_err(|f| told(&[f]))?;
    let main = (observe::metadata(repo_root, "main")?, read("Cargo.lock")?);
    let ingest = (
        observe::metadata(repo_root, "ingest")?,
        read("closures/ingest/Cargo.lock")?,
    );
    let [main, ingest] = [&main, &ingest].map(|(metadata, lock)| Graph { metadata, lock });
    let (main_id, ingest_id) = as_built(main, ingest, &stack)?;
    let ask = fallback(&read("registries/upstream_asks.toml")?, &stack)?;
    let (tried, missed) = plant(main, ingest, &stack)?;
    let facts = format!(
        "{{\"planted\":{tried},\"main\":{},\"ingest\":{},\"fallback\":{}}}",
        super::quoted(&main_id),
        super::quoted(&ingest_id),
        super::quoted(&ask)
    );
    Ok((missed, facts))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STACK: &str = include_str!("../../../franken-stack.lock");
    const MAIN: &str = include_str!("../../../Cargo.lock");
    const INGEST: &str = include_str!("../../../closures/ingest/Cargo.lock");
    const ASKS: &str = include_str!("../../../registries/upstream_asks.toml");

    /// The graph Cargo would report for the packages of a lock file, without their edges.
    fn metadata(lock: &str) -> String {
        let field = |block: &str, key: &str| {
            block
                .lines()
                .find_map(|l| {
                    l.strip_prefix(key)?
                        .strip_prefix(" = \"")?
                        .strip_suffix('"')
                })
                .unwrap_or_default()
                .to_owned()
        };
        let packages: Vec<String> = blocks(lock)
            .1
            .iter()
            .map(|block| {
                let (name, version) = (field(block, "name"), field(block, "version"));
                format!("{{\"dependencies\":[],\"id\":\"{name}@{version}\",\"name\":\"{name}\",\"version\":\"{version}\"}}")
            })
            .collect();
        format!(
            "{{\"packages\":[{}],\"resolve\":null,\"workspace_members\":[\"none\"]}}",
            packages.join(",")
        )
    }

    #[test]
    fn the_older_runtime_is_refused_in_main_and_stays_in_ingest() {
        let stack = StackLock::parse(STACK).expect("stack lock");
        let (main_metadata, ingest_metadata) = (metadata(MAIN), metadata(INGEST));
        let main = Graph {
            metadata: &main_metadata,
            lock: MAIN,
        };
        let ingest = Graph {
            metadata: &ingest_metadata,
            lock: INGEST,
        };
        let (of_main, of_ingest) = as_built(main, ingest, &stack).expect("one runtime each");
        assert!(of_main.starts_with("asupersync@") && of_ingest.starts_with("asupersync@"));
        assert_ne!(of_main, of_ingest);
        assert_eq!(plant(main, ingest, &stack), Ok((4, Vec::new())));

        // Nothing is planted when the two closures agree, and the check has to say so.
        assert!(as_built(main, main, &stack).is_err());
        assert!(plant(main, main, &stack).is_err());
        // A stack lock that would take the older runtime lets the lowered graph through, and that
        // is reported: the plant tests the pin and not merely a difference between two files.
        let pin = |id: &str| id.rsplit('@').next().expect("version").to_owned();
        let moved = STACK.replace(
            &format!("\"={}\"", pin(&of_main)),
            &format!("\"={}\"", pin(&of_ingest)),
        );
        let moved = StackLock::parse(&moved).expect("moved pin");
        let (_, let_through) = plant(main, ingest, &moved).expect("plants");
        assert!(
            let_through.iter().any(|m| m.contains("dependency graph")),
            "{let_through:?}"
        );
    }

    #[test]
    fn the_way_out_is_the_recorded_ask() {
        let stack = StackLock::parse(STACK).expect("stack lock");
        assert_eq!(fallback(ASKS, &stack), Ok("UA-FSQL-1".to_owned()));
        let elsewhere = ASKS.replace("confined inside closures/ingest", "in main");
        assert!(fallback(&elsewhere, &stack).is_err());
        let unconfined = STACK.replace(
            "confined_to = \"fdcare-ingest\"",
            "confined_to = \"fdcare-cli\"",
        );
        let unconfined = StackLock::parse(&unconfined).expect("stack lock");
        assert!(fallback(ASKS, &unconfined).is_err());
    }
}
