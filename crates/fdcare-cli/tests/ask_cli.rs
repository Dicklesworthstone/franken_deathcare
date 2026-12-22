//! `fdcare ask list` through the compiled binary. Expected identities come from a plain line scan
//! of `registries/upstream_asks.toml`, not from the loader or the renderer. Changed registries are
//! isolated copies.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::Digest32;
use fdcare_core::registry::{canonical_digest, parse_toml};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const ASKS: &str = include_str!("../../../registries/upstream_asks.toml");
const REPOS: [&str; 2] = ["frankensim", "franken_accounting"];
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp/ask-cli")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let worlds = ["sim:W-ask-test", "sim:W-ask-other"].map(|name| {
            WorldDescriptor::new(
                WorldSelector::parse(name).unwrap(),
                Digest32::blake3(name.as_bytes()),
            )
            .unwrap()
        });
        let catalog = WorldCatalog::new(worlds.to_vec()).unwrap();
        fs::write(root.join("catalog.toml"), catalog.to_toml()).unwrap();
        Self { root }
    }

    /// A registry folder holding one changed copy of the ask list.
    fn registries(&self, asks: &str) -> PathBuf {
        let dir = self.root.join(format!(
            "registries-{}",
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("upstream_asks.toml"), asks).unwrap();
        dir
    }

    fn command(&self, args: &[&str], registries: Option<&Path>) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        cmd.env_clear()
            .current_dir(&self.root)
            .args(["ask", "list"])
            .args(args)
            .env("FDCARE_WORLD", "sim:W-ask-test")
            .env("FDCARE_WORLD_CATALOG", self.root.join("catalog.toml"))
            .env("SOURCE_DATE_EPOCH", "1700000000");
        if let Some(dir) = registries {
            cmd.env("FDCARE_REGISTRIES_DIR", dir);
        }
        cmd
    }

    fn call(&self, args: &[&str], registries: Option<&Path>, exit: i32) -> (Output, Envelope) {
        let mut cmd = self.command(args, registries);
        if !args.contains(&"--json") {
            cmd.arg("--json");
        }
        let output = cmd.output().unwrap();
        let raw = std::str::from_utf8(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(exit), "{args:?}\n{raw}");
        assert!(raw.len() <= 32_768);
        let envelope = Envelope::decode_and_verify(
            raw.trim(),
            &VerifyOptions {
                require_certificate: true,
                ..VerifyOptions::default()
            },
        )
        .unwrap_or_else(|error| panic!("{error}\n{raw}"));
        (output, envelope)
    }

    /// Follow the printed continuation command until none is offered.
    fn walk(&self, repo: &str, limit: &str, registries: Option<&Path>) -> (Vec<String>, usize) {
        let mut args: Vec<String> = ["--repo", repo, "--limit", limit]
            .map(str::to_owned)
            .to_vec();
        let mut ids = Vec::new();
        for page in 1..=200 {
            let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
            let (_, envelope) = self.call(&borrowed, registries, 0);
            assert_eq!(text(ask(&envelope), "repo"), repo);
            ids.extend(page_ids(&envelope));
            let more = envelope
                .page()
                .unwrap()
                .list
                .as_ref()
                .unwrap()
                .next_cursor
                .is_some();
            let next = envelope
                .next_actions()
                .iter()
                .find(|action| action.why == "continue this ask list");
            assert_eq!(next.is_some(), more);
            match next {
                Some(action) => {
                    assert_eq!(action.command.verb, "ask list");
                    args = action.command.argv.clone();
                }
                None => return (ids, page),
            }
        }
        panic!("the ask list never ended");
    }
}

fn object(value: &JsonValue) -> &JsonObject {
    value.as_object().unwrap()
}

fn text<'a>(object: &'a JsonObject, key: &str) -> &'a str {
    object.get(key).and_then(JsonValue::as_str).unwrap()
}

fn ask(envelope: &Envelope) -> &JsonObject {
    object(envelope.data().get("ask").unwrap())
}

fn rows(envelope: &Envelope) -> &[JsonValue] {
    ask(envelope)
        .get("asks")
        .and_then(JsonValue::as_array)
        .unwrap()
}

fn page_ids(envelope: &Envelope) -> Vec<String> {
    rows(envelope)
        .iter()
        .map(|row| text(object(row), "id").to_owned())
        .collect()
}

fn code(envelope: &Envelope) -> u16 {
    envelope.refusal().unwrap().code.as_u16()
}

/// `key = "value"` of one `[[ask]]` block, read without the TOML loader.
fn field<'a>(block: &'a str, key: &str) -> &'a str {
    block
        .lines()
        .find_map(|line| {
            line.strip_prefix(key)?
                .strip_prefix(" = \"")?
                .strip_suffix('"')
        })
        .unwrap()
}

/// Expected identities, in ID order, of the asks whose repository satisfies `keep`.
fn expected(raw: &str, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let ids: BTreeSet<String> = raw
        .split("[[ask]]")
        .skip(1)
        .filter(|block| keep(field(block, "repo")))
        .map(|block| field(block, "id").to_owned())
        .collect();
    ids.into_iter().collect()
}

fn stamped(raw: &str) -> String {
    let digest = canonical_digest(&parse_toml(raw).unwrap()).to_hex();
    let line = raw
        .lines()
        .find(|line| line.starts_with("digest = "))
        .unwrap();
    raw.replacen(line, &format!("digest = \"{digest}\""), 1)
}

fn new_ask(id: &str, repo: &str) -> String {
    format!(
        "\n[[ask]]\nid = \"{id}\"\nrepo = \"{repo}\"\nwhat = \"a later request\"\npriority = \"P2\"\n\
         fallback = \"local code\"\nneeded = \"M1\"\nstatus = \"active\"\nmilestone = \"M0\"\n"
    )
}

#[test]
fn both_repositories_list_exactly_their_registered_asks_across_every_page() {
    let fixture = Fixture::new();
    let mut seen = BTreeSet::new();
    for repo in REPOS {
        let want = expected(ASKS, |found| found == repo);
        assert!(want.len() > 20, "{repo} has {} asks", want.len());
        for limit in ["1", "7", "1000"] {
            let (got, pages) = fixture.walk(repo, limit, None);
            assert_eq!(got, want, "{repo} at --limit {limit}");
            assert!(pages > 1 || limit == "1000");
        }
        seen.extend(want);
    }
    let others = expected(ASKS, |found| !REPOS.contains(&found));
    for id in [
        "UA-AS-2",
        "UA-FMD-1",
        "UA-FNX-1",
        "UA-FOCR-1",
        "UA-FSRCH-1",
        "UA-FW-1",
        "UA-SUITE-1",
        "UA-SUITE-2",
    ] {
        assert!(others.iter().any(|other| other == id), "{id} is registered");
    }
    assert!(others.iter().all(|other| !seen.contains(other)));
    assert_eq!(
        seen.len() + others.len(),
        ASKS.matches("[[ask]]").count(),
        "every registered ask is in one list or belongs to another upstream"
    );
    assert!(seen.contains("UA-FSIM-25a") && seen.contains("UA-FSIM-25b"));
}

#[test]
fn every_row_carries_the_registered_text() {
    let fixture = Fixture::new();
    for repo in REPOS {
        let (_, envelope) = fixture.call(&["--repo", repo, "--limit", "5"], None, 0);
        assert_eq!(rows(&envelope).len(), 5);
        for row in rows(&envelope) {
            let row = object(row);
            let block = ASKS
                .split("[[ask]]")
                .skip(1)
                .find(|block| field(block, "id") == text(row, "id"))
                .unwrap();
            for (shown, registered) in [
                ("priority", "priority"),
                ("needed_by", "needed"),
                ("what", "what"),
                ("fallback", "fallback"),
            ] {
                assert_eq!(text(row, shown), field(block, registered));
            }
            let citation = block.lines().any(|line| line.starts_with("citation = "));
            assert_eq!(
                row.get("citation").and_then(JsonValue::as_str).is_some(),
                citation
            );
        }
    }
}

#[test]
fn a_later_registry_adds_its_rows_and_refuses_the_older_cursor() {
    let fixture = Fixture::new();
    let (_, first) = fixture.call(&["--repo", "frankensim", "--limit", "3"], None, 0);
    let cursor = first
        .page()
        .unwrap()
        .list
        .as_ref()
        .unwrap()
        .next_cursor
        .clone()
        .unwrap();
    let continued = ["--repo", "frankensim", "--limit", "3", "--cursor", &cursor];
    fixture.call(&continued, None, 0);

    let later = stamped(&format!(
        "{ASKS}{}{}{}",
        new_ask("UA-FSIM-00", "frankensim"),
        new_ask("UA-FACC-ZZ", "franken_accounting"),
        new_ask("UA-NEW-1", "another_repo"),
    ));
    let dir = fixture.registries(&later);
    for repo in REPOS {
        let (got, _) = fixture.walk(repo, "4", Some(&dir));
        assert_eq!(got, expected(&later, |found| found == repo));
        assert_eq!(got.len(), expected(ASKS, |found| found == repo).len() + 1);
    }
    let (_, stale) = fixture.call(&continued, Some(&dir), 2);
    assert_eq!(code(&stale), 346);
    let mut other_repo = continued;
    other_repo[1] = "franken_accounting";
    assert_eq!(code(&fixture.call(&other_repo, None, 2).1), 346);
    let other_world = [&continued[..], &["--world", "sim:W-ask-other"]].concat();
    assert_eq!(code(&fixture.call(&other_world, None, 2).1), 346);
}

#[test]
fn a_repository_without_rows_is_an_empty_list_and_not_a_refusal() {
    let fixture = Fixture::new();
    let head = ASKS.split("[[ask]]").next().unwrap();
    let only_other = stamped(&format!("{head}{}", new_ask("UA-FSIM-1", "frankensim")));
    let dir = fixture.registries(&only_other);
    let (_, empty) = fixture.call(&["--repo", "franken_accounting"], Some(&dir), 0);
    assert!(rows(&empty).is_empty());
    assert_eq!(text(ask(&empty), "matching"), "0");
    assert!(!empty.page().unwrap().list.as_ref().unwrap().truncated);
}

#[test]
fn bad_selectors_and_changed_registries_refuse_with_a_runnable_fix() {
    let fixture = Fixture::new();
    for args in [
        vec![],
        vec!["--repo", "asupersync"],
        vec!["--repo", "FrankenSim"],
        vec!["--repo", "frankensim", "extra"],
        vec!["--repo", "frankensim", "--limit", "0"],
        vec!["--repo", "frankensim", "--limit", "1001"],
        vec!["--repo", "frankensim", "--cursor", "3"],
    ] {
        let (_, refused) = fixture.call(&args, None, 2);
        assert_eq!(code(&refused), 346, "{args:?}");
        let fix = refused.refusal().unwrap().fix_cmd.clone().unwrap();
        assert_eq!(fix.verb, "ask list");
        let fixed: Vec<&str> = fix.argv.iter().map(String::as_str).collect();
        fixture.call(&fixed, None, 0);
    }
    // The shared argument reader turns a repeated selector away before any command sees it.
    let twice = ["--repo", "frankensim", "--repo", "frankensim"];
    let (_, refused) = fixture.call(&twice, None, 2);
    assert_eq!(code(&refused), 346);
    assert!(refused.refusal().unwrap().fix_cmd.is_some());

    let forged = ASKS.replacen("priority = \"P0\"", "priority = \"P3\"", 1);
    let dir = fixture.registries(&forged);
    assert_eq!(
        code(&fixture.call(&["--repo", "frankensim"], Some(&dir), 8).1),
        235
    );
    assert_eq!(
        fs::read_to_string(dir.join("upstream_asks.toml")).unwrap(),
        forged
    );
    let first = ASKS.split("[[ask]]").nth(1).unwrap();
    let repeated = fixture.registries(&stamped(&format!("{ASKS}\n[[ask]]{first}")));
    assert_eq!(
        code(
            &fixture
                .call(&["--repo", "frankensim"], Some(&repeated), 8)
                .1
        ),
        526
    );
    // A detail of the wrong type is a broken registry, not a row without that detail.
    for wrong in [
        "citation = 7",
        "consumed_by_bead = [\"fdc-1\"]",
        "anchors = [\"a\", 3]",
        "anchors = \"a\"",
    ] {
        let row = new_ask("UA-FSIM-900", "frankensim");
        let broken = fixture.registries(&stamped(&format!("{ASKS}{row}{wrong}\n")));
        let (_, refused) = fixture.call(&["--repo", "frankensim"], Some(&broken), 8);
        assert_eq!(code(&refused), 526, "{wrong}");
    }
    let absent = fixture.root.join("absent");
    assert_eq!(
        code(&fixture.call(&["--repo", "frankensim"], Some(&absent), 8).1),
        526
    );
    let real = ["--repo", "frankensim", "--world", "real:closed"];
    assert_eq!(code(&fixture.call(&real, None, 7).1), 325);
}

#[test]
fn the_same_question_gives_the_same_bytes_and_the_plain_view_shows_the_fallback() {
    let fixture = Fixture::new();
    let args = ["--repo", "franken_accounting", "--limit", "6"];
    let (first, _) = fixture.call(&args, None, 0);
    let (second, _) = fixture.call(&args, None, 0);
    assert_eq!(first.stdout, second.stdout);
    let plain = fixture.command(&args, None).output().unwrap();
    assert_eq!(plain.status.code(), Some(0));
    let plain = String::from_utf8(plain.stdout).unwrap();
    for id in expected(ASKS, |found| found == "franken_accounting")
        .iter()
        .take(6)
    {
        let block = ASKS
            .split("[[ask]]")
            .skip(1)
            .find(|block| field(block, "id") == id)
            .unwrap();
        assert!(
            plain.contains(id) && plain.contains(field(block, "fallback")),
            "{id}"
        );
    }
    assert!(plain.contains("no upstream answer"));
}
